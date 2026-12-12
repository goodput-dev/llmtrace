<div align="center">

# llmtrace

**See every step your LLM app took, locally, with a trace viewer, SQL over your traces and scriptable evals.**

[![CI](https://github.com/goodput-dev/llmtrace/actions/workflows/ci.yml/badge.svg)](https://github.com/goodput-dev/llmtrace/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue.svg)](LICENSE)

[Website](https://goodput.dev) · [Docs](docs/QUICK_START.md) · [Quickstart](#quickstart-in-60-seconds) · [Part of Goodput OSS](https://github.com/goodput-dev)

</div>

> **llmtrace is an earlier Goodput project.** Its Langfuse-shaped data model, ClickHouse backend,
> trace UI and Rhai eval plugins are being carried into [LMStore](https://github.com/goodput-dev/lmstore);
> this repository is kept as an archive and is no longer developed.

llmtrace is a single Rust binary that collects traces and observations (spans, generations, events)
from LLM applications, stores them in DuckDB locally or ClickHouse in production, and serves a
web debugger, a terminal UI and an MCP server on top. Its trace, observation and score model follows
Langfuse's, so Langfuse-style instrumentation maps onto it directly.

## Why llmtrace

- **Debug a run while it happens.** Traces arrive over a local IPC socket and show up in the web
  debugger, the live tail view and the TUI as nested observation trees with latency, tokens and cost.
- **Ask your traces questions in SQL.** The debugger has a SQL editor over DuckDB, and the MCP server
  lets an assistant query the same data.
- **Score outputs without redeploying.** Evaluators and transforms are Rhai scripts in `plugins/`,
  loaded from a manifest and hot-reloaded.
- **Use the same model from laptop to cluster.** `local` mode embeds DuckDB; `agent` and `cloud`
  modes buffer at the edge and store centrally in ClickHouse, with tenants and API keys in Postgres.

## Quickstart in 60 seconds

Requires Rust (stable) and CMake (for the bundled nng). Start a local collector with an embedded
DuckDB file and the web UI on port 8080:

```bash
cargo build --release
./target/release/llmtrace local \
  --listen ipc:///tmp/llmtrace-nested-test.ipc \
  --storage /tmp/llmtrace-nested-test.db \
  --ui-port 8080
```

In a second terminal, send a trace with nested observations from the Rust client example, then
read it back over HTTP:

```bash
cargo run --release --example test_nested_observations
curl -s localhost:8080/api/health
curl -s 'localhost:8080/api/traces?limit=1'
```

Output (trimmed; IDs and timestamps vary):

```text
✓ Trace created with ID: b9a87d3e-2a68-49e4-9536-e23c5424aaf8
...
      │  ├─ Vector DB Search (RETRIEVER)
      │  └─ GPT-4 Response Generation (GENERATION)
      ├─ Database Query Tool (TOOL)
      └─ Content Safety Check (GUARDRAIL)
✨ Test completed!

{"status":"ok","version":"0.1.0"}
[{"id":"b9a87d3e-2a68-49e4-9536-e23c5424aaf8","tenant_id":"00000000-0000-0000-0000-000000000001","name":"LLM Agent Workflow","environment":"development","tags":["agent","test"],"project_id":"test-project",...}]
```

Open <http://localhost:8080> to browse the trace in the debugger. If port 8080 is taken, pass another
`--ui-port` and use it in the `curl` commands; the collector exits if it cannot bind the UI port.

## Features

| Area | What exists |
|---|---|
| Ingest | Rust client (`LLMTraceClient`) sending fire-and-forget messages over nng (IPC locally, TCP/TLS between agent and cloud) |
| Data model | Traces, observations (span, generation, event, tool, agent and more), scores and sessions, modelled on Langfuse's schema; W3C `traceparent` parsing |
| Storage | DuckDB (embedded), ClickHouse (production), Parquet export to S3/GCS/Azure via `object_store`; soft delete and retention policies |
| Multi-tenancy | Postgres-backed tenants, API keys (bcrypt), scopes, quotas and rate limits (`cloud` mode) |
| UIs | Web debugger (Vue 3 + Vite, `ui/debugger`), production dashboard (Nuxt 3, `ui/production`), terminal UI (`llmtrace tui`), VS Code extension (`extensions/vscode`) |
| Evals and plugins | Rhai plugins with hooks on trace/observation receipt and storage; bundled evaluators for length, relevance, coherence and toxicity, plus PII redaction and cost/latency analysis |
| Tooling | MCP server (`llmtrace mcp`), Prometheus metrics at `/metrics`, shareable public trace links |

Run `./target/release/llmtrace --help` for every mode and flag.

### Known gaps

- The Python shim in `shims/python` posts to `/api/observations`, which the server does not expose;
  the Rust client over nng is the working ingest path.
- There is no Langfuse HTTP ingestion endpoint (`/api/public/ingestion`); compatibility is at the
  data-model level.

## How it fits

| tool | what it does |
|---|---|
| **[ultrallm](https://github.com/goodput-dev/ultrallm)** | OpenAI-compatible gateway for every LLM provider, in a single Rust binary |
| **[LMStore](https://github.com/goodput-dev/lmstore)** | Trace store and query engine, queried with LMQL |
| **[simllm](https://github.com/goodput-dev/simllm)** | Synthetic LLM provider for offline, deterministic tests |
| **[lmdistill](https://github.com/goodput-dev/lmdistill)** | Automated distillation from traces to a smaller student model |
| **[route-switch](https://github.com/goodput-dev/route-switch)** | OpenAI-compatible router with prompt optimisation |
| **[goodput](https://github.com/goodput-dev/goodput)** | The `goodput` CLI |

llmtrace predates LMStore. LMStore keeps its own OTLP ingest and storage engine and takes over
llmtrace's Langfuse-compatible ingest shape, ClickHouse backend option, trace UI and eval plugins.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
(cd ui/debugger && npm ci && npm run build)
(cd ui/production && npm ci && npm run build)
```

Benchmarks in `tests/performance_test.rs` are ignored by default; run them with
`cargo test --test performance_test -- --ignored`. The ClickHouse integration tests skip themselves
when no ClickHouse server is reachable.

## Docs and configuration

- [Quick start](docs/QUICK_START.md) and [modes](docs/MODES.md) (`local`, `agent`, `cloud`)
- [Storage](docs/STORAGE.md), [retention](docs/RETENTION.md) and [soft delete](docs/SOFT_DELETE.md)
- [Multi-tenancy](docs/MULTI_TENANCY.md) and the [setup guide](docs/MULTI_TENANCY_GUIDE.md)
- [Plugin system](docs/PLUGIN_SYSTEM.md) and [bundled evaluators](plugins/EVALUATORS_README.md)
- [Langfuse data model](docs/LANGFUSE_INTEGRATION.md), [MCP](docs/MCP_INTEGRATION.md),
  [UI](docs/UI.md) and [VS Code extension](docs/VSCODE_EXTENSION.md)
- A longer MkDocs site lives in `documentation/`.

## Contributing, security, licence

This repository is archived; new work happens in [LMStore](https://github.com/goodput-dev/lmstore).
Report security issues privately to the Goodput team through GitHub security advisories.

Licensed under [Apache-2.0](LICENSE). © Goodput.
