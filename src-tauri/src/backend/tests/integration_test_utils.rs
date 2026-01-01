// Integration test utilities for testing with a real Cassandra cluster
// These utilities help set up test environments and run integration tests

use crate::backend::cassandra::client::{CassandraClient, ConnectionConfig};
use anyhow::Result;
use std::time::Duration;

/// Test configuration for integration tests
pub struct TestConfig {
    pub contact_points: Vec<String>,
    pub port: u16,
    pub keyspace: String,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            contact_points: vec!["127.0.0.1".to_string()],
            port: 9042,
            keyspace: "test_keyspace".to_string(),
        }
    }
}

/// Create a test connection to Cassandra
pub async fn create_test_connection(config: TestConfig) -> Result<CassandraClient> {
    let connection_config = ConnectionConfig {
        id: "test-connection".to_string(),
        name: "Test Connection".to_string(),
        contact_points: config.contact_points,
        port: config.port,
        username: None,
        password: None,
        keyspace: Some(config.keyspace),
        datacenter: None,
        tls: false,
        tls_cert_path: None,
    };

    CassandraClient::connect(connection_config).await
}

/// Setup test keyspace and tables
pub async fn setup_test_schema(client: &CassandraClient) -> Result<()> {
    // Create test keyspace
    let create_keyspace = format!(
        "CREATE KEYSPACE IF NOT EXISTS test_keyspace \
         WITH replication = {{'class': 'SimpleStrategy', 'replication_factor': 1}}"
    );

    client
        .execute_query(&create_keyspace, Vec::new(), 100, None, None)
        .await?;

    // Create test table
    let create_table = format!(
        "CREATE TABLE IF NOT EXISTS test_keyspace.users (
            id UUID PRIMARY KEY,
            name TEXT,
            email TEXT,
            age INT
        )"
    );

    client
        .execute_query(&create_table, Vec::new(), 100, None, None)
        .await?;

    Ok(())
}

/// Cleanup test schema
pub async fn cleanup_test_schema(client: &CassandraClient) -> Result<()> {
    let drop_keyspace = "DROP KEYSPACE IF EXISTS test_keyspace";
    client
        .execute_query(drop_keyspace, Vec::new(), 100, None, None)
        .await?;
    Ok(())
}

/// Insert test data
pub async fn insert_test_data(client: &CassandraClient, count: usize) -> Result<()> {
    use uuid::Uuid;
    use cdrs_tokio::types::Value;

    for i in 0..count {
        let id = Uuid::new_v4();
        let insert = format!(
            "INSERT INTO test_keyspace.users (id, name, email, age) VALUES (?, ?, ?, ?)"
        );

        let values = vec![
            Value::Uuid(id),
            Value::Text(format!("User {}", i)),
            Value::Text(format!("user{}@example.com", i)),
            Value::Int(i as i32),
        ];

        client
            .execute_query(&insert, values, 100, None, None)
            .await?;
    }

    Ok(())
}

/// Wait for Cassandra to be ready (for CI/CD environments)
pub async fn wait_for_cassandra(contact_points: &[String], port: u16, timeout: Duration) -> Result<()> {
    use std::time::Instant;
    let start = Instant::now();

    while start.elapsed() < timeout {
        // Try to connect
        let config = ConnectionConfig {
            id: "health-check".to_string(),
            name: "Health Check".to_string(),
            contact_points: contact_points.to_vec(),
            port,
            username: None,
            password: None,
            keyspace: None,
            datacenter: None,
            tls: false,
            tls_cert_path: None,
        };

        if CassandraClient::connect(config).await.is_ok() {
            return Ok(());
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    }

    Err(anyhow::anyhow!("Cassandra not ready within timeout"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore] // Only run when explicitly requested
    async fn test_integration_setup() {
        let config = TestConfig::default();
        let client = create_test_connection(config).await.unwrap();
        
        setup_test_schema(&client).await.unwrap();
        insert_test_data(&client, 10).await.unwrap();
        
        // Query the data
        let result = client
            .execute_query(
                "SELECT * FROM test_keyspace.users LIMIT 10",
                Vec::new(),
                100,
                None,
                None,
            )
            .await
            .unwrap();

        assert!(!result.rows.is_empty());
        
        cleanup_test_schema(&client).await.unwrap();
    }
}

