# LLMTrace MCP Integration

LLMTrace provides a Model Context Protocol (MCP) server that enables AI assistants like Claude to directly query and analyze your traces.

## Architecture

The MCP server connects to a running LLMTrace server via HTTP API. It does **NOT** access the database directly.

```
Claude Code ──stdio──► MCP Server ──HTTP──► LLMTrace Server ──► Storage
                       (llmtrace mcp)      (llmtrace local)    (DuckDB/ClickHouse)
```

This design ensures:
- **Consistent API**: Same interface regardless of storage backend
- **Security**: Auth, rate limiting, and tenant isolation are enforced
- **Abstraction**: Works with DuckDB, ClickHouse, or any future backend

## What is MCP?

The [Model Context Protocol](https://modelcontextprotocol.io/) is an open standard that allows AI applications to securely connect to data sources. LLMTrace's MCP server gives Claude access to:

- **Tools**: Execute queries, retrieve traces, search for errors
- **Resources**: Database schema, query templates

## Quick Start

### 1. Start LLMTrace Server

First, start the LLMTrace server (the MCP server connects to this):

```bash
# Build LLMTrace
cargo build --release

# Start the server
./target/release/llmtrace local --storage ./traces.db --ui-port 8080
```

### 2. Configure Claude Code

Add LLMTrace MCP to your Claude Code configuration file:

**macOS**: `~/Library/Application Support/Claude/claude_desktop_config.json`
**Linux**: `~/.config/claude/claude_desktop_config.json`
**Windows**: `%APPDATA%\Claude\claude_desktop_config.json`

```json
{
  "mcpServers": {
    "llmtrace": {
      "command": "/path/to/llmtrace",
      "args": ["mcp", "--url", "http://localhost:8080"]
    }
  }
}
```

### 3. Restart Claude Code

After updating the configuration, restart Claude Code. You should see "llmtrace" in the available MCP servers.

## MCP Server Options

```bash
llmtrace mcp [OPTIONS]

Options:
  --url <URL>             LLMTrace server URL [default: http://localhost:8080]
  --query-timeout <SECS>  Query timeout in seconds [default: 30]
  --max-rows <NUM>        Maximum rows to return [default: 10000]
```

## Available Tools

### query_traces

Execute SQL queries against the LLMTrace database (via the server API).

```
Input:
  sql: string     - SQL query (SELECT only)
  limit: number   - Max rows to return (default: 100)

Example:
  "Find traces with cost > $0.10"
  → SELECT * FROM traces WHERE total_cost > 0.10 ORDER BY timestamp DESC
```

### get_trace

Get detailed information about a specific trace.

```
Input:
  trace_id: string              - The trace ID
  include_observations: boolean - Include all observations (default: true)

Example:
  "Show me trace abc123"
  → Returns trace with all observations, costs, and timing
```

### search_errors

Search for errors in recent traces.

```
Input:
  hours: number       - Hours to search back (default: 24, max: 168)
  limit: number       - Max errors to return (default: 20)
  search_text: string - Optional text to search for

Example:
  "Find rate limit errors in the last hour"
  → Searches for errors containing "rate limit"
```

## Available Resources

### llmtrace://schema/traces

Database schema documentation including all tables, columns, and indexes.

### llmtrace://templates/queries

Common SQL query templates for:
- Recent traces
- Error analysis
- Cost analysis
- Performance analysis
- Token usage
- User activity

## Example Conversations with Claude

Once configured, you can ask Claude questions like:

- "What errors happened in my LLM app in the last hour?"
- "Show me the most expensive traces from today"
- "Which model has the highest error rate?"
- "Find slow generations taking more than 5 seconds"
- "Analyze trace abc123 and tell me what went wrong"

## Production Setup

For production environments, point the MCP server to your cloud collector:

```json
{
  "mcpServers": {
    "llmtrace-prod": {
      "command": "/path/to/llmtrace",
      "args": ["mcp", "--url", "https://llmtrace.example.com:8080"]
    }
  }
}
```

## Security Considerations

- The MCP server only allows **SELECT** queries (no modifications)
- Queries are limited by timeout and row count
- All data access goes through the LLMTrace server's security layer
- Authentication and tenant isolation are enforced by the server
- The MCP server runs locally with your permissions

## Troubleshooting

### Server not appearing in Claude Code

1. Check the configuration file path is correct
2. Ensure the `llmtrace` binary path is absolute
3. Verify the LLMTrace server is running
4. Check Claude Code logs for errors

### Connection errors

1. Make sure the LLMTrace server is running:
   ```bash
   llmtrace local --ui-port 8080
   ```
2. Verify the URL is correct (default: http://localhost:8080)
3. Check if the server is accessible:
   ```bash
   curl http://localhost:8080/api/traces?limit=1
   ```

### Query errors

1. Ensure the database has data (run some traces first)
2. Check SQL syntax matches DuckDB/ClickHouse
3. Verify table/column names from the schema resource

## Development

To test the MCP server manually:

```bash
# Terminal 1: Start LLMTrace server
./target/release/llmtrace local --storage ./traces.db

# Terminal 2: Test MCP server
echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | ./target/release/llmtrace mcp --url http://localhost:8080
```

The server logs diagnostic messages to stderr, keeping stdout clean for JSON-RPC communication.
