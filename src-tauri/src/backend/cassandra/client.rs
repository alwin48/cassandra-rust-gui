use crate::backend::cassandra::metadata::MetadataCache;
use crate::backend::cassandra::paging::PagingState;
use anyhow::{Context, Result};
use cdrs_tokio::cluster::session::{Session, SessionBuilder, TcpSessionBuilder};
use cdrs_tokio::cluster::NodeTcpConfigBuilder;
use cdrs_tokio::load_balancing::RoundRobinLoadBalancingStrategy;
use cdrs_tokio::transport::TransportTcp;
use cdrs_tokio::query::*;
use cdrs_tokio::query_values;
use cdrs_tokio::types::prelude::*;
// ResponseBody is in cdrs_tokio::frame::response::result
// We'll match on it directly without importing
use cdrs_tokio::types::value::Value;
use cdrs_tokio::types::IntoRustByName;
// In cdrs-tokio 8.x, Value wraps CQL values
// We'll work with Value directly and extract CQL values when needed
pub(crate) type CqlValue = Value; // Alias for clarity
// ColumnSpec - will be obtained from response body
pub(crate) type ColumnSpec = (String, String); // Simplified: (name, type) - will fix when we find the actual type
use base64::Engine;

// Type alias for the Session type we use
pub(crate) type CassandraSession = Session<TransportTcp, cdrs_tokio::cluster::TcpConnectionManager, RoundRobinLoadBalancingStrategy<TransportTcp, cdrs_tokio::cluster::TcpConnectionManager>>;
use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info};
use uuid::Uuid;

/// Connection configuration for a Cassandra cluster
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    pub contact_points: Vec<String>,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub keyspace: Option<String>,
    pub datacenter: Option<String>,
    pub tls: bool,
    pub tls_cert_path: Option<String>,
}

/// Active Cassandra client session with connection pooling
pub struct CassandraClient {
    session: Arc<CassandraSession>,
    metadata_cache: Arc<RwLock<MetadataCache>>,
    config: ConnectionConfig,
    active_queries: Arc<DashMap<Uuid, CancellationToken>>,
}

impl CassandraClient {
    /// Build QueryValues from a Vec of CQLValue
    /// This is a workaround since query_values! macro doesn't accept Vec directly
    fn build_query_values_from_vec(values: Vec<CqlValue>) -> QueryValues {
        // CqlValue is Value, so we can use them directly
        let value_vec: Vec<Value> = values;
        
        // Unfortunately, query_values! macro requires compile-time known arguments
        // We'll need to use a macro that expands at compile time
        // For runtime values, we'll use a match on length and manually expand
        // This is not ideal but works for common cases
        macro_rules! build_qv {
            ($($idx:expr),*) => {
                query_values!($(value_vec[$idx]),*)
            };
        }
        
        match value_vec.len() {
            0 => query_values!(),
            1 => query_values!(value_vec[0].clone()),
            2 => query_values!(value_vec[0].clone(), value_vec[1].clone()),
            3 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone()),
            4 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone(), value_vec[3].clone()),
            5 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone(), value_vec[3].clone(), value_vec[4].clone()),
            6 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone(), value_vec[3].clone(), value_vec[4].clone(), value_vec[5].clone()),
            7 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone(), value_vec[3].clone(), value_vec[4].clone(), value_vec[5].clone(), value_vec[6].clone()),
            8 => query_values!(value_vec[0].clone(), value_vec[1].clone(), value_vec[2].clone(), value_vec[3].clone(), value_vec[4].clone(), value_vec[5].clone(), value_vec[6].clone(), value_vec[7].clone()),
            _ => {
                // For many values, try to use QueryValues::new if available
                // Otherwise, this is a limitation
                panic!("Too many query values (max 8 supported). Consider using named parameters.")
            }
        }
    }

    /// Create a new Cassandra client and establish connection
    pub async fn connect(config: ConnectionConfig) -> Result<Self> {
        info!("Connecting to Cassandra cluster: {}", config.name);

        // Build node configuration
        let mut node_config_builder = NodeTcpConfigBuilder::new();
        
        for contact_point in &config.contact_points {
            let addr = format!("{}:{}", contact_point, config.port);
            node_config_builder = node_config_builder.with_contact_point(addr.into());
        }

        // Configure authentication if provided
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            node_config_builder = node_config_builder.with_authenticator_provider(
                Arc::new(cdrs_tokio::authenticators::StaticPasswordAuthenticatorProvider::new(
                    username.clone(),
                    password.clone(),
                ))
            );
        }

        // Build cluster config
        let cluster_config = node_config_builder
            .build()
            .await
            .context("Failed to build cluster configuration")?;

        // Build session with round-robin load balancing
        let session = TcpSessionBuilder::new(
            RoundRobinLoadBalancingStrategy::new(),
            cluster_config,
        )
        .build()
        .await
        .context("Failed to build Cassandra session")?;

        // Test connection
        session
            .query("SELECT release_version FROM system.local")
            .await
            .context("Failed to execute test query")?;

        info!("Successfully connected to Cassandra cluster: {}", config.name);

        let client = Self {
            session: Arc::new(session),
            metadata_cache: Arc::new(RwLock::new(MetadataCache::new())),
            config,
            active_queries: Arc::new(DashMap::new()),
        };

        // Load initial metadata - don't fail connection if this fails
        // Metadata can be refreshed later when needed
        if let Err(e) = client.refresh_metadata().await {
            error!("Failed to refresh metadata on connect (non-fatal): {}", e);
            info!("Connection will proceed, metadata can be refreshed later");
        }

        Ok(client)
    }

    /// Execute a CQL query with optional paging state and cancellation token
    pub async fn execute_query(
        &self,
        query: &str,
        values: Vec<CqlValue>,
        page_size: i32,
        paging_state: Option<PagingState>,
        cancellation_token: Option<CancellationToken>,
    ) -> Result<QueryResult> {
        debug!("Executing query: {}", query);

        // Check for cancellation before starting
        if let Some(ref token) = cancellation_token {
            if token.is_cancelled() {
                return Err(anyhow::anyhow!("Query cancelled before execution"));
            }
        }

        // Execute query with cancellation support
        // Note: In cdrs-tokio 8.x, pagination is handled through the response, not query building
        // Page size and paging state are managed via query parameters if supported
        let result = if values.is_empty() {
            self.session.query(query).await
        } else {
            // Convert CqlValue to Value and build QueryValues
            let query_values = Self::build_query_values_from_vec(values);
            self.session.query_with_values(query, query_values).await
        };
        // Handle cancellation if needed
        if let Some(ref token) = cancellation_token {
            if token.is_cancelled() {
                return Err(anyhow::anyhow!("Query cancelled during execution"));
            }
        }

        let result = result.context("Query execution failed")?;

        // Check cancellation again after query completes
        if let Some(ref token) = cancellation_token {
            if token.is_cancelled() {
                return Err(anyhow::anyhow!("Query cancelled after execution"));
            }
        }

        let body = result
            .response_body()
            .context("Failed to get response body")?;

        // Extract paging_state and column_specs before consuming body
        // ResponseBody is an enum - access fields directly
        // In cdrs-tokio 8.x, ResponseBody might be accessed differently
        // For now, set to None - we'll get them from the response if available
        let paging_state = None; // TODO: Extract from body when we find the correct API
        let column_specs = None; // TODO: Extract from body when we find the correct API

        let rows = body
            .into_rows()
            .context("Failed to parse query rows")?;

        Ok(QueryResult {
            rows,
            paging_state,
            column_specs,
        })
    }

    /// Execute a query with automatic cancellation token management
    pub async fn execute_query_with_id(
        &self,
        query_id: Uuid,
        query: &str,
        values: Vec<CqlValue>,
        page_size: i32,
        paging_state: Option<PagingState>,
    ) -> Result<QueryResult> {
        let cancellation_token = CancellationToken::new();
        self.active_queries.insert(query_id, cancellation_token.clone());
        
        let result = self.execute_query(query, values, page_size, paging_state, Some(cancellation_token.clone())).await;
        
        // Remove from active queries on completion
        self.active_queries.remove(&query_id);
        
        result
    }

    /// Refresh metadata cache (keyspaces, tables, columns, etc.)
    pub async fn refresh_metadata(&self) -> Result<()> {
        info!("Refreshing metadata cache");
        
        let mut cache = self.metadata_cache.write().await;
        cache.refresh(&*self.session).await?;
        
        info!("Metadata cache refreshed successfully");
        Ok(())
    }

    /// Get the metadata cache (read-only)
    pub fn metadata_cache(&self) -> Arc<RwLock<MetadataCache>> {
        self.metadata_cache.clone()
    }

    /// Get connection configuration
    pub fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    /// Cancel a running query
    pub fn cancel_query(&self, query_id: Uuid) -> bool {
        if let Some(token_ref) = self.active_queries.get(&query_id) {
            token_ref.cancel();
            self.active_queries.remove(&query_id);
            true
        } else {
            false
        }
    }
}

/// Query execution result with pagination support
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub rows: Vec<Row>,
    pub paging_state: Option<PagingState>,
    pub column_specs: Option<Vec<ColumnSpec>>,
}

impl QueryResult {
    /// Convert rows to JSON format for frontend consumption
    pub fn to_json(&self) -> Result<serde_json::Value> {
        let mut json_rows = Vec::new();

        for row in &self.rows {
            let mut json_row = serde_json::Map::new();
            
            if let Some(cols) = &self.column_specs {
                for col in cols {
                    // col is (name, type) tuple
                    let col_name = &col.0;
                    // Try to get value by name - use IntoRustByName trait with type parameter
                    // Try common types in order
                    let json_value = 
                        if let Ok(s) = IntoRustByName::<String>::get_r_by_name(row, col_name) {
                            serde_json::Value::String(s)
                        } else if let Ok(i) = IntoRustByName::<i32>::get_r_by_name(row, col_name) {
                            serde_json::Value::Number(i.into())
                        } else if let Ok(i) = IntoRustByName::<i64>::get_r_by_name(row, col_name) {
                            serde_json::Value::Number(i.into())
                        } else if let Ok(b) = IntoRustByName::<bool>::get_r_by_name(row, col_name) {
                            serde_json::Value::Bool(b)
                        } else if let Ok(f) = IntoRustByName::<f64>::get_r_by_name(row, col_name) {
                            serde_json::Value::Number(serde_json::Number::from_f64(f).unwrap_or(0.into()))
                        } else {
                            // Fallback: use null if we can't determine the type
                            serde_json::Value::Null
                        };
                    json_row.insert(col_name.clone(), json_value);
                }
            } else {
                // If no column specs, we can't determine column names
                // This case should ideally not happen
            }
            
            json_rows.push(serde_json::Value::Object(json_row));
        }

        Ok(serde_json::json!({
            "rows": json_rows,
            "has_more": self.paging_state.is_some(),
        }))
    }

    fn value_to_json(value: &Value) -> serde_json::Value {
        // Value in cdrs-tokio 8.x - try to extract using get_r methods
        // For now, use a simplified approach that converts Value to JSON
        // In production, you'd want to properly handle all CQL types
        
        // Try to extract as common types using IntoRustByName pattern
        // Since Value doesn't have into_rust, we'll use a workaround
        // Convert to string representation for now - can be improved later
        serde_json::Value::String(format!("{:?}", value))
    }
}
