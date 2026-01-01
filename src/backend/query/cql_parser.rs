use nom::{
    branch::alt,
    bytes::complete::{tag, take_until, take_while1},
    character::complete::{char, multispace0, multispace1},
    combinator::{opt, recognize},
    multi::{many0, separated_list0},
    sequence::{delimited, pair, preceded, tuple},
    IResult,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parsed CQL statement structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedCql {
    pub statement_type: StatementType,
    pub table_name: Option<String>,
    pub keyspace_name: Option<String>,
    pub columns: Vec<String>,
    pub has_select_star: bool,
    pub has_limit: bool,
    pub limit_value: Option<i32>,
    pub has_where: bool,
    pub where_clause: Option<String>,
    pub has_allow_filtering: bool,
    pub is_destructive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StatementType {
    Select,
    Insert,
    Update,
    Delete,
    Create,
    Drop,
    Alter,
    Truncate,
    Use,
    Other,
}

/// Parse a CQL query into structured components
pub fn parse_cql(input: &str) -> Result<ParsedCql, String> {
    let input_trimmed = input.trim();
    if input_trimmed.is_empty() {
        return Err("Empty query".to_string());
    }

    let (remaining, statement_type) = parse_statement_type(input_trimmed)
        .map_err(|e| format!("Failed to parse statement type: {:?}", e))?;

    match statement_type {
        StatementType::Select => parse_select(remaining, input_trimmed),
        StatementType::Drop => parse_drop(remaining, input_trimmed),
        StatementType::Truncate => parse_truncate(remaining, input_trimmed),
        StatementType::Insert => parse_insert(remaining, input_trimmed),
        StatementType::Update => parse_update(remaining, input_trimmed),
        StatementType::Delete => parse_delete(remaining, input_trimmed),
        _ => Ok(ParsedCql {
            statement_type,
            table_name: None,
            keyspace_name: None,
            columns: Vec::new(),
            has_select_star: false,
            has_limit: false,
            limit_value: None,
            has_where: false,
            where_clause: None,
            has_allow_filtering: false,
            is_destructive: false,
        }),
    }
}

fn parse_statement_type(input: &str) -> IResult<&str, StatementType> {
    let (remaining, stmt) = alt((
        tag("SELECT"),
        tag("INSERT"),
        tag("UPDATE"),
        tag("DELETE"),
        tag("CREATE"),
        tag("DROP"),
        tag("ALTER"),
        tag("TRUNCATE"),
        tag("USE"),
    ))(input)?;

    let stmt_type = match stmt {
        "SELECT" => StatementType::Select,
        "INSERT" => StatementType::Insert,
        "UPDATE" => StatementType::Update,
        "DELETE" => StatementType::Delete,
        "CREATE" => StatementType::Create,
        "DROP" => StatementType::Drop,
        "ALTER" => StatementType::Alter,
        "TRUNCATE" => StatementType::Truncate,
        "USE" => StatementType::Use,
        _ => StatementType::Other,
    };

    Ok((remaining, stmt_type))
}

fn parse_select(remaining: &str, full_query: &str) -> Result<ParsedCql, String> {
    let query_upper = full_query.to_uppercase();
    
    // Check for SELECT *
    let has_select_star = query_upper.contains("SELECT *") || query_upper.contains("SELECT*");

    // Extract columns (simplified - just check for *)
    let columns = if has_select_star {
        Vec::new()
    } else {
        extract_column_names(full_query)
    };

    // Parse FROM clause to get table name
    let (keyspace_name, table_name) = extract_table_name(full_query);

    // Check for LIMIT
    let (has_limit, limit_value) = extract_limit(&query_upper);

    // Check for WHERE clause
    let (has_where, where_clause) = extract_where_clause(full_query);

    // Check for ALLOW FILTERING
    let has_allow_filtering = query_upper.contains("ALLOW FILTERING");

    Ok(ParsedCql {
        statement_type: StatementType::Select,
        table_name,
        keyspace_name,
        columns,
        has_select_star,
        has_limit,
        limit_value,
        has_where,
        where_clause,
        has_allow_filtering,
        is_destructive: false,
    })
}

fn parse_drop(_remaining: &str, full_query: &str) -> Result<ParsedCql, String> {
    let (keyspace_name, table_name) = extract_table_name(full_query);
    
    Ok(ParsedCql {
        statement_type: StatementType::Drop,
        table_name,
        keyspace_name,
        columns: Vec::new(),
        has_select_star: false,
        has_limit: false,
        limit_value: None,
        has_where: false,
        where_clause: None,
        has_allow_filtering: false,
        is_destructive: true,
    })
}

fn parse_truncate(_remaining: &str, full_query: &str) -> Result<ParsedCql, String> {
    let (keyspace_name, table_name) = extract_table_name(full_query);
    
    Ok(ParsedCql {
        statement_type: StatementType::Truncate,
        table_name,
        keyspace_name,
        columns: Vec::new(),
        has_select_star: false,
        has_limit: false,
        limit_value: None,
        has_where: false,
        where_clause: None,
        has_allow_filtering: false,
        is_destructive: true,
    })
}

fn parse_insert(_remaining: &str, _full_query: &str) -> Result<ParsedCql, String> {
    Ok(ParsedCql {
        statement_type: StatementType::Insert,
        table_name: None,
        keyspace_name: None,
        columns: Vec::new(),
        has_select_star: false,
        has_limit: false,
        limit_value: None,
        has_where: false,
        where_clause: None,
        has_allow_filtering: false,
        is_destructive: false,
    })
}

fn parse_update(_remaining: &str, _full_query: &str) -> Result<ParsedCql, String> {
    Ok(ParsedCql {
        statement_type: StatementType::Update,
        table_name: None,
        keyspace_name: None,
        columns: Vec::new(),
        has_select_star: false,
        has_limit: false,
        limit_value: None,
        has_where: false,
        where_clause: None,
        has_allow_filtering: false,
        is_destructive: false,
    })
}

fn parse_delete(_remaining: &str, _full_query: &str) -> Result<ParsedCql, String> {
    Ok(ParsedCql {
        statement_type: StatementType::Delete,
        table_name: None,
        keyspace_name: None,
        columns: Vec::new(),
        has_select_star: false,
        has_limit: false,
        limit_value: None,
        has_where: false,
        where_clause: None,
        has_allow_filtering: false,
        is_destructive: false,
    })
}

fn extract_column_names(query: &str) -> Vec<String> {
    // Simple extraction - look for SELECT ... FROM pattern
    if let Some(from_idx) = query.to_uppercase().find("FROM") {
        let select_part = &query[..from_idx];
        select_part
            .trim_start_matches("SELECT")
            .trim()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    }
}

fn extract_table_name(query: &str) -> (Option<String>, Option<String>) {
    let query_upper = query.to_uppercase();
    
    // Look for FROM clause
    if let Some(from_idx) = query_upper.find("FROM") {
        let after_from = &query[from_idx + 4..];
        let table_part = after_from
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(';')
            .trim();

        if table_part.contains('.') {
            let parts: Vec<&str> = table_part.split('.').collect();
            if parts.len() == 2 {
                return (Some(parts[0].to_string()), Some(parts[1].to_string()));
            }
        } else if !table_part.is_empty() {
            return (None, Some(table_part.to_string()));
        }
    }

    // Look for TRUNCATE, DROP TABLE, etc.
    for keyword in &["TRUNCATE", "DROP TABLE", "DROP KEYSPACE"] {
        if query_upper.contains(keyword) {
            let after_keyword = query_upper.split(keyword).nth(1);
            if let Some(part) = after_keyword {
                let name = part.split_whitespace().next().unwrap_or("").trim_matches(';').trim();
                if !name.is_empty() {
                    if name.contains('.') {
                        let parts: Vec<&str> = name.split('.').collect();
                        if parts.len() == 2 {
                            return (Some(parts[0].to_string()), Some(parts[1].to_string()));
                        }
                    } else {
                        return (Some(name.to_string()), None);
                    }
                }
            }
        }
    }

    (None, None)
}

fn extract_limit(query_upper: &str) -> (bool, Option<i32>) {
    if let Some(limit_idx) = query_upper.find("LIMIT") {
        let after_limit = &query_upper[limit_idx + 5..];
        let limit_str = after_limit
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(';')
            .trim();

        if let Ok(limit_val) = limit_str.parse::<i32>() {
            return (true, Some(limit_val));
        }
        return (true, None);
    }
    (false, None)
}

fn extract_where_clause(query: &str) -> (bool, Option<String>) {
    let query_upper = query.to_uppercase();
    if let Some(where_idx) = query_upper.find("WHERE") {
        let after_where = &query[where_idx + 5..];
        // Extract until LIMIT, ORDER BY, ALLOW FILTERING, or end
        let where_part = after_where
            .split("LIMIT")
            .next()
            .unwrap_or("")
            .split("ORDER BY")
            .next()
            .unwrap_or("")
            .split("ALLOW FILTERING")
            .next()
            .unwrap_or("")
            .trim_matches(';')
            .trim()
            .to_string();

        if !where_part.is_empty() {
            return (true, Some(where_part));
        }
        return (true, None);
    }
    (false, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_select_star() {
        let parsed = parse_cql("SELECT * FROM users").unwrap();
        assert_eq!(parsed.statement_type, StatementType::Select);
        assert!(parsed.has_select_star);
        assert_eq!(parsed.table_name, Some("users".to_string()));
    }

    #[test]
    fn test_parse_select_with_limit() {
        let parsed = parse_cql("SELECT id, name FROM users LIMIT 100").unwrap();
        assert_eq!(parsed.statement_type, StatementType::Select);
        assert!(!parsed.has_select_star);
        assert!(parsed.has_limit);
        assert_eq!(parsed.limit_value, Some(100));
    }

    #[test]
    fn test_parse_select_with_where() {
        let parsed = parse_cql("SELECT * FROM users WHERE id = 1").unwrap();
        assert!(parsed.has_where);
        assert!(parsed.where_clause.is_some());
    }

    #[test]
    fn test_parse_drop() {
        let parsed = parse_cql("DROP TABLE users").unwrap();
        assert_eq!(parsed.statement_type, StatementType::Drop);
        assert!(parsed.is_destructive);
    }

    #[test]
    fn test_parse_keyspace_table() {
        let parsed = parse_cql("SELECT * FROM mykeyspace.users").unwrap();
        assert_eq!(parsed.keyspace_name, Some("mykeyspace".to_string()));
        assert_eq!(parsed.table_name, Some("users".to_string()));
    }
}

