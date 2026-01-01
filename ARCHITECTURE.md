# Architecture Documentation

## Overview

This document describes the architecture and design decisions for the Cassandra Rust GUI workbench.

## System Architecture

### Backend (Rust)

#### Core Modules

1. **Cassandra Client** (`src/backend/cassandra/client.rs`)
   - Manages connection pooling per cluster
   - Handles query execution with pagination
   - Provides metadata cache access
   - Implements query cancellation

2. **Metadata Cache** (`src/backend/cassandra/metadata.rs`)
   - Caches keyspaces, tables, columns, indexes
   - Stores partition keys and clustering keys
   - Refreshes on connect and explicit refresh only
   - Thread-safe with RwLock

3. **Query Executor** (`src/backend/query/executor.rs`)
   - Executes queries with guardrails
   - Supports streaming for large result sets
   - Handles pagination state
   - Returns execution results with warnings

4. **Query Guardrails** (`src/backend/query/guardrails.rs`)
   - Detects SELECT * without LIMIT
   - Checks for missing partition keys
   - Warns on ALLOW FILTERING
   - Enforces default LIMIT
   - Requires confirmation for destructive operations

5. **Security** (`src/backend/security/mod.rs`)
   - OS keyring integration (libsecret on Linux)
   - Secure credential storage
   - No plaintext credentials in logs

6. **IPC** (`src/backend/ipc.rs`)
   - Tauri command handlers
   - Connection management
   - Query execution
   - Metadata retrieval

### Frontend (React + TypeScript)

#### Components

1. **ConnectionManager** (`src/components/ConnectionManager.tsx`)
   - Add/edit/delete connections
   - Connect/disconnect to clusters
   - Credential management UI

2. **SchemaExplorer** (`src/components/SchemaExplorer.tsx`)
   - Tree view of keyspaces and tables
   - Expandable/collapsible nodes
   - Shows partition key indicators

3. **QueryEditor** (`src/components/QueryEditor.tsx`)
   - Monaco Editor with CQL syntax highlighting
   - Query execution controls
   - Warning/error display
   - Query history (future)

4. **ResultsViewer** (`src/components/ResultsViewer.tsx`)
   - Virtualized table view (react-window)
   - JSON view option
   - Pagination controls
   - Export functionality (CSV, JSON)

## Design Decisions

### Performance

1. **Virtualized Rendering**: Uses react-window to render only visible rows
2. **Streaming Queries**: Large result sets are streamed incrementally
3. **Metadata Caching**: Reduces system table queries
4. **Async Everything**: All I/O is non-blocking with tokio

### Safety

1. **Query Guardrails**: Prevents dangerous queries by default
2. **Explicit Confirmation**: Requires user confirmation for destructive operations
3. **Default LIMIT**: Automatically applies LIMIT 1000 if missing
4. **Partition Key Detection**: Warns on queries missing partition keys

### Security

1. **OS Keyring**: Credentials stored securely, never in plaintext
2. **No Credential Logging**: Credentials never appear in logs
3. **Isolated Storage**: Each connection's credentials are isolated

## Data Flow

### Query Execution Flow

1. User types query in QueryEditor
2. Query sent via Tauri IPC to backend
3. QueryExecutor analyzes query with guardrails
4. Warnings returned if detected
5. Query executed with Cassandra client
6. Results paginated and streamed back
7. Frontend renders results in virtualized table

### Connection Flow

1. User enters connection details
2. Credentials optionally saved to OS keyring
3. CassandraClient connects with connection pooling
4. Metadata cache refreshed automatically
5. Connection added to active connections map

## Future Enhancements

### Pro-Level Features (Hooks Designed)

1. **Cluster Monitoring**: Node status, token ranges
2. **Hot Partition Detection**: Identify hot partitions
3. **Data Import**: CSV import functionality
4. **Plugin Architecture**: Extensible plugin system

### Advanced Features (Optional)

1. **Visual Schema Viewer**: Graph view of table relationships
2. **Query Performance Timing**: Detailed execution metrics
3. **Saved Queries**: Save and organize frequently used queries
4. **Snippets**: CQL code snippets library

## Testing Strategy

### Unit Tests
- Query guardrails detection
- Metadata parsing
- Query execution logic

### Integration Tests
- Local Cassandra cluster
- Connection management
- Query execution end-to-end

### Fuzz Testing
- CQL parsing edge cases
- Malformed query handling

## Performance Targets

- **Startup Time**: < 500ms
- **Idle Memory**: < 100MB
- **Query Response**: < 100ms for cached metadata
- **Large Result Sets**: Stream without blocking UI

## Security Considerations

1. **Credential Storage**: Always use OS keyring
2. **Query Logging**: Never log credentials or sensitive data
3. **Input Validation**: Validate all user inputs
4. **Connection Isolation**: Each connection is isolated

