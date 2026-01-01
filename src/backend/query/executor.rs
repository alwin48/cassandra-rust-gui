use crate::backend::cassandra::client::{CassandraClient, QueryResult};
use crate::backend::cassandra::metadata::MetadataCache;
use crate::backend::cassandra::paging::PagingState;
use crate::backend::query::guardrails::{QueryAnalysis, QueryGuardrails};
use anyhow::{Context, Result};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Query execution context
pub struct QueryExecutor {
    client: Arc<CassandraClient>,
    default_page_size: i32,
    default_limit: i32,
}

impl QueryExecutor {
    pub fn new(client: Arc<CassandraClient>) -> Self {
        Self {
            client,
            default_page_size: 100,
            default_limit: 1000,
        }
    }

    /// Execute a CQL query with guardrails and pagination
    pub async fn execute(
        &self,
        query: &str,
        page_size: Option<i32>,
        paging_state: Option<PagingState>,
        auto_apply_limit: bool,
        query_id: Option<uuid::Uuid>,
    ) -> Result<ExecutionResult> {
        info!("Executing query: {}", query);

        // Get metadata cache for analysis
        let metadata_cache = self.client.metadata_cache();
        let keyspace = self.client.config().keyspace.as_deref();

        // Analyze query for safety
        let analysis = QueryGuardrails::analyze_query(query, metadata_cache.clone(), keyspace)
            .context("Failed to analyze query")?;

        // Log warnings
        for warning in &analysis.warnings {
            match warning.level {
                crate::backend::query::guardrails::WarningLevel::Error => {
                    warn!("Query warning [{}]: {}", warning.code, warning.message);
                }
                crate::backend::query::guardrails::WarningLevel::Warning => {
                    warn!("Query warning [{}]: {}", warning.code, warning.message);
                }
                crate::backend::query::guardrails::WarningLevel::Info => {
                    info!("Query info [{}]: {}", warning.code, warning.message);
                }
            }
        }

        // Apply default limit if needed and auto_apply_limit is true
        let final_query = if auto_apply_limit && analysis.suggested_limit.is_some() {
            QueryGuardrails::enforce_limit(query, analysis.suggested_limit.unwrap())
        } else {
            query.to_string()
        };

        // Execute query
        let page_size = page_size.unwrap_or(self.default_page_size);
        let result = if let Some(qid) = query_id {
            self.client
                .execute_query_with_id(qid, &final_query, Vec::new(), page_size, paging_state)
                .await
                .context("Query execution failed")?
        } else {
            self.client
                .execute_query(&final_query, Vec::new(), page_size, paging_state, None)
                .await
                .context("Query execution failed")?
        };

        Ok(ExecutionResult {
            result,
            analysis,
            query: final_query,
        })
    }

    /// Stream query results incrementally (for large result sets)
    pub async fn stream_query(
        &self,
        query: &str,
        page_size: i32,
        mut callback: impl FnMut(QueryResult) -> Result<bool> + Send,
    ) -> Result<()> {
        let mut paging_state: Option<PagingState> = None;
        let mut page_count = 0;

        loop {
            let result = self.client
                .execute_query(query, Vec::new(), page_size, paging_state.clone())
                .await
                .context("Failed to execute query page")?;

            page_count += 1;
            debug!("Streamed page {} with {} rows", page_count, 
                result.rows.iter().map(|r| r.len()).sum::<usize>());

            // Call callback with result
            let should_continue = callback(result.clone())?;
            if !should_continue {
                info!("Query streaming stopped by callback");
                break;
            }

            // Check if there are more pages
            paging_state = result.paging_state;
            if paging_state.is_none() || paging_state.as_ref().map(|ps| ps.is_empty()).unwrap_or(true) {
                info!("Query streaming complete after {} pages", page_count);
                break;
            }
        }

        Ok(())
    }
}

/// Query execution result with analysis
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub result: QueryResult,
    pub analysis: QueryAnalysis,
    pub query: String,
}

impl ExecutionResult {
    pub fn to_json(&self) -> Result<serde_json::Value> {
        let mut json = self.result.to_json()?;
        
        if let serde_json::Value::Object(ref mut obj) = json {
            obj.insert("warnings".to_string(), 
                serde_json::to_value(&self.analysis.warnings)?);
            obj.insert("query".to_string(), serde_json::Value::String(self.query.clone()));
            obj.insert("requires_confirmation".to_string(), 
                serde_json::Value::Bool(self.analysis.requires_confirmation));
        }

        Ok(json)
    }
}

