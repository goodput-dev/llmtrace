# Local Development

This guide covers best practices for using LLMTrace in your local development workflow.

## Quick Setup

```bash
# Start local collector
llmtrace local --ui-port 8080

# Open UI
open http://localhost:8080
```

## Development Configuration

### Python

```python
from llmtrace import configure

configure(
    host="localhost",
    port=8080,
    environment="development",
    debug=True  # Enable verbose logging
)
```

### TypeScript

```typescript
const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080',
  environment: 'development',
  debug: true
});
```

### Environment File

Create `.env.local`:

```bash
LLMTRACE_HOST=localhost
LLMTRACE_PORT=8080
LLMTRACE_ENVIRONMENT=development
LLMTRACE_DEBUG=true
```

## Local Mode Features

### In-Memory Storage

Local mode uses DuckDB for fast, in-memory storage:

```bash
# Default: in-memory database
llmtrace local

# Persist to file (survives restarts)
llmtrace local --db-path ./traces.db

# Specify data directory
llmtrace local --data-dir ./llmtrace-data
```

### IPC Transport

Local mode uses Unix sockets for minimal latency:

```
Your App ──► /tmp/llmtrace.ipc ──► Collector
```

Override if needed:

```bash
# Custom IPC path
llmtrace local --ipc-path /var/run/llmtrace.ipc

# Use TCP instead
llmtrace local --transport tcp --port 9001
```

### Hot Reload

The UI automatically refreshes when new traces arrive:

```
┌─────────────────────────────────────────┐
│              LLMTrace UI                 │
├─────────────────────────────────────────┤
│  ● LIVE                 Traces: 142     │
│                                         │
│  customer-support         2s ago  ✓     │
│  data-analysis           10s ago  ✓     │
│  code-review             15s ago  ✗     │
└─────────────────────────────────────────┘
```

## Development Workflow

### 1. Start Collector

```bash
# Terminal 1: Start collector
llmtrace local --ui-port 8080
```

### 2. Run Your Application

```bash
# Terminal 2: Run your app
python app.py
```

### 3. View Traces

Open http://localhost:8080 to see traces in real-time.

## Debugging Tips

### Enable Debug Logging

```python
from llmtrace import configure

configure(debug=True)

# Now you'll see:
# [LLMTrace] Trace started: customer-support (abc123)
# [LLMTrace] Generation: gpt-4 (25 tokens in, 100 out)
# [LLMTrace] Trace completed: 1.2s, $0.004
```

### Inspect Trace Details

Click on a trace in the UI to see:

- Full observation tree
- Input/output for each step
- Timing breakdown
- Token counts and costs

### Filter by Status

```python
# Only show errors
traces = client.search_traces(has_error=True)

# Show recent failures
traces = client.search_traces(
    has_error=True,
    start_time=datetime.now() - timedelta(minutes=30)
)
```

## Testing with LLMTrace

### Unit Tests

Disable network calls in tests:

```python
import pytest
from llmtrace import configure

@pytest.fixture(autouse=True)
def mock_llmtrace():
    configure(enabled=False)  # Disable for tests
    yield
```

### Integration Tests

Use a test collector:

```python
import pytest
from llmtrace import configure
from llmtrace.testing import MockCollector

@pytest.fixture
def collector():
    with MockCollector() as c:
        configure(host="localhost", port=c.port)
        yield c

def test_my_agent(collector):
    result = run_agent("test prompt")

    # Assert on captured traces
    assert len(collector.traces) == 1
    assert collector.traces[0].name == "my-agent"
    assert not collector.traces[0].has_error
```

### Snapshot Testing

```python
def test_trace_structure(collector):
    run_agent("test")

    trace = collector.traces[0]
    assert trace.observations_match_snapshot()
```

## Performance Profiling

### Identify Slow Operations

```python
from llmtrace import trace

@trace(name="slow-check")
def investigate_latency():
    # The trace will show timing for each observation
    step1()  # How long?
    step2()  # How long?
    step3()  # How long?
```

View the waterfall timeline in the UI to see:

```
step1 ████████░░░░░░░░░░░░  400ms
step2 ░░░░░░░░████░░░░░░░░  200ms
step3 ░░░░░░░░░░░░████████  400ms
Total: 1000ms
```

### Token Usage

Track token usage during development:

```python
from llmtrace import get_metrics

# After running your app
metrics = get_metrics(
    start_time=datetime.now() - timedelta(hours=1)
)

print(f"Total tokens: {metrics.total_tokens}")
print(f"Estimated cost: ${metrics.total_cost:.4f}")
```

## Common Issues

### Connection Refused

```
Error: Connection refused to localhost:8080
```

**Fix**: Ensure collector is running:

```bash
llmtrace local --ui-port 8080
```

### Traces Not Appearing

1. Check SDK configuration:

```python
from llmtrace import configure, flush

configure(debug=True)  # See what's happening

# After your code
flush()  # Force send traces
```

2. Check collector logs:

```bash
llmtrace local --log-level debug
```

### High Memory Usage

Local mode keeps traces in memory. For long sessions:

```bash
# Limit retained traces
llmtrace local --max-traces 1000

# Or persist to disk
llmtrace local --db-path ./traces.db
```

### Port Conflicts

```bash
# Use different port
llmtrace local --ui-port 8081

# Or find what's using the port
lsof -i :8080
```

## IDE Integration

### VS Code

Add to `.vscode/settings.json`:

```json
{
  "terminal.integrated.env.linux": {
    "LLMTRACE_HOST": "localhost",
    "LLMTRACE_PORT": "8080"
  }
}
```

### PyCharm

Add environment variables in Run Configuration:

```
LLMTRACE_HOST=localhost
LLMTRACE_PORT=8080
```

## Docker Development

### Docker Compose

```yaml
version: '3'
services:
  llmtrace:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: local
    ports:
      - "8080:8080"
      - "9001:9001"
    volumes:
      - llmtrace-data:/data

  app:
    build: .
    environment:
      - LLMTRACE_HOST=llmtrace
      - LLMTRACE_PORT=9001
    depends_on:
      - llmtrace

volumes:
  llmtrace-data:
```

### Development Container

```dockerfile
# .devcontainer/Dockerfile
FROM python:3.11

# Install LLMTrace collector
RUN curl -fsSL https://get.llmtrace.io | sh

# Your app setup
COPY requirements.txt .
RUN pip install -r requirements.txt
```

## Next Steps

- [Cost Tracking](cost-tracking.md) - Monitor development costs
- [Live Debugging](live-debugging.md) - Debug with breakpoints
- [Evaluations](evaluations.md) - Test your prompts
