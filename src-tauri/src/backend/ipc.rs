use crate::backend::cassandra::client::{CassandraClient, ConnectionConfig};
use crate::backend::cassandra::metadata::MetadataCache;
use crate::backend::cassandra::paging::PagingState;
use crate::backend::query::executor::QueryExecutor;
use crate::backend::security::CredentialStore;
use anyhow::{Context, Result};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{timeout, Duration};
use tracing::{error, info};
use uuid::Uuid;

/// Global application state
struct AppState {
    clients: Arc<DashMap<String, Arc<CassandraClient>>>,
    credential_store: Arc<RwLock<Option<CredentialStore>>>,
    query_history: Arc<RwLock<Vec<QueryHistoryEntry>>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            clients: Arc::new(DashMap::new()),
            credential_store: Arc::new(RwLock::new(None)),
            query_history: Arc::new(RwLock::new(Vec::new())),
        }
    }

    async fn get_credential_store(&self) -> Result<CredentialStore> {
        let mut store = self.credential_store.write().await;
        if store.is_none() {
            *store = Some(CredentialStore::new().await?);
        }
        // Note: CredentialStore doesn't implement Clone, so we return a reference
        // In practice, we'll need to restructure this or implement Clone for CredentialStore
        // For now, we'll create a new one each time (not ideal but works)
        CredentialStore::new().await
    }
}

// Use a static mutex for app state (simplified - in production use proper state management)
lazy_static::lazy_static! {
    static ref APP_STATE: Arc<RwLock<AppState>> = Arc::new(RwLock::new(AppState::new()));
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionRequest {
    pub id: String,
    pub name: String,
    pub contact_points: Vec<String>,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub keyspace: Option<String>,
    pub datacenter: Option<String>,
    pub tls: bool,
    pub save_credentials: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryRequest {
    pub connection_id: String,
    pub query: String,
    pub page_size: Option<i32>,
    pub paging_state: Option<String>, // Base64 encoded
    pub auto_apply_limit: bool,
    pub query_id: Option<String>, // UUID for cancellation
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryHistoryEntry {
    pub id: String,
    pub connection_id: String,
    pub query: String,
    pub timestamp: i64,
    pub execution_time_ms: Option<u64>,
}

/// Connect to a Cassandra cluster
#[tauri::command]
pub async fn connect_cluster(request: ConnectionRequest) -> Result<String, String> {
    info!("Connecting to cluster: {}", request.name);

    let state = APP_STATE.read().await;

    // Load credentials from keyring if not provided
    let (username, password) = if request.username.is_some() && request.password.is_some() {
        (request.username.clone(), request.password.clone())
    } else {
        let cred_store = state.get_credential_store().await
            .map_err(|e| format!("Failed to initialize credential store: {}", e))?;
        
        let creds = cred_store
            .get_credentials(&request.id)
            .await
            .map_err(|e| format!("Failed to load credentials: {}", e))?;

        if let Some(c) = creds {
            (c.username, c.password)
        } else {
            (None, None)
        }
    };

    // Save credentials if requested
    if request.save_credentials {
        let cred_store = state.get_credential_store().await
            .map_err(|e| format!("Failed to initialize credential store: {}", e))?;
        
        if let Err(e) = cred_store
            .store_credentials(&request.id, username.as_deref(), password.as_deref())
            .await
        {
            error!("Failed to save credentials: {}", e);
        }
    }

    let config = ConnectionConfig {
        id: request.id.clone(),
        name: request.name.clone(),
        contact_points: request.contact_points,
        port: request.port,
        username,
        password,
        keyspace: request.keyspace,
        datacenter: request.datacenter,
        tls: request.tls,
        tls_cert_path: None,
    };

    // Add timeout to connection attempt (30 seconds)
    let connect_future = CassandraClient::connect(config);
    let client = timeout(Duration::from_secs(30), connect_future)
        .await
        .map_err(|_| "Connection timeout: Failed to connect within 30 seconds".to_string())?
        .map_err(|e| format!("Failed to connect: {}", e))?;

    let client_arc = Arc::new(client);
    state.clients.insert(request.id.clone(), client_arc);

    info!("Successfully connected to cluster: {}", request.name);
    Ok("Connected successfully".to_string())
}

/// Disconnect from a cluster
#[tauri::command]
pub async fn disconnect_cluster(connection_id: String) -> Result<(), String> {
    info!("Disconnecting from cluster: {}", connection_id);

    let state = APP_STATE.read().await;
    state.clients.remove(&connection_id);

    info!("Disconnected from cluster: {}", connection_id);
    Ok(())
}

/// Refresh metadata cache
#[tauri::command]
pub async fn refresh_metadata(connection_id: String) -> Result<String, String> {
    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    client.refresh_metadata()
        .await
        .map_err(|e| format!("Failed to refresh metadata: {}", e))?;

    Ok("Metadata refreshed".to_string())
}

/// Execute a CQL query
#[tauri::command]
pub async fn execute_query(request: QueryRequest) -> Result<serde_json::Value, String> {
    let start_time = std::time::Instant::now();

    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&request.connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    let executor = QueryExecutor::new(client.clone());
    
    // Decode paging state if provided
    let paging_state = request.paging_state.and_then(|ps| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(ps).ok().map(|bytes| PagingState::new(bytes))
    });

    let query_id = request.query_id
        .and_then(|id| Uuid::parse_str(&id).ok())
        .unwrap_or_else(Uuid::new_v4);
    
    let exec_result = executor
        .execute(&request.query, request.page_size, paging_state, request.auto_apply_limit, Some(query_id))
        .await
        .map_err(|e| format!("Query execution failed: {}", e))?;

    let execution_time = start_time.elapsed().as_millis() as u64;

    // Add to query history
    let history_entry = QueryHistoryEntry {
        id: Uuid::new_v4().to_string(),
        connection_id: request.connection_id.clone(),
        query: request.query.clone(),
        timestamp: chrono::Utc::now().timestamp(),
        execution_time_ms: Some(execution_time),
    };

    state.query_history.write().await.push(history_entry);

    // Convert to JSON
    exec_result.to_json()
        .map_err(|e| format!("Failed to serialize result: {}", e))
}

/// Cancel a running query
#[tauri::command]
pub async fn cancel_query(connection_id: String, query_id: String) -> Result<bool, String> {
    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    let uuid = Uuid::parse_str(&query_id)
        .map_err(|e| format!("Invalid query ID: {}", e))?;

    Ok(client.cancel_query(uuid))
}

/// Get all keyspaces
#[tauri::command]
pub async fn get_keyspaces(connection_id: String) -> Result<serde_json::Value, String> {
    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    let cache = client.metadata_cache();
    let cache_guard = cache.read().await;
    let keyspaces = cache_guard.get_keyspaces();

    serde_json::to_value(keyspaces)
        .map_err(|e| format!("Failed to serialize keyspaces: {}", e))
}

/// Get tables for a keyspace
#[tauri::command]
pub async fn get_tables(connection_id: String, keyspace: String) -> Result<serde_json::Value, String> {
    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    let cache = client.metadata_cache();
    let cache_guard = cache.read().await;
    let tables = cache_guard.get_tables(&keyspace)
        .ok_or_else(|| "Keyspace not found".to_string())?;

    serde_json::to_value(tables)
        .map_err(|e| format!("Failed to serialize tables: {}", e))
}

/// Get table schema details
#[tauri::command]
pub async fn get_table_schema(
    connection_id: String,
    keyspace: String,
    table: String,
) -> Result<serde_json::Value, String> {
    let state = APP_STATE.read().await;
    let client = state.clients
        .get(&connection_id)
        .ok_or_else(|| "Connection not found".to_string())?;

    let cache = client.metadata_cache();
    let cache_guard = cache.read().await;
    
    let table_meta = cache_guard.get_table(&keyspace, &table)
        .ok_or_else(|| "Table not found".to_string())?;

    let columns = cache_guard.get_columns(&keyspace, &table)
        .unwrap_or(&[]);

    Ok(serde_json::json!({
        "table": table_meta,
        "columns": columns,
    }))
}

/// Save connection configuration (without credentials)
#[tauri::command]
pub async fn save_connection(config: ConnectionRequest) -> Result<(), String> {
    // In a real implementation, save to a config file or database
    // For now, just return success
    Ok(())
}

/// Load saved connections
#[tauri::command]
pub async fn load_connections() -> Result<serde_json::Value, String> {
    // In a real implementation, load from config file or database
    Ok(serde_json::json!([]))
}

/// Delete a saved connection
#[tauri::command]
pub async fn delete_connection(connection_id: String) -> Result<(), String> {
    let state = APP_STATE.read().await;
    
    // Remove from active connections
    state.clients.remove(&connection_id);
    
    // Delete credentials
    if let Ok(cred_store) = state.get_credential_store().await {
        cred_store
            .delete_credentials(&connection_id)
            .await
            .map_err(|e| format!("Failed to delete credentials: {}", e))?;
    }

    Ok(())
}

/// Get query history
#[tauri::command]
pub async fn get_query_history(connection_id: Option<String>) -> Result<serde_json::Value, String> {
    let state = APP_STATE.read().await;
    let history = state.query_history.read().await;

    let filtered: Vec<_> = if let Some(conn_id) = connection_id {
        history.iter()
            .filter(|e| e.connection_id == conn_id)
            .cloned()
            .collect()
    } else {
        history.clone()
    };

    serde_json::to_value(filtered)
        .map_err(|e| format!("Failed to serialize history: {}", e))
}

/// Export query results
#[tauri::command]
pub async fn export_results(
    results: serde_json::Value,
    format: String,
    file_path: String,
) -> Result<(), String> {
    // Implementation would write to file based on format (CSV, JSON)
    // This is a placeholder
    Ok(())
}


