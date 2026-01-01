# Development Guide

## Getting Started

### Prerequisites

1. **Rust**: Install from https://rustup.rs/
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. **Node.js**: Version 18 or higher
   ```bash
   # Using nvm (recommended)
   nvm install 18
   nvm use 18
   ```

3. **System Dependencies** (Linux):
   ```bash
   # Ubuntu/Debian
   sudo apt-get update
   sudo apt-get install libwebkit2gtk-4.0-dev \
     build-essential \
     curl \
     wget \
     libssl-dev \
     libgtk-3-dev \
     libayatana-appindicator3-dev \
     librsvg2-dev

   # For libsecret (credential storage)
   sudo apt-get install libsecret-1-dev
   ```

4. **Tauri CLI**:
   ```bash
   npm install -g @tauri-apps/cli
   ```

### Initial Setup

```bash
# Clone the repository
cd cassandra-rust-gui

# Install frontend dependencies
npm install

# Build Rust dependencies (first build may take a while)
cd src-tauri
cargo build
cd ..
```

## Development Workflow

### Running in Development Mode

```bash
npm run tauri dev
```

This will:
- Start the Vite dev server on port 1420
- Build the Rust backend
- Launch the Tauri application window
- Enable hot-reload for frontend changes

### Building for Production

```bash
# Development build
npm run tauri build

# Production build (AppImage for Linux)
npm run tauri build -- --target x86_64-unknown-linux-gnu
```

The output will be in `src-tauri/target/release/` or `src-tauri/target/x86_64-unknown-linux-gnu/release/`

## Project Structure

```
cassandra-rust-gui/
├── src/
│   ├── backend/           # Rust backend code
│   │   ├── cassandra/     # Cassandra client implementation
│   │   ├── query/         # Query execution and guardrails
│   │   ├── security/      # OS keyring integration
│   │   └── ipc.rs         # Tauri IPC handlers
│   ├── components/        # React components
│   ├── main.tsx           # React entry point
│   └── App.tsx            # Main application component
├── src-tauri/             # Tauri configuration (auto-generated)
├── Cargo.toml             # Rust dependencies
├── package.json           # Node dependencies
└── tauri.conf.json        # Tauri configuration
```

## Code Organization

### Backend (Rust)

- **Modular Design**: Each module has a clear responsibility
- **Async/Await**: All I/O operations use tokio async runtime
- **Error Handling**: Uses `anyhow` for error propagation
- **Logging**: Uses `tracing` for structured logging

### Frontend (React/TypeScript)

- **Component-Based**: Each UI feature is a separate component
- **Type Safety**: Full TypeScript coverage
- **Virtualization**: Uses react-window for performance
- **State Management**: React hooks for local state

## Testing

### Running Tests

```bash
# Rust tests
cargo test

# Frontend tests (when added)
npm test
```

### Test Coverage

- Unit tests for query guardrails
- Integration tests with local Cassandra
- Fuzz tests for CQL parsing

## Debugging

### Rust Backend

```bash
# Run with logging
RUST_LOG=debug npm run tauri dev

# Run Rust tests with output
cargo test -- --nocapture
```

### Frontend

- Use React DevTools browser extension
- Check browser console for errors
- Use Tauri DevTools (built-in)

## Common Issues

### cdrs-tokio API Changes

The `cdrs-tokio` crate API may differ from what's implemented. Check the actual API documentation and adjust:

```bash
cargo doc --open --package cdrs-tokio
```

### Missing System Libraries

If you get linker errors, ensure all system dependencies are installed (see Prerequisites).

### Credential Store Issues

If credential storage fails:
- Ensure `libsecret-1-dev` is installed
- Check that a keyring service is running (usually automatic on Linux)

## Performance Optimization

### Backend

1. **Connection Pooling**: Already implemented per cluster
2. **Metadata Caching**: Reduces system table queries
3. **Streaming**: Large queries stream results incrementally

### Frontend

1. **Virtualization**: Only renders visible rows
2. **Memoization**: Use React.memo for expensive components
3. **Code Splitting**: Lazy load components when possible

## Contributing

### Code Style

- **Rust**: Follow `rustfmt` defaults
- **TypeScript**: Follow ESLint/Prettier defaults
- **Commits**: Use conventional commit messages

### Pull Request Process

1. Create a feature branch
2. Make changes with tests
3. Ensure all tests pass
4. Update documentation if needed
5. Submit PR with clear description

## Known Limitations

1. **CQL Parser**: Currently uses simple string matching. A proper CQL parser would improve guardrails.
2. **Query Cancellation**: Partially implemented, needs completion
3. **Pagination UI**: Next page button needs backend integration
4. **Monaco CQL**: Basic syntax highlighting, autocomplete needs metadata integration

## Next Steps

1. Fix cdrs-tokio API compatibility issues
2. Complete query cancellation implementation
3. Add proper CQL parser for better guardrails
4. Integrate Monaco autocomplete with metadata cache
5. Add comprehensive test suite
6. Implement remaining advanced features

