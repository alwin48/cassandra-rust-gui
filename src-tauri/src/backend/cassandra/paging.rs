use cdrs_tokio::types::CBytes;
use serde::{Deserialize, Serialize};

/// Paging state for Cassandra query pagination
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PagingState {
    pub state: Vec<u8>,
}

impl From<CBytes> for PagingState {
    fn from(bytes: CBytes) -> Self {
        Self {
            state: bytes.as_slice().unwrap_or(&[]).to_vec(),
        }
    }
}

impl From<PagingState> for CBytes {
    fn from(state: PagingState) -> Self {
        CBytes::new(state.state)
    }
}

impl PagingState {
    pub fn new(state: Vec<u8>) -> Self {
        Self { state }
    }

    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }
}
