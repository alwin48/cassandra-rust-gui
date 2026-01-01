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
        let service = SecretService::new(EncryptionType::Dh)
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

        self.service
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

        let items = self.service
            .search_items(attributes)
            .await
            .context("Failed to search keyring")?;

        if items.is_empty() {
            debug!("No credentials found for connection");
            return Ok(None);
        }

        let secret = self.service
            .get_secret(&items[0])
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

        let items = self.service
            .search_items(attributes)
            .await
            .context("Failed to search keyring")?;

        for item in items {
            self.service
                .delete_item(&item)
                .await
                .context("Failed to delete credential")?;
        }

        info!("Credentials deleted successfully");
        Ok(())
    }
}

