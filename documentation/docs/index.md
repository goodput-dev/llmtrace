# LLMTrace Documentation

**Production-grade observability for LLM applications**

LLMTrace is a high-performance, open-source observability platform designed specifically for Large Language Model (LLM) applications. It provides comprehensive tracing, monitoring, and debugging capabilities with a focus on production workloads.

## Key Features

- **High Performance** - Built in Rust for minimal overhead (~1ms per trace)
- **Multi-Tenant** - Secure isolation for teams and projects
- **Flexible Storage** - DuckDB for local dev, ClickHouse/S3 for production
- **Real-Time** - Live tail and WebSocket streaming
- **Cost Tracking** - Automatic token and cost calculation
- **Langfuse Compatible** - Drop-in replacement with familiar data model

## Quick Start

Get started in under 5 minutes:

=== "Local Development"

    ```bash
    # Install LLMTrace
    cargo install llmtrace

    # Start local collector with UI
    llmtrace local --ui-port 8080
    ```

=== "Docker"

    ```bash
    docker run -p 8080:8080 -p 9001:9001 \
      ghcr.io/llmtrace/llmtrace:latest local
    ```

Then instrument your application:

=== "Python"

    ```python
    from llmtrace import trace, generation

    @trace(name="my-agent")
    def run_agent(prompt: str):
        @generation(model="gpt-4")
        def call_llm(input: str):
            return openai.chat.completions.create(
                model="gpt-4",
                messages=[{"role": "user", "content": input}]
            )
        return call_llm(prompt)
    ```

=== "TypeScript"

    ```typescript
    import { LLMTraceClient } from '@llmtrace/client';

    const client = new LLMTraceClient({
      baseUrl: 'http://localhost:8080'
    });

    // Auto-instrumented OpenAI calls
    const result = await openai.chat.completions.create({
      model: 'gpt-4',
      messages: [{ role: 'user', content: 'Hello!' }]
    });
    ```

Open [http://localhost:8080](http://localhost:8080) to see your traces.

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        Your Application                         │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │ Python SDK  │  │   TS SDK    │  │   Auto-Instrumentation  │  │
│  └──────┬──────┘  └──────┬──────┘  └────────────┬────────────┘  │
└─────────┼────────────────┼──────────────────────┼───────────────┘
          │                │                      │
          └────────────────┼──────────────────────┘
                           │ IPC / TCP
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                      LLMTrace Collector                         │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │   Plugins   │  │   Storage   │  │      REST/WS API        │  │
│  │   (Rhai)    │  │   Engine    │  │                         │  │
│  └─────────────┘  └──────┬──────┘  └─────────────────────────┘  │
└──────────────────────────┼──────────────────────────────────────┘
                           │
          ┌────────────────┼────────────────┐
          ▼                ▼                ▼
     ┌─────────┐     ┌──────────┐     ┌─────────┐
     │ DuckDB  │     │ClickHouse│     │S3+Parquet│
     │ (local) │     │ (cloud)  │     │ (durable)│
     └─────────┘     └──────────┘     └─────────┘
```

## Deployment Modes

| Mode | Use Case | Storage | Features |
|------|----------|---------|----------|
| **Local** | Development | DuckDB | Single-process, debug UI, hot reload |
| **Agent** | Production Apps | Buffer → Cloud | Sidecar proxy, compression, retry |
| **Cloud** | Multi-Tenant | ClickHouse/S3 | Auth, quotas, rate limiting |

## Next Steps

- [Quick Start Guide](getting-started/quickstart.md) - Get up and running in 5 minutes
- [Concepts](concepts/overview.md) - Understand traces, observations, and projects
- [Python SDK](sdk/python.md) - Instrument your Python applications
- [Self-Hosted Deployment](deployment/self-hosted.md) - Run LLMTrace in production

## Community

- [GitHub Discussions](https://github.com/llmtrace/llmtrace/discussions) - Ask questions and share ideas
- [Discord](https://discord.gg/llmtrace) - Chat with the community
- [GitHub Issues](https://github.com/llmtrace/llmtrace/issues) - Report bugs and request features
