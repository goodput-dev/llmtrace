# Installation

This guide covers all installation methods for LLMTrace.

## System Requirements

### Collector (Server)

| Component | Minimum | Recommended |
|-----------|---------|-------------|
| CPU | 1 core | 2+ cores |
| RAM | 512 MB | 2+ GB |
| Disk | 1 GB | 10+ GB (for traces) |
| OS | Linux, macOS, Windows | Linux |

### Client SDKs

- **Python**: 3.8 or higher
- **Node.js**: 18 or higher
- **Rust**: 1.70 or higher

## Installing the Collector

### Pre-built Binaries

Download the latest release for your platform:

=== "Linux (x86_64)"

    ```bash
    curl -fsSL https://github.com/llmtrace/llmtrace/releases/latest/download/llmtrace-linux-amd64.tar.gz | tar xz
    sudo mv llmtrace /usr/local/bin/
    ```

=== "Linux (ARM64)"

    ```bash
    curl -fsSL https://github.com/llmtrace/llmtrace/releases/latest/download/llmtrace-linux-arm64.tar.gz | tar xz
    sudo mv llmtrace /usr/local/bin/
    ```

=== "macOS (Intel)"

    ```bash
    curl -fsSL https://github.com/llmtrace/llmtrace/releases/latest/download/llmtrace-darwin-amd64.tar.gz | tar xz
    sudo mv llmtrace /usr/local/bin/
    ```

=== "macOS (Apple Silicon)"

    ```bash
    curl -fsSL https://github.com/llmtrace/llmtrace/releases/latest/download/llmtrace-darwin-arm64.tar.gz | tar xz
    sudo mv llmtrace /usr/local/bin/
    ```

=== "Windows"

    ```powershell
    # Download from GitHub releases
    Invoke-WebRequest -Uri "https://github.com/llmtrace/llmtrace/releases/latest/download/llmtrace-windows-amd64.zip" -OutFile llmtrace.zip
    Expand-Archive llmtrace.zip -DestinationPath .
    # Add to PATH or move to a directory in PATH
    ```

### Using Cargo (Rust)

If you have Rust installed:

```bash
cargo install llmtrace
```

### From Source

```bash
# Clone the repository
git clone https://github.com/llmtrace/llmtrace.git
cd llmtrace

# Build release binary
cargo build --release

# Install (optional)
sudo cp target/release/llmtrace /usr/local/bin/
```

### Docker

```bash
# Pull the latest image
docker pull ghcr.io/llmtrace/llmtrace:latest

# Run in local mode
docker run -d \
  --name llmtrace \
  -p 8080:8080 \
  -p 9001:9001 \
  -v llmtrace-data:/data \
  ghcr.io/llmtrace/llmtrace:latest local

# Run in cloud mode with ClickHouse
docker run -d \
  --name llmtrace \
  -p 8080:8080 \
  -p 9001:9001 \
  -e LLMTRACE_STORAGE_TYPE=clickhouse \
  -e LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace \
  ghcr.io/llmtrace/llmtrace:latest cloud
```

## Installing Client SDKs

### Python SDK

```bash
# Using pip
pip install llmtrace

# Using poetry
poetry add llmtrace

# Using uv
uv add llmtrace
```

**Optional integrations:**

```bash
# OpenAI auto-instrumentation
pip install llmtrace[openai]

# Anthropic auto-instrumentation
pip install llmtrace[anthropic]

# LangChain integration
pip install llmtrace[langchain]

# All integrations
pip install llmtrace[all]
```

### TypeScript/Node.js SDK

```bash
# Using npm
npm install @llmtrace/client

# Using yarn
yarn add @llmtrace/client

# Using pnpm
pnpm add @llmtrace/client
```

### Rust SDK

Add to your `Cargo.toml`:

```toml
[dependencies]
llmtrace = "0.1"
```

## Verifying Installation

### Collector

```bash
# Check version
llmtrace --version

# Start in local mode and verify
llmtrace local --ui-port 8080

# In another terminal, check health
curl http://localhost:8080/health
# Expected: {"status":"ok","service":"llmtrace","version":"0.1.0"}
```

### Python SDK

```python
import llmtrace
print(llmtrace.__version__)

# Test connection
from llmtrace import configure
configure(host="localhost", port=8080)
```

### TypeScript SDK

```typescript
import { LLMTraceClient } from '@llmtrace/client';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080'
});

// Test connection
const health = await client.health();
console.log(health);
```

## Configuration

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `LLMTRACE_HOST` | Collector hostname | `localhost` |
| `LLMTRACE_PORT` | Collector port | `8080` |
| `LLMTRACE_API_KEY` | API key for authentication | (none) |
| `LLMTRACE_DEBUG` | Enable debug logging | `false` |

### Configuration File

Create `~/.llmtrace/config.toml`:

```toml
[collector]
host = "localhost"
port = 8080

[storage]
type = "duckdb"
path = "/var/lib/llmtrace/data.db"

[ui]
port = 8080
enabled = true

[plugins]
directory = "/etc/llmtrace/plugins"
```

## Upgrading

### Binary

```bash
# Download and replace
curl -fsSL https://get.llmtrace.io | sh
```

### Docker

```bash
docker pull ghcr.io/llmtrace/llmtrace:latest
docker stop llmtrace
docker rm llmtrace
# Re-run with your original docker run command
```

### Python SDK

```bash
pip install --upgrade llmtrace
```

### TypeScript SDK

```bash
npm update @llmtrace/client
```

## Uninstalling

### Binary

```bash
sudo rm /usr/local/bin/llmtrace
rm -rf ~/.llmtrace
```

### Docker

```bash
docker stop llmtrace
docker rm llmtrace
docker volume rm llmtrace-data
docker rmi ghcr.io/llmtrace/llmtrace:latest
```

### Python SDK

```bash
pip uninstall llmtrace
```

### TypeScript SDK

```bash
npm uninstall @llmtrace/client
```

## Next Steps

- [Quick Start](quickstart.md) - Get your first trace running
- [Your First Trace](first-trace.md) - Understand the trace structure
- [Local Development](../guides/local-development.md) - Development workflow tips
