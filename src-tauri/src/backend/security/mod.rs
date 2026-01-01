use anyhow::{Context, Result};
use secret_service::{EncryptionType, SecretService};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::{debug, error, info};

/// Secure credential storage using OS keyring (libsecret on Linux)
pub struct CredentialStore {
    service: SecretService<'static>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCredentials {
    pub username: Option<String>,
    pub password: Option<String>,
}

impl CredentialStore {
    pub async fn new() -> Result<Self> {
        let service = SecretService::connect(EncryptionType::Dh)
            .await
            .context("Failed to initialize SecretService")?;

        Ok(Self { service })
    }

    /// Store credentials for a connection
    pub async fn store_credentials(
        &self,
        connection_id: &str,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<()> {
        info!("Storing credentials for connection: {}", connection_id);

        let mut attributes = HashMap::new();
        attributes.insert("connection_id", connection_id);
        attributes.insert("application", "cassandra-workbench");

        let mut secret_data = HashMap::new();
        if let Some(u) = username {
            secret_data.insert("username", u);
        }
        if let Some(p) = password {
            secret_data.insert("password", p);
        }

        let secret_json = serde_json::to_string(&secret_data)
            .context("Failed to serialize credentials")?;

        // Get default collection
        let collection = self.service
            .get_default_collection()
            .await
            .context("Failed to get default collection")?;

        collection
            .create_item(
                &format!("Cassandra Workbench - {}", connection_id),
                attributes,
                secret_json.as_bytes(),
                false,
                "text/plain",
            )
            .await
            .context("Failed to store credentials in keyring")?;

        info!("Credentials stored successfully");
        Ok(())
    }

    /// Retrieve credentials for a connection
    pub async fn get_credentials(&self, connection_id: &str) -> Result<Option<StoredCredentials>> {
        debug!("Retrieving credentials for connection: {}", connection_id);

        let mut attributes = HashMap::new();
        attributes.insert("connection_id", connection_id);
        attributes.insert("application", "cassandra-workbench");

        let search_result = self.service
            .search_items(attributes)
            .await
            .context("Failed to search keyring")?;

        // Check unlocked items first, then locked
        let item = if let Some(item) = search_result.unlocked.first() {
            item
        } else if let Some(locked_item) = search_result.locked.first() {
            // Unlock the item if it's locked
            locked_item.unlock().await.context("Failed to unlock item")?;
            // After unlocking, the item should be accessible
            // Re-search or use the locked_item reference
            // Note: unlock() modifies the item in place, so we can use locked_item
            locked_item
        } else {
            debug!("No credentials found for connection");
            return Ok(None);
        };

        let secret = item
            .get_secret()
            .await
            .context("Failed to retrieve secret")?;

        let secret_str = String::from_utf8(secret)
            .context("Failed to decode secret")?;

        let secret_data: HashMap<String, String> = serde_json::from_str(&secret_str)
            .context("Failed to parse credentials")?;

        Ok(Some(StoredCredentials {
            username: secret_data.get("username").cloned(),
            password: secret_data.get("password").cloned(),
        }))
    }

    /// Delete credentials for a connection
    pub async fn delete_credentials(&self, connection_id: &str) -> Result<()> {
        info!("Deleting credentials for connection: {}", connection_id);

        let mut attributes = HashMap::new();
        attributes.insert("connection_id", connection_id);
        attributes.insert("application", "cassandra-workbench");

        let search_result = self.service
            .search_items(attributes)
            .await
            .context("Failed to search keyring")?;

        // Delete all matching items (both unlocked and locked)
        for item in search_result.unlocked {
            item.delete().await.context("Failed to delete credential")?;
        }
        
        for locked_item in search_result.locked {
            // Unlock first if needed, then delete
            locked_item.unlock().await.context("Failed to unlock item for deletion")?;
            locked_item.delete().await.context("Failed to delete credential")?;
        }

        info!("Credentials deleted successfully");
        Ok(())
    }
}
