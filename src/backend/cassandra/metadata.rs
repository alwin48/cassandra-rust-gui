use anyhow::{Context, Result};
use cdrs_tokio::cluster::session::Session;
use cdrs_tokio::query::QueryExecutor;
use cdrs_tokio::types::prelude::*;
use cdrs_tokio::types::IntoRustByName;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::{debug, info};

/// Cached metadata about Cassandra schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataCache {
    pub keyspaces: Vec<KeyspaceMetadata>,
    pub tables: HashMap<String, Vec<TableMetadata>>, // keyspace -> tables
    pub columns: HashMap<String, Vec<ColumnMetadata>>, // keyspace.table -> columns
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyspaceMetadata {
    pub name: String,
    pub replication: HashMap<String, String>,
    pub durable_writes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableMetadata {
    pub keyspace: String,
    pub name: String,
    pub partition_keys: Vec<PartitionKey>,
    pub clustering_keys: Vec<ClusteringKey>,
    pub clustering_order: Vec<ClusteringOrder>,
    pub indexes: Vec<IndexMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionKey {
    pub name: String,
    pub position: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusteringKey {
    pub name: String,
    pub position: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusteringOrder {
    pub name: String,
    pub order: String, // ASC or DESC
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnMetadata {
    pub keyspace: String,
    pub table: String,
    pub name: String,
    pub data_type: String,
    pub position: i32,
    pub kind: String, // partition_key, clustering_key, regular, static
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexMetadata {
    pub keyspace: String,
    pub table: String,
    pub name: String,
    pub kind: String,
    pub options: HashMap<String, String>,
}

impl MetadataCache {
    pub fn new() -> Self {
        Self {
            keyspaces: Vec::new(),
            tables: HashMap::new(),
            columns: HashMap::new(),
        }
    }

    /// Refresh metadata from Cassandra system tables
    pub async fn refresh<S>(&mut self, session: &Session<S>) -> Result<()>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        info!("Refreshing metadata cache from system tables");

        // Clear existing cache
        self.keyspaces.clear();
        self.tables.clear();
        self.columns.clear();

        // Load keyspaces
        self.load_keyspaces(session).await?;

        // Load tables for each keyspace
        for keyspace in &self.keyspaces.clone() {
            self.load_tables(session, &keyspace.name).await?;
            self.load_columns(session, &keyspace.name).await?;
        }

        info!("Metadata cache refresh complete: {} keyspaces, {} tables",
            self.keyspaces.len(),
            self.tables.values().map(|t| t.len()).sum::<usize>()
        );

        Ok(())
    }

    async fn load_keyspaces<S>(&mut self, session: &Session<S>) -> Result<()>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        let query = "SELECT keyspace_name, replication, durable_writes FROM system_schema.keyspaces";
        let result = session.query(query, &[]).await
            .context("Failed to query keyspaces")?;

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse keyspace rows")?;

        for row_set in rows {
            for row in row_set {
                let keyspace_name: String = row.get_by_name("keyspace_name")
                    .context("Missing keyspace_name")?;

                let replication_map: cdrs_tokio::types::Map = row.get_by_name("replication")
                    .context("Missing replication")?;

                let mut replication = HashMap::new();
                for (k, v) in replication_map {
                    if let (cdrs_tokio::types::Value::Ascii(key), cdrs_tokio::types::Value::Ascii(val)) = (k, v) {
                        replication.insert(key, val);
                    }
                }

                let durable_writes: bool = row.get_by_name("durable_writes")
                    .unwrap_or(false);

                self.keyspaces.push(KeyspaceMetadata {
                    name: keyspace_name,
                    replication,
                    durable_writes,
                });
            }
        }

        Ok(())
    }

    async fn load_tables<S>(&mut self, session: &Session<S>, keyspace: &str) -> Result<()>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        let query = format!(
            "SELECT table_name FROM system_schema.tables WHERE keyspace_name = ?",
        );
        let mut values = Vec::new();
        values.push(cdrs_tokio::types::Value::Text(keyspace.to_string()));

        let result = session.query(&query, &values).await
            .context("Failed to query tables")?;

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse table rows")?;

        let mut tables = Vec::new();

        for row_set in rows {
            for row in row_set {
                let table_name: String = row.get_by_name("table_name")
                    .context("Missing table_name")?;

                // Load partition keys and clustering keys
                let (partition_keys, clustering_keys, clustering_order) = 
                    self.load_table_keys(session, keyspace, &table_name).await?;

                // Load indexes
                let indexes = self.load_indexes(session, keyspace, &table_name).await?;

                tables.push(TableMetadata {
                    keyspace: keyspace.to_string(),
                    name: table_name,
                    partition_keys,
                    clustering_keys,
                    clustering_order,
                    indexes,
                });
            }
        }

        self.tables.insert(keyspace.to_string(), tables);
        Ok(())
    }

    async fn load_table_keys<S>(
        &self,
        session: &Session<S>,
        keyspace: &str,
        table: &str,
    ) -> Result<(Vec<PartitionKey>, Vec<ClusteringKey>, Vec<ClusteringOrder>)>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        let query = format!(
            "SELECT column_name, kind, position, clustering_order FROM system_schema.columns \
             WHERE keyspace_name = ? AND table_name = ? ORDER BY position"
        );
        let mut values = Vec::new();
        values.push(cdrs_tokio::types::Value::Text(keyspace.to_string()));
        values.push(cdrs_tokio::types::Value::Text(table.to_string()));

        let result = session.query(&query, &values).await
            .context("Failed to query columns")?;

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse column rows")?;

        let mut partition_keys = Vec::new();
        let mut clustering_keys = Vec::new();
        let mut clustering_order = Vec::new();

        for row_set in rows {
            for row in row_set {
                let column_name: String = row.get_by_name("column_name")
                    .context("Missing column_name")?;
                let kind: String = row.get_by_name("kind")
                    .context("Missing kind")?;
                let position: i32 = row.get_by_name("position")
                    .context("Missing position")?;
                let order: Option<String> = row.get_by_name("clustering_order").ok();

                match kind.as_str() {
                    "partition_key" => {
                        partition_keys.push(PartitionKey {
                            name: column_name,
                            position,
                        });
                    }
                    "clustering" => {
                        clustering_keys.push(ClusteringKey {
                            name: column_name,
                            position,
                        });
                        if let Some(order_str) = order {
                            clustering_order.push(ClusteringOrder {
                                name: column_name.clone(),
                                order: order_str,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }

        Ok((partition_keys, clustering_keys, clustering_order))
    }

    async fn load_indexes<S>(
        &self,
        session: &Session<S>,
        keyspace: &str,
        table: &str,
    ) -> Result<Vec<IndexMetadata>>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        let query = format!(
            "SELECT index_name, kind, options FROM system_schema.indexes \
             WHERE keyspace_name = ? AND table_name = ?"
        );
        let mut values = Vec::new();
        values.push(cdrs_tokio::types::Value::Text(keyspace.to_string()));
        values.push(cdrs_tokio::types::Value::Text(table.to_string()));

        let result = session.query(&query, &values).await
            .context("Failed to query indexes")?;

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse index rows")?;

        let mut indexes = Vec::new();

        for row_set in rows {
            for row in row_set {
                let index_name: String = row.get_by_name("index_name")
                    .context("Missing index_name")?;
                let kind: String = row.get_by_name("kind")
                    .unwrap_or_else(|_| "unknown".to_string());
                let options_map: Option<cdrs_tokio::types::Map> = row.get_by_name("options").ok();

                let mut options = HashMap::new();
                if let Some(map) = options_map {
                    for (k, v) in map {
                        if let (cdrs_tokio::types::Value::Ascii(key), cdrs_tokio::types::Value::Ascii(val)) = (k, v) {
                            options.insert(key, val);
                        }
                    }
                }

                indexes.push(IndexMetadata {
                    keyspace: keyspace.to_string(),
                    table: table.to_string(),
                    name: index_name,
                    kind,
                    options,
                });
            }
        }

        Ok(indexes)
    }

    async fn load_columns<S>(&mut self, session: &Session<S>, keyspace: &str) -> Result<()>
    where
        S: cdrs_tokio::cluster::ConnectionManager + Send + Sync,
    {
        let query = format!(
            "SELECT table_name, column_name, kind, type, position FROM system_schema.columns \
             WHERE keyspace_name = ? ORDER BY table_name, position"
        );
        let mut values = Vec::new();
        values.push(cdrs_tokio::types::Value::Text(keyspace.to_string()));

        let result = session.query(&query, &values).await
            .context("Failed to query columns")?;

        let rows = result.get_body()?.into_rows()
            .context("Failed to parse column rows")?;

        let mut columns_by_table: HashMap<String, Vec<ColumnMetadata>> = HashMap::new();

        for row_set in rows {
            for row in row_set {
                let table_name: String = row.get_by_name("table_name")
                    .context("Missing table_name")?;
                let column_name: String = row.get_by_name("column_name")
                    .context("Missing column_name")?;
                let kind: String = row.get_by_name("kind")
                    .context("Missing kind")?;
                let data_type: String = row.get_by_name("type")
                    .context("Missing type")?;
                let position: i32 = row.get_by_name("position")
                    .context("Missing position")?;

                let table_key = format!("{}.{}", keyspace, table_name);
                columns_by_table
                    .entry(table_key)
                    .or_insert_with(Vec::new)
                    .push(ColumnMetadata {
                        keyspace: keyspace.to_string(),
                        table: table_name,
                        name: column_name,
                        data_type,
                        position,
                        kind,
                    });
            }
        }

        self.columns.extend(columns_by_table);
        Ok(())
    }

    /// Get all keyspaces
    pub fn get_keyspaces(&self) -> &[KeyspaceMetadata] {
        &self.keyspaces
    }

    /// Get tables for a keyspace
    pub fn get_tables(&self, keyspace: &str) -> Option<&[TableMetadata]> {
        self.tables.get(keyspace).map(|v| v.as_slice())
    }

    /// Get columns for a table
    pub fn get_columns(&self, keyspace: &str, table: &str) -> Option<&[ColumnMetadata]> {
        let key = format!("{}.{}", keyspace, table);
        self.columns.get(&key).map(|v| v.as_slice())
    }

    /// Get table metadata
    pub fn get_table(&self, keyspace: &str, table: &str) -> Option<&TableMetadata> {
        self.tables.get(keyspace)?
            .iter()
            .find(|t| t.name == table)
    }
}

