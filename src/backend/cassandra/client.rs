use crate::backend::cassandra::metadata::MetadataCache;
use crate::backend::cassandra::paging::PagingState;
use anyhow::{Context, Result};
use cdrs_tokio::cluster::session::{Session, SessionBuilder};
use cdrs_tokio::cluster::{NodeTcpConfigBuilder, TcpConnectionManager};
use cdrs_tokio::load_balancing::RoundRobin;
use cdrs_tokio::query::QueryExecutor;
use cdrs_tokio::retry::DefaultRetryPolicy;
use cdrs_tokio::types::prelude::*;
use cdrs_tokio::types::IntoRustByName;
use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};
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
    session: Arc<Session<cdrs_tokio::cluster::TcpConnectionManager>>,
    metadata_cache: Arc<RwLock<MetadataCache>>,
    config: ConnectionConfig,
    active_queries: Arc<DashMap<Uuid, CancellationToken>>,
}

impl CassandraClient {
    /// Create a new Cassandra client and establish connection
    pub async fn connect(config: ConnectionConfig) -> Result<Self> {
        info!("Connecting to Cassandra cluster: {}", config.name);

        // Build node configuration
        let mut node_config_builder = NodeTcpConfigBuilder::new();
        
        for contact_point in &config.contact_points {
            node_config_builder = node_config_builder.with_contact_point(contact_point.clone(), config.port);
        }

        // Configure authentication if provided
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            node_config_builder = node_config_builder.with_authenticator(
                cdrs_tokio::authenticators::PasswordAuthenticator::new(username.clone(), password.clone())
            );
        }

        // Build session with connection pooling
        let session_builder = SessionBuilder::new()
            .with_connection_manager(TcpConnectionManager::new(node_config_builder.build()?))
            .with_load_balancing(RoundRobin::new())
            .with_retry_policy(DefaultRetryPolicy);

        let session = session_builder.build()
            .context("Failed to build Cassandra session")?;

        // Test connection
        session.query("SELECT release_version FROM system.local", &[]).await
            .context("Failed to execute test query")?;

        info!("Successfully connected to Cassandra cluster: {}", config.name);

        let client = Self {
            session: Arc::new(session),
            metadata_cache: Arc::new(RwLock::new(MetadataCache::new())),
            config,
            active_queries: Arc::new(DashMap::new()),
        };

        // Load initial metadata
        client.refresh_metadata().await?;

        Ok(client)
    }

    /// Execute a CQL query with optional paging state and cancellation token
    pub async fn execute_query(
        &self,
        query: &str,
        values: Vec<cdrs_tokio::types::Value>,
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

        let mut query_builder = cdrs_tokio::query::QueryBuilder::new(query);
        
        // Set page size for pagination
        query_builder = query_builder.with_page_size(page_size);

        // Restore paging state if provided
        if let Some(state) = paging_state {
            query_builder = query_builder.with_paging_state(state.into());
        }

        let query = query_builder.finalize();

        // Execute query with cancellation support
        let query_future = self.session.query(query, &values);
        
        let result = if let Some(token) = cancellation_token {
            tokio::select! {
                result = query_future => result,
                _ = token.cancelled() => {
                    return Err(anyhow::anyhow!("Query cancelled during execution"));
                }
            }
        } else {
            query_future.await
        };

        let result = result.context("Query execution failed")?;

        // Check cancellation again after query completes
        if let Some(ref token) = cancellation_token {
            if token.is_cancelled() {
                return Err(anyhow::anyhow!("Query cancelled after execution"));
            }
        }

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse query rows")?;

        let paging_state = result.get_body()?
            .get_paging_state()
            .map(|ps| PagingState::from(ps.clone()));

        Ok(QueryResult {
            rows,
            paging_state,
            column_specs: result.get_body()?.get_column_specs().cloned(),
        })
    }

    /// Execute a query with automatic cancellation token management
    pub async fn execute_query_with_id(
        &self,
        query_id: Uuid,
        query: &str,
        values: Vec<cdrs_tokio::types::Value>,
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
        cache.refresh(&self.session).await?;
        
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
        if let Some((_, token)) = self.active_queries.get(&query_id) {
            token.cancel();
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
    pub rows: Vec<cdrs_tokio::types::Rows>,
    pub paging_state: Option<PagingState>,
    pub column_specs: Option<Vec<cdrs_tokio::types::ColumnSpec>>,
}

impl QueryResult {
    /// Convert rows to JSON format for frontend consumption
    pub fn to_json(&self) -> Result<serde_json::Value> {
        let mut json_rows = Vec::new();

        for row_set in &self.rows {
            for row in row_set {
                let mut json_row = serde_json::Map::new();
                
                if let Some(cols) = &self.column_specs {
                    for col in cols {
                        if let Ok(value) = row.get_by_name(&col.name) {
                            json_row.insert(
                                col.name.clone(),
                                self.value_to_json(value),
                            );
                        }
                    }
                }
                
                json_rows.push(serde_json::Value::Object(json_row));
            }
        }

        Ok(serde_json::json!({
            "rows": json_rows,
            "has_more": self.paging_state.is_some(),
        }))
    }

    fn value_to_json(&self, value: &cdrs_tokio::types::Value) -> serde_json::Value {
        match value {
            cdrs_tokio::types::Value::Ascii(s) | cdrs_tokio::types::Value::Text(s) => {
                serde_json::Value::String(s.clone())
            }
            cdrs_tokio::types::Value::Int(i) => serde_json::Value::Number((*i).into()),
            cdrs_tokio::types::Value::BigInt(i) => serde_json::Value::Number((*i).into()),
            cdrs_tokio::types::Value::Counter(i) => serde_json::Value::Number((*i).into()),
            cdrs_tokio::types::Value::Float(f) => {
                serde_json::Value::Number(serde_json::Number::from_f64(*f as f64).unwrap_or(0.into()))
            }
            cdrs_tokio::types::Value::Double(d) => {
                serde_json::Value::Number(serde_json::Number::from_f64(*d).unwrap_or(0.into()))
            }
            cdrs_tokio::types::Value::Boolean(b) => serde_json::Value::Bool(*b),
            cdrs_tokio::types::Value::Uuid(u) => serde_json::Value::String(u.to_string()),
            cdrs_tokio::types::Value::Blob(b) => {
                serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(b))
            }
            cdrs_tokio::types::Value::Timestamp(t) => {
                serde_json::Value::Number((*t).into())
            }
            cdrs_tokio::types::Value::Date(d) => {
                serde_json::Value::Number((*d).into())
            }
            cdrs_tokio::types::Value::Time(t) => {
                serde_json::Value::Number((*t).into())
            }
            cdrs_tokio::types::Value::List(l) => {
                serde_json::Value::Array(l.iter().map(|v| self.value_to_json(v)).collect())
            }
            cdrs_tokio::types::Value::Map(m) => {
                let mut map = serde_json::Map::new();
                for (k, v) in m {
                    map.insert(
                        self.value_to_json(k).as_str().unwrap_or("").to_string(),
                        self.value_to_json(v),
                    );
                }
                serde_json::Value::Object(map)
            }
            cdrs_tokio::types::Value::Set(s) => {
                serde_json::Value::Array(s.iter().map(|v| self.value_to_json(v)).collect())
            }
            cdrs_tokio::types::Value::Inet(i) => serde_json::Value::String(i.to_string()),
            cdrs_tokio::types::Value::Null => serde_json::Value::Null,
            _ => serde_json::Value::String(format!("{:?}", value)),
        }
    }
}

