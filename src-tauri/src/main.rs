// Prevents additional console window on Windows in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;

use backend::ipc;
use tracing_subscriber;

fn main() {
    // Initialize tracing for structured logging
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ipc::connect_cluster,
            ipc::disconnect_cluster,
            ipc::refresh_metadata,
            ipc::execute_query,
            ipc::cancel_query,
            ipc::get_keyspaces,
            ipc::get_tables,
            ipc::get_table_schema,
            ipc::save_connection,
            ipc::load_connections,
            ipc::delete_connection,
            ipc::get_query_history,
            ipc::export_results,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

