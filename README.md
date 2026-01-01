# Cassandra Rust GUI

A high-performance Linux desktop GUI workbench for Apache Cassandra, built with Rust and Tauri.

## Features

### Core Functionality
- **Connection Management**: Connect to multiple Cassandra clusters with secure credential storage
- **Schema Explorer**: Browse keyspaces, tables, columns, and indexes in a tree view
- **CQL Query Editor**: Monaco Editor with CQL syntax highlighting and autocomplete
- **Query Results Viewer**: Virtualized table view with pagination support
- **Query Guardrails**: Automatic detection of dangerous queries with warnings
- **Export**: Export query results as CSV or JSON

### Performance & Safety
- **Native Speed**: Rust backend with tokio async runtime
- **Memory Efficient**: Virtualized rendering, never loads all rows at once
- **Query Safety**: Enforces LIMIT, detects missing partition keys, warns on ALLOW FILTERING
- **Secure**: Credentials stored in OS keyring (libsecret on Linux)

## Architecture

- **Frontend**: React + TypeScript with virtualized rendering
- **Desktop Shell**: Tauri
- **Backend**: Rust with tokio async runtime
- **Database Driver**: cdrs-tokio (Cassandra native protocol)

## Development

### Prerequisites
- Rust (latest stable)
- Node.js 18+
- Tauri CLI: `npm install -g @tauri-apps/cli`

### Setup

```bash
# Install frontend dependencies
npm install

# Build and run
npm run tauri dev
```

### Building

```bash
# Development build
npm run tauri build

# Production build (AppImage)
npm run tauri build -- --target x86_64-unknown-linux-gnu
```

## Project Structure

```
src/
 ├── backend/
 │   ├── cassandra/      # Cassandra client, metadata cache, paging
 │   ├── query/          # Query executor and guardrails
 │   ├── security/       # OS keyring integration
 │   └── ipc.rs          # Tauri IPC commands
 ├── components/         # React components
 │   ├── ConnectionManager.tsx
 │   ├── SchemaExplorer.tsx
 │   ├── QueryEditor.tsx
 │   └── ResultsViewer.tsx
 └── main.rs            # Application entry point
```

## Query Guardrails

The application includes several safety features:

- **SELECT * Detection**: Warns if SELECT * is used without LIMIT
- **Partition Key Detection**: Warns if WHERE clause is missing partition keys
- **ALLOW FILTERING Warning**: Alerts on potentially expensive queries
- **Default LIMIT**: Automatically applies LIMIT 1000 if not specified
- **Destructive Operations**: Requires confirmation for DROP/TRUNCATE

## Security

Credentials are stored securely using the OS keyring:
- **Linux**: libsecret (SecretService)
- Credentials are never logged or stored in plaintext
- Each connection's credentials are isolated

## License

MIT

## Contributing

This is a production-quality tool designed for experienced engineers working with real Cassandra clusters. Contributions should maintain the high standards for performance, safety, and correctness.

