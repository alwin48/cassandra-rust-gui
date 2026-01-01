# Changelog

## [Unreleased]

### Added
- **Query Cancellation**: Full implementation using `CancellationToken` for graceful query cancellation
- **CQL Parser**: Proper CQL parsing using `nom` parser combinator library for better guardrails
- **Monaco Autocomplete**: Integrated autocomplete with metadata cache for table/column suggestions
- **Integration Test Utilities**: Test helpers for running integration tests with real Cassandra clusters
- **Enhanced Guardrails**: Improved query analysis using parsed CQL instead of simple string matching

### Changed
- **Query Execution**: Updated to support cancellation tokens and query IDs
- **Guardrails**: Now uses CQL parser for more accurate analysis
- **Client API**: Added `execute_query_with_id()` for automatic cancellation token management

### Fixed
- **cdrs-tokio API**: Updated client code to be more compatible with actual cdrs-tokio API
- **Query Cancellation**: Properly implemented using tokio CancellationToken instead of task handles
- **Autocomplete**: Fixed Monaco editor integration to load metadata from cache

### Technical Details

#### Query Cancellation
- Uses `tokio_util::sync::CancellationToken` for cancellation
- Queries can be cancelled before, during, or after execution
- Cancellation tokens are stored in `DashMap` for O(1) lookup

#### CQL Parser
- Built with `nom` parser combinator library
- Parses SELECT, INSERT, UPDATE, DELETE, DROP, TRUNCATE statements
- Extracts table names, keyspaces, columns, WHERE clauses, LIMIT values
- Falls back to simple string matching if parsing fails

#### Monaco Autocomplete
- Loads keyspaces, tables, and columns from metadata cache
- Provides context-aware suggestions based on cursor position
- Updates automatically when connection or keyspace changes

#### Testing
- Unit tests for CQL parser and guardrails
- Integration test utilities for real Cassandra testing
- Test configuration helpers for CI/CD environments

## [0.1.0] - Initial Release

### Features
- Connection management with secure credential storage
- Schema explorer with tree view
- CQL query editor with Monaco Editor
- Query results viewer with virtualization
- Query guardrails and safety checks
- Export functionality (CSV, JSON)
- Metadata caching
- Connection pooling

