use crate::backend::cassandra::metadata::MetadataCache;
use crate::backend::query::cql_parser::{parse_cql, ParsedCql};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{warn, info};

/// Query analysis result with warnings and safety checks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryAnalysis {
    pub is_safe: bool,
    pub requires_confirmation: bool,
    pub warnings: Vec<QueryWarning>,
    pub suggested_limit: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryWarning {
    pub level: WarningLevel,
    pub message: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WarningLevel {
    Info,
    Warning,
    Error,
}

/// Query guardrails to prevent dangerous operations
pub struct QueryGuardrails;

impl QueryGuardrails {
    /// Analyze a CQL query for safety issues using CQL parser
    pub fn analyze_query(
        query: &str,
        metadata_cache: Arc<RwLock<MetadataCache>>,
        keyspace: Option<&str>,
    ) -> Result<QueryAnalysis> {
        // Parse the CQL query
        let parsed = match parse_cql(query) {
            Ok(p) => p,
            Err(e) => {
                // If parsing fails, fall back to simple string matching
                return Self::analyze_query_simple(query, metadata_cache, keyspace);
            }
        };

        let mut warnings = Vec::new();
        let mut requires_confirmation = false;
        let mut suggested_limit = None;

        // Check for destructive operations
        if parsed.is_destructive {
            let message = match parsed.statement_type {
                crate::backend::query::cql_parser::StatementType::Drop => {
                    "DROP operations are destructive and cannot be undone. Please confirm.".to_string()
                }
                crate::backend::query::cql_parser::StatementType::Truncate => {
                    "TRUNCATE operations delete all data from a table. Please confirm.".to_string()
                }
                _ => "This operation is destructive. Please confirm.".to_string(),
            };
            warnings.push(QueryWarning {
                level: WarningLevel::Error,
                message,
                code: format!("{:?}_OPERATION", parsed.statement_type).to_uppercase(),
            });
            requires_confirmation = true;
        }

        // Analyze SELECT queries
        if matches!(parsed.statement_type, crate::backend::query::cql_parser::StatementType::Select) {
            // Check for SELECT * without LIMIT
            if parsed.has_select_star && !parsed.has_limit {
                warnings.push(QueryWarning {
                    level: WarningLevel::Error,
                    message: "SELECT * queries without LIMIT are dangerous. Please specify a LIMIT or select specific columns.".to_string(),
                    code: "SELECT_STAR_NO_LIMIT".to_string(),
                });
                requires_confirmation = true;
                suggested_limit = Some(1000);
            }

            // Check for ALLOW FILTERING
            if parsed.has_allow_filtering {
                warnings.push(QueryWarning {
                    level: WarningLevel::Warning,
                    message: "ALLOW FILTERING can cause full table scans and poor performance. Ensure you understand the performance implications.".to_string(),
                    code: "ALLOW_FILTERING".to_string(),
                });
                requires_confirmation = true;
            }

            // Check for missing partition key (requires metadata)
            if let Some(ks) = parsed.keyspace_name.as_deref().or(keyspace) {
                if let Ok(cache) = metadata_cache.try_read() {
                    Self::check_partition_keys_parsed(&parsed, &*cache, ks, &mut warnings);
                }
            }

            // Check for missing LIMIT on large result sets
            if !parsed.has_limit && !parsed.has_where {
                warnings.push(QueryWarning {
                    level: WarningLevel::Warning,
                    message: "Query without LIMIT may return a large number of rows. Consider adding LIMIT.".to_string(),
                    code: "NO_LIMIT".to_string(),
                });
                suggested_limit = Some(1000);
            }
        }

        let is_safe = !requires_confirmation && 
            warnings.iter().all(|w| matches!(w.level, WarningLevel::Info));

        Ok(QueryAnalysis {
            is_safe,
            requires_confirmation,
            warnings,
            suggested_limit,
        })
    }

    /// Fallback analysis using simple string matching
    fn analyze_query_simple(
        query: &str,
        metadata_cache: Arc<RwLock<MetadataCache>>,
        keyspace: Option<&str>,
    ) -> Result<QueryAnalysis> {
        let query_upper = query.trim().to_uppercase();
        let mut warnings = Vec::new();
        let mut requires_confirmation = false;
        let mut suggested_limit = None;

        // Check for SELECT * without LIMIT
        if query_upper.starts_with("SELECT") {
            if query_upper.contains("SELECT *") && !query_upper.contains("LIMIT") {
                warnings.push(QueryWarning {
                    level: WarningLevel::Error,
                    message: "SELECT * queries without LIMIT are dangerous. Please specify a LIMIT or select specific columns.".to_string(),
                    code: "SELECT_STAR_NO_LIMIT".to_string(),
                });
                requires_confirmation = true;
                suggested_limit = Some(1000);
            }

            // Check for ALLOW FILTERING
            if query_upper.contains("ALLOW FILTERING") {
                warnings.push(QueryWarning {
                    level: WarningLevel::Warning,
                    message: "ALLOW FILTERING can cause full table scans and poor performance. Ensure you understand the performance implications.".to_string(),
                    code: "ALLOW_FILTERING".to_string(),
                });
                requires_confirmation = true;
            }

            // Check for missing partition key
            if let Some(ks) = keyspace {
                if let Ok(cache) = metadata_cache.try_read() {
                    Self::check_partition_keys(&query_upper, &*cache, ks, &mut warnings);
                }
            }

            // Check for missing LIMIT
            if !query_upper.contains("LIMIT") && !query_upper.contains("WHERE") {
                warnings.push(QueryWarning {
                    level: WarningLevel::Warning,
                    message: "Query without LIMIT may return a large number of rows. Consider adding LIMIT.".to_string(),
                    code: "NO_LIMIT".to_string(),
                });
                suggested_limit = Some(1000);
            }
        }

        // Check for DROP operations
        if query_upper.contains("DROP") {
            warnings.push(QueryWarning {
                level: WarningLevel::Error,
                message: "DROP operations are destructive and cannot be undone. Please confirm.".to_string(),
                code: "DROP_OPERATION".to_string(),
            });
            requires_confirmation = true;
        }

        // Check for TRUNCATE operations
        if query_upper.contains("TRUNCATE") {
            warnings.push(QueryWarning {
                level: WarningLevel::Error,
                message: "TRUNCATE operations delete all data from a table. Please confirm.".to_string(),
                code: "TRUNCATE_OPERATION".to_string(),
            });
            requires_confirmation = true;
        }

        let is_safe = !requires_confirmation && 
            warnings.iter().all(|w| matches!(w.level, WarningLevel::Info));

        Ok(QueryAnalysis {
            is_safe,
            requires_confirmation,
            warnings,
            suggested_limit,
        })
    }

    /// Check partition keys using parsed CQL
    fn check_partition_keys_parsed(
        parsed: &ParsedCql,
        cache: &MetadataCache,
        keyspace: &str,
        warnings: &mut Vec<QueryWarning>,
    ) {
        if let Some(table_name) = &parsed.table_name {
            if let Some(table_meta) = cache.get_table(keyspace, table_name) {
                if parsed.has_where {
                    if let Some(ref where_clause) = parsed.where_clause {
                        let where_upper = where_clause.to_uppercase();
                        let mut missing_partition_keys = Vec::new();
                        
                        for pk in &table_meta.partition_keys {
                            if !where_upper.contains(&pk.name.to_uppercase()) {
                                missing_partition_keys.push(pk.name.clone());
                            }
                        }

                        if !missing_partition_keys.is_empty() {
                            warnings.push(QueryWarning {
                                level: WarningLevel::Warning,
                                message: format!(
                                    "Query may perform a full partition scan. Missing partition key(s): {}",
                                    missing_partition_keys.join(", ")
                                ),
                                code: "MISSING_PARTITION_KEY".to_string(),
                            });
                        }
                    }
                } else if !table_meta.partition_keys.is_empty() {
                    warnings.push(QueryWarning {
                        level: WarningLevel::Error,
                        message: format!(
                            "Query missing WHERE clause with partition key(s): {}. This will scan all partitions.",
                            table_meta.partition_keys.iter()
                                .map(|pk| pk.name.clone())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        code: "NO_PARTITION_KEY".to_string(),
                    });
                }
            }
        }
    }

    /// Check if partition keys are present in WHERE clause
    fn check_partition_keys(
        query: &str,
        cache: &MetadataCache,
        keyspace: &str,
        warnings: &mut Vec<QueryWarning>,
    ) {
        // Extract table name from query (simplified - in production use proper CQL parser)
        // This is a basic heuristic
        if let Some(from_idx) = query.find("FROM") {
            let after_from = &query[from_idx + 4..];
            let table_part = after_from.split_whitespace().next().unwrap_or("");
            let table_name = table_part.trim_matches(';').trim();

            if let Some(table_meta) = cache.get_table(keyspace, table_name) {
                // Check if WHERE clause contains partition keys
                if query.contains("WHERE") {
                    let where_clause = query.split("WHERE").nth(1)
                        .unwrap_or("")
                        .split("LIMIT")
                        .next()
                        .unwrap_or("")
                        .to_uppercase();

                    let mut missing_partition_keys = Vec::new();
                    for pk in &table_meta.partition_keys {
                        if !where_clause.contains(&pk.name.to_uppercase()) {
                            missing_partition_keys.push(pk.name.clone());
                        }
                    }

                    if !missing_partition_keys.is_empty() {
                        warnings.push(QueryWarning {
                            level: WarningLevel::Warning,
                            message: format!(
                                "Query may perform a full partition scan. Missing partition key(s): {}",
                                missing_partition_keys.join(", ")
                            ),
                            code: "MISSING_PARTITION_KEY".to_string(),
                        });
                    }
                } else if !table_meta.partition_keys.is_empty() {
                    warnings.push(QueryWarning {
                        level: WarningLevel::Error,
                        message: format!(
                            "Query missing WHERE clause with partition key(s): {}. This will scan all partitions.",
                            table_meta.partition_keys.iter()
                                .map(|pk| pk.name.clone())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        code: "NO_PARTITION_KEY".to_string(),
                    });
                }
            }
        }
    }

    /// Enforce default LIMIT if not present
    pub fn enforce_limit(query: &str, default_limit: i32) -> String {
        let query_upper = query.trim().to_uppercase();
        
        if query_upper.starts_with("SELECT") && !query_upper.contains("LIMIT") {
            // Add LIMIT at the end
            let mut result = query.trim().to_string();
            if !result.ends_with(';') {
                result.push(' ');
            } else {
                result.pop();
                result.push(' ');
            }
            result.push_str(&format!("LIMIT {}", default_limit));
            if !query.ends_with(';') {
                result.push(';');
            }
            info!("Applied default LIMIT {} to query", default_limit);
            result
        } else {
            query.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::cassandra::metadata::MetadataCache;

    #[test]
    fn test_select_star_detection() {
        let cache = Arc::new(RwLock::new(MetadataCache::new()));
        let analysis = QueryGuardrails::analyze_query(
            "SELECT * FROM users",
            cache,
            None,
        ).unwrap();

        assert!(analysis.requires_confirmation);
        assert!(analysis.suggested_limit.is_some());
    }

    #[test]
    fn test_allow_filtering_detection() {
        let cache = Arc::new(RwLock::new(MetadataCache::new()));
        let analysis = QueryGuardrails::analyze_query(
            "SELECT * FROM users WHERE age > 18 ALLOW FILTERING",
            cache,
            None,
        ).unwrap();

        assert!(analysis.requires_confirmation);
        assert!(analysis.warnings.iter().any(|w| w.code == "ALLOW_FILTERING"));
    }

    #[test]
    fn test_enforce_limit() {
        let query = "SELECT * FROM users";
        let result = QueryGuardrails::enforce_limit(query, 1000);
        assert!(result.contains("LIMIT 1000"));
    }
}

