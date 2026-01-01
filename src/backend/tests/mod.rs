#[cfg(test)]
mod tests {
    use crate::backend::query::cql_parser::parse_cql;
    use crate::backend::query::guardrails::QueryGuardrails;
    use crate::backend::cassandra::metadata::MetadataCache;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[test]
    fn test_cql_parser_select_star() {
        let parsed = parse_cql("SELECT * FROM users").unwrap();
        assert!(parsed.has_select_star);
        assert_eq!(parsed.table_name, Some("users".to_string()));
    }

    #[test]
    fn test_cql_parser_with_limit() {
        let parsed = parse_cql("SELECT id, name FROM users LIMIT 100").unwrap();
        assert!(!parsed.has_select_star);
        assert!(parsed.has_limit);
        assert_eq!(parsed.limit_value, Some(100));
    }

    #[test]
    fn test_cql_parser_keyspace_table() {
        let parsed = parse_cql("SELECT * FROM mykeyspace.users").unwrap();
        assert_eq!(parsed.keyspace_name, Some("mykeyspace".to_string()));
        assert_eq!(parsed.table_name, Some("users".to_string()));
    }

    #[test]
    fn test_cql_parser_where_clause() {
        let parsed = parse_cql("SELECT * FROM users WHERE id = 1").unwrap();
        assert!(parsed.has_where);
        assert!(parsed.where_clause.is_some());
    }

    #[test]
    fn test_guardrails_select_star_no_limit() {
        let cache = Arc::new(RwLock::new(MetadataCache::new()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let analysis = QueryGuardrails::analyze_query(
                "SELECT * FROM users",
                cache,
                None,
            ).unwrap();

            assert!(analysis.requires_confirmation);
            assert_eq!(analysis.suggested_limit, Some(1000));
        });
    }

    #[test]
    fn test_guardrails_drop_table() {
        let cache = Arc::new(RwLock::new(MetadataCache::new()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let analysis = QueryGuardrails::analyze_query(
                "DROP TABLE users",
                cache,
                None,
            ).unwrap();

            assert!(analysis.requires_confirmation);
            assert!(!analysis.is_safe);
        });
    }

    #[test]
    fn test_guardrails_truncate() {
        let cache = Arc::new(RwLock::new(MetadataCache::new()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let analysis = QueryGuardrails::analyze_query(
                "TRUNCATE users",
                cache,
                None,
            ).unwrap();

            assert!(analysis.requires_confirmation);
            assert!(!analysis.is_safe);
        });
    }
}

pub mod integration_test_utils;

