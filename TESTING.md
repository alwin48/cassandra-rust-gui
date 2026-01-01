# Testing Guide

## Unit Tests

Run unit tests with:

```bash
cargo test
```

### Test Coverage

- **CQL Parser**: Tests for parsing various CQL statement types
- **Query Guardrails**: Tests for safety checks and warnings
- **Metadata Cache**: Tests for metadata loading and caching

## Integration Tests

Integration tests require a running Cassandra instance. They are marked with `#[ignore]` and can be run explicitly:

```bash
# Run all tests including integration tests
cargo test -- --ignored

# Run only integration tests
cargo test --test integration -- --ignored
```

### Setting Up Test Environment

1. **Local Cassandra**:
   ```bash
   # Using Docker
   docker run -d --name cassandra-test -p 9042:9042 cassandra:latest
   
   # Wait for Cassandra to be ready
   docker exec cassandra-test cqlsh -e "SELECT release_version FROM system.local"
   ```

2. **Test Configuration**:
   - Default: `127.0.0.1:9042`
   - Can be overridden with environment variables:
     - `CASSANDRA_HOST`: Contact point (default: 127.0.0.1)
     - `CASSANDRA_PORT`: Port (default: 9042)

### Running Integration Tests

```bash
# Set environment variables if needed
export CASSANDRA_HOST=127.0.0.1
export CASSANDRA_PORT=9042

# Run integration tests
cargo test --test integration -- --ignored
```

## Test Utilities

The `integration_test_utils` module provides helpers:

- `create_test_connection()`: Create a test Cassandra connection
- `setup_test_schema()`: Create test keyspace and tables
- `insert_test_data()`: Insert sample data for testing
- `cleanup_test_schema()`: Clean up test data
- `wait_for_cassandra()`: Wait for Cassandra to be ready

## Example Test

```rust
use crate::backend::tests::integration_test_utils::*;

#[tokio::test]
#[ignore]
async fn test_query_execution() {
    let config = TestConfig::default();
    let client = create_test_connection(config).await.unwrap();
    
    setup_test_schema(&client).await.unwrap();
    insert_test_data(&client, 10).await.unwrap();
    
    let result = client
        .execute_query(
            "SELECT * FROM test_keyspace.users LIMIT 10",
            Vec::new(),
            100,
            None,
            None,
        )
        .await
        .unwrap();

    assert!(!result.rows.is_empty());
    
    cleanup_test_schema(&client).await.unwrap();
}
```

## Continuous Integration

For CI/CD pipelines:

1. Start Cassandra container
2. Wait for readiness using `wait_for_cassandra()`
3. Run integration tests
4. Clean up

Example GitHub Actions:

```yaml
- name: Start Cassandra
  run: docker run -d -p 9042:9042 --name cassandra cassandra:latest

- name: Wait for Cassandra
  run: |
    timeout 60 bash -c 'until docker exec cassandra cqlsh -e "SELECT release_version FROM system.local"; do sleep 2; done'

- name: Run tests
  run: cargo test -- --ignored
```

## Fuzz Testing

Fuzz tests for CQL parsing can be added using `cargo-fuzz`:

```bash
cargo install cargo-fuzz
cargo fuzz init
cargo fuzz add cql_parser
```

## Performance Tests

Performance tests measure:
- Query execution time
- Metadata cache refresh time
- Connection establishment time
- Memory usage

Run with:

```bash
cargo test --release -- --nocapture performance
```

