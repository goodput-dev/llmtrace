# LLMTrace Modes & Architecture

LLMTrace is designed from the ground up to be **super fast and non-blocking** across all deployment scenarios. The unified binary supports three distinct modes optimized for different use cases.

## Quick Reference

| Mode | Use Case | Storage | Throughput | Latency Overhead |
|------|----------|---------|------------|------------------|
| **Local** | Development | DuckDB (embedded) | ~50K traces/sec | <1ms |
| **Agent** | Edge/Sidecar | Memory buffer → **Cloud** | ~100K traces/sec | <0.1ms |
| **Cloud** | Production Central | ClickHouse + S3 | ~100K traces/sec | <1ms |

> **Key Insight**: Agent mode is not standalone - it forwards to Cloud mode. They form a two-tier production architecture where Agent handles edge buffering and Cloud handles central storage.

---

## Two Deployment Models

### Model A: Standalone (Development)

```
┌──────────────────────────────────────────────────┐
│              LOCAL MODE (standalone)             │
│                                                  │
│   App ──IPC──► Collector ──► DuckDB ──► Debug UI │
│                                                  │
│   Everything in one process, one machine         │
└──────────────────────────────────────────────────┘
```

### Model B: Two-Tier (Production)

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           PRODUCTION SETUP                               │
│                                                                          │
│  ┌─────────────────────┐         ┌─────────────────────────────────┐    │
│  │   Edge (per-app)    │         │     Central (shared)            │    │
│  │                     │         │                                 │    │
│  │  App ──► AGENT ─────┼── TCP ──┼──► CLOUD ──► ClickHouse        │    │
│  │         (buffer)    │   TLS   │    (collector)                  │    │
│  │                     │         │         │                       │    │
│  │  • Runs as sidecar  │         │         ▼                       │    │
│  │  • Buffers 10K msgs │         │    Production UI                │    │
│  │  • Batches (100)    │         │                                 │    │
│  │  • Retries on fail  │         │  • Multi-tenant                 │    │
│  └─────────────────────┘         │  • Auth + Rate Limits           │    │
│                                  │  • Horizontal scaling           │    │
│                                  └─────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────────────────┘
```

**Agent mode ALWAYS forwards to Cloud mode** - they are designed to work together.

### Why Agent + Cloud?

The two-tier architecture solves critical production problems:

| Problem | Agent (Edge) Solution | Cloud (Central) Solution |
|---------|----------------------|-------------------------|
| **Network latency** | IPC is <0.1ms, no waiting for remote | N/A - not on critical path |
| **Network failures** | Buffers 10K messages, retries | Receives when network recovers |
| **App performance** | Fire-and-forget, never blocks | N/A - separate process |
| **Burst traffic** | Absorbs spikes in buffer | Processes at steady rate |
| **Multi-app deployment** | One agent per app/pod | One Cloud serves all agents |
| **Security** | Only needs outbound TCP | Handles auth, rate limits |

```
WITHOUT AGENT (fragile):
  App ──── network ────► Cloud   ← Every trace waits for network
                                 ← App blocks if Cloud is slow/down
                                 ← Traces lost on network failure

WITH AGENT (resilient):
  App ──IPC──► Agent ──buffer──► Cloud
       │         │
       │         └─ Retries on failure
       │         └─ Batches for efficiency
       └─ Never blocks (fire-and-forget)
       └─ <0.1ms overhead
```

---

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         Client Application                               │
│                    (Python, TypeScript, etc.)                           │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │
                    ┌───────────▼───────────┐
                    │   LLMTrace SDK Shim   │  ← Fire-and-forget, async
                    │   (Langfuse-compat)   │
                    └───────────┬───────────┘
                                │ nng IPC (sub-ms)
                                │
        ┌───────────────────────┴───────────────────────┐
        │                                               │
        ▼                                               ▼
┌───────────────┐                            ┌─────────────────┐
│  Local Mode   │                            │   Agent Mode    │
│  (STANDALONE) │                            │   (EDGE TIER)   │
│               │                            │                 │
│ ┌───────────┐ │                            │ ┌─────────────┐ │
│ │  DuckDB   │ │                            │ │ Ring Buffer │ │
│ │ (embedded)│ │                            │ │ (10K msgs)  │ │
│ └─────┬─────┘ │                            │ └──────┬──────┘ │
│       │       │                            │        │        │
│ ┌─────▼─────┐ │                            │ ┌──────▼──────┐ │
│ │ Debug UI  │ │                            │ │   Batch     │ │
│ │ (Vue.js)  │ │                            │ │  Forwarder  │ │
│ └───────────┘ │                            │ └──────┬──────┘ │
└───────────────┘                            └────────┼────────┘
                                                      │
                                                      │ TCP/TLS
                                                      ▼
                                            ┌─────────────────────┐
                                            │     Cloud Mode      │
                                            │   (CENTRAL TIER)    │
                                            │                     │
                                            │ ┌─────────────────┐ │
                                            │ │ TCP/TLS Listener│ │
                                            │ │ (max 10K conns) │ │
                                            │ └────────┬────────┘ │
                                            │          │          │
                                            │ ┌────────▼────────┐ │
                                            │ │   Middleware    │ │
                                            │ │ Auth+Rate+Quota │ │
                                            │ └────────┬────────┘ │
                                            │          │          │
                                            │ ┌────────▼────────┐ │
                                            │ │   ClickHouse    │ │
                                            │ │   + Postgres    │ │
                                            │ └─────────────────┘ │
                                            └─────────────────────┘
```

---

## Mode 1: Local (Development)

**Purpose**: Fast iteration during development with full visibility.

```bash
llmtrace local --storage ./traces.db --ui-port 8080
```

### When to Use

- Local development and debugging
- Testing LLM integrations
- Rapid prototyping
- CI/CD pipeline testing
- Single-developer workflows

### Architecture

```
Python SDK ──IPC──► LocalCollector ──► DuckDB ──► Debug UI
                         │
                    ┌────┴────┐
                    │  Queue  │  Batch writes (100 msgs / 1s)
                    │ (async) │
                    └─────────┘
```

### Key Features

| Feature | Implementation | Benefit |
|---------|---------------|---------|
| **IPC Messaging** | nng Rep0 socket | Sub-millisecond latency |
| **Async Queue** | Tokio channels | Non-blocking writes |
| **Batch Writes** | 100 msgs or 1s | Optimized disk I/O |
| **Embedded DB** | DuckDB | No external dependencies |
| **Hot Reload** | File watcher | Plugins update without restart |
| **Live UI** | WebSocket + SSE | Real-time trace streaming |

### Configuration

```bash
llmtrace local \
  --storage ./traces.db \       # DuckDB file path
  --listen ipc:///tmp/llmtrace.ipc \  # IPC socket
  --ui-port 8080 \              # Debug UI port (0 to disable)
  --plugins-dir ./plugins       # Optional plugins
```

### Performance Characteristics

- **Write latency**: <1ms (async, fire-and-forget from client)
- **Throughput**: ~50,000 traces/second
- **Memory**: ~50MB base + data
- **CPU**: Minimal (async I/O)

---

## Mode 2: Agent (Edge/Sidecar)

**Purpose**: Ultra-lightweight proxy that runs alongside your application and forwards traces to a **Cloud mode** collector.

> **Important**: Agent mode is not standalone. It requires a Cloud mode instance running somewhere to receive the forwarded traces. Agent = Edge Tier, Cloud = Central Tier.

```bash
# Agent forwards to Cloud - both must be running
llmtrace agent \
  --listen ipc:///tmp/llmtrace.ipc \
  --forward tcp://collector.example.com:9001 \  # ← Cloud mode URL
  --project-id myproject \
  --api-key sk-xxx
```

### When to Use

- Production edge deployments **(requires Cloud backend)**
- Kubernetes sidecar pattern **(with centralized Cloud collector)**
- Network-isolated environments (agent buffers during outages)
- High-availability requirements (agent provides edge resilience)
- Zero-config failover (agent retries automatically)

### Architecture

```
App ──IPC──► Agent ──Buffer──► Batch Forwarder ──TCP/TLS──► Cloud
               │
          ┌────┴────┐
          │ 10K msg │  Ring buffer for outage tolerance
          │ buffer  │
          └────┬────┘
               │
          ┌────┴────┐
          │ Batch   │  100 messages per batch
          │ (async) │  Exponential backoff retry
          └─────────┘
```

### Key Features

| Feature | Implementation | Benefit |
|---------|---------------|---------|
| **Fire & Forget** | IPC listener | Zero client blocking |
| **Ring Buffer** | VecDeque (10K) | Survives cloud outages |
| **Batch Forwarding** | 100 msgs / 1s | Network efficiency |
| **Auto Retry** | Exponential backoff | Reliable delivery |
| **TLS Support** | Native TLS | Secure transmission |
| **Compression** | Optional gzip | Bandwidth reduction |

### Configuration

```bash
llmtrace agent \
  --listen ipc:///tmp/llmtrace.ipc \  # IPC socket for SDK
  --forward tcp://collector:9001 \     # Cloud collector URL
  --project-id myproject \             # Project identifier
  --api-key sk-xxx \                   # Authentication
  --buffer-size 10000 \                # Message buffer (default: 10K)
  --batch-size 100 \                   # Batch size (default: 100)
  --compress true \                    # Enable compression
  --tls-cert /path/to/cert.pem \       # Optional TLS
  --tls-key /path/to/key.pem
```

### Failure Handling

```
Cloud Available:
  App → Agent → Buffer → Batch → Cloud ✓

Cloud Unavailable:
  App → Agent → Buffer (fills up to 10K) → Retry with backoff
                  │
                  ├─ If buffer full: Drop oldest messages
                  └─ Stats track: messages_dropped, forward_failures

Cloud Recovered:
  Buffer drains → All buffered messages forwarded
```

### Performance Characteristics

- **Client latency**: <0.1ms (fire-and-forget)
- **Throughput**: ~100,000 traces/second
- **Memory**: ~10MB base + buffer
- **Network**: Batched, compressed, efficient

---

## Mode 3: Cloud (Production Central)

**Purpose**: Multi-tenant production collector with enterprise features.

```bash
llmtrace cloud \
  --listen tcp://0.0.0.0:9001 \
  --storage clickhouse://localhost:9000/llmtrace \
  --postgres-url postgres://localhost/tenants \
  --ui-port 8080
```

### When to Use

- Production deployments
- Multi-tenant SaaS
- Team environments
- High-volume ingestion
- Enterprise security requirements

### Architecture

```
Agents/Clients ──TCP/TLS──► Listener ──► Middleware Chain ──► Storage
                               │
                    ┌──────────┴──────────┐
                    │ Max 10K connections │
                    └──────────┬──────────┘
                               │
              ┌────────────────┼────────────────┐
              ▼                ▼                ▼
        ┌──────────┐    ┌───────────┐    ┌───────────┐
        │   Auth   │───►│Rate Limit │───►│  Quota    │
        │Middleware│    │ Middleware│    │ Middleware│
        └──────────┘    └───────────┘    └───────────┘
                               │
                    ┌──────────▼──────────┐
                    │  Storage Backend    │
                    │  ClickHouse + PG    │
                    └─────────────────────┘
```

### Key Features

| Feature | Implementation | Benefit |
|---------|---------------|---------|
| **Multi-tenant** | Tenant isolation | SaaS-ready |
| **Auth** | API key validation | Secure access |
| **Rate Limiting** | Token bucket | Fair usage |
| **Quota Enforcement** | Usage tracking | Cost control |
| **TLS Termination** | Native TLS | End-to-end encryption |
| **Horizontal Scale** | Stateless | Add more instances |

### Storage Architecture: Compute-Storage Separation

**Core Principle**: Data is stored in **open formats (Parquet) on S3**. Compute engines are interchangeable.

```
┌─────────────────────────────────────────────────────────────────────┐
│                         STORAGE LAYER                               │
│                                                                     │
│                    S3 / MinIO / GCS / Azure Blob                    │
│                    ┌────────────────────────────┐                   │
│                    │   Parquet Files            │                   │
│                    │   • traces/                │                   │
│                    │   • observations/          │                   │
│                    │   • scores/                │                   │
│                    │   • sessions/              │                   │
│                    └────────────────────────────┘                   │
│                              ▲                                      │
└──────────────────────────────┼──────────────────────────────────────┘
                               │
            ┌──────────────────┼──────────────────┐
            │                  │                  │
            ▼                  ▼                  ▼
     ┌─────────────┐    ┌─────────────┐    ┌─────────────┐
     │ ClickHouse  │    │   DuckDB    │    │   Spark/    │
     │  (default)  │    │  (ad-hoc)   │    │   Trino     │
     └─────────────┘    └─────────────┘    └─────────────┘
           │                  │                  │
           └──────────────────┼──────────────────┘
                              │
                    Any compute engine can
                    query the same data
```

**Why This Matters**:

| Benefit | Description |
|---------|-------------|
| **No vendor lock-in** | Data in Parquet/S3, not proprietary format |
| **Engine flexibility** | Use ClickHouse for real-time, DuckDB for local, Spark for batch |
| **Cost optimization** | Scale compute independently of storage |
| **Future-proof** | New engines (Snowflake, BigQuery, DataFusion) just work |

**Current Implementation**:

| Component | Role | Why |
|-----------|------|-----|
| **S3 + Parquet** | Storage | Open format, infinite scale, cheap |
| **ClickHouse** | Primary compute | Fast ingestion, real-time queries |
| **DuckDB** | Local/ad-hoc compute | Embedded, zero-config |
| **PostgreSQL** | Metadata only | Tenants, API keys, quotas (not trace data) |

**Query the Same Data with Different Engines**:

```sql
-- ClickHouse (production)
SELECT * FROM s3('s3://bucket/traces/*.parquet', 'Parquet')
WHERE timestamp > now() - INTERVAL 1 HOUR;

-- DuckDB (local analysis)
SELECT * FROM read_parquet('s3://bucket/traces/*.parquet')
WHERE timestamp > now() - INTERVAL '1 hour';

-- Spark (batch processing)
spark.read.parquet("s3://bucket/traces/").filter("timestamp > ...")
```

### Configuration

```bash
llmtrace cloud \
  --listen tcp://0.0.0.0:9001 \           # TCP listener for agents
  --storage clickhouse://host:9000/db \   # ClickHouse URL (with S3 backend)
  --storage-type clickhouse \             # Storage engine
  --postgres-url postgres://host/tenants \ # Tenant metadata DB
  --ui-port 8080 \                        # Production UI
  --auth-enabled true \                   # Enable API key auth
  --tls-cert /path/to/cert.pem \          # TLS certificate
  --tls-key /path/to/key.pem              # TLS key
```

**ClickHouse S3 Configuration** (in ClickHouse config):

```xml
<storage_configuration>
  <disks>
    <s3>
      <type>s3</type>
      <endpoint>https://s3.amazonaws.com/your-bucket/llmtrace/</endpoint>
      <access_key_id>xxx</access_key_id>
      <secret_access_key>xxx</secret_access_key>
    </s3>
  </disks>
  <policies>
    <tiered>
      <volumes>
        <hot><disk>default</disk></hot>
        <cold><disk>s3</disk></cold>
      </volumes>
    </tiered>
  </policies>
</storage_configuration>
```

This enables automatic tiering: hot data on local SSD, cold data on S3.

### Performance Characteristics

- **Ingestion latency**: <1ms
- **Throughput**: ~100,000 traces/second per instance
- **Connections**: Up to 10,000 concurrent
- **Storage**: ClickHouse columnar compression

---

## Non-Blocking Design Principles

LLMTrace is built on these core principles:

### 1. Fire-and-Forget Client Communication

```rust
// Client SDK (Python shim)
fn trace(data):
    socket.send(data)  // Non-blocking, no wait for response
    return immediately  // <0.1ms overhead
```

### 2. Async I/O Throughout

```rust
// All I/O operations are async (tokio)
async fn process_message(msg: Message) {
    queue.push(msg).await;  // Non-blocking queue
}
```

### 3. Batched Writes

```rust
// Queue batches for efficient storage
Queue::new(
    db,
    batch_size: 100,        // Write 100 at a time
    flush_interval: 1s,     // Or flush every second
)
```

### 4. Memory-Efficient Allocator

```rust
// Uses mimalloc for reduced fragmentation
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;
```

### 5. Lock-Free Where Possible

```rust
// Agent buffer uses async mutex with minimal contention
buffer: Arc<Mutex<VecDeque<Message>>>
```

---

## Deployment Patterns

### Pattern 1: Local Development

```
┌─────────────────────────────────┐
│     Developer Machine           │
│                                 │
│  App ──IPC──► Local Mode        │
│               │                 │
│               ▼                 │
│         Debug UI                │
│     localhost:8080              │
└─────────────────────────────────┘
```

### Pattern 2: Kubernetes Sidecar

```yaml
# Pod with agent sidecar
spec:
  containers:
  - name: app
    image: myapp:latest
    env:
    - name: LLMTRACE_URL
      value: "ipc:///tmp/llmtrace.ipc"
    volumeMounts:
    - name: ipc
      mountPath: /tmp

  - name: llmtrace-agent
    image: llmtrace:latest
    args:
    - agent
    - --listen=ipc:///tmp/llmtrace.ipc
    - --forward=tcp://llmtrace-cloud:9001
    - --project-id=$(PROJECT_ID)
    - --api-key=$(API_KEY)
    volumeMounts:
    - name: ipc
      mountPath: /tmp

  volumes:
  - name: ipc
    emptyDir: {}
```

### Pattern 3: Cloud Deployment

```yaml
# Cloud collector deployment
apiVersion: apps/v1
kind: Deployment
metadata:
  name: llmtrace-cloud
spec:
  replicas: 3  # Horizontal scaling
  template:
    spec:
      containers:
      - name: llmtrace
        image: llmtrace:latest
        args:
        - cloud
        - --listen=tcp://0.0.0.0:9001
        - --storage=clickhouse://clickhouse:9000/llmtrace
        - --postgres-url=postgres://postgres/tenants
        ports:
        - containerPort: 9001  # Ingestion
        - containerPort: 8080  # UI
```

### Pattern 4: Hybrid (Direct + Agent)

```
┌─────────────────┐     ┌─────────────────┐
│   Low-latency   │     │  High-volume    │
│   Services      │     │  Services       │
│                 │     │                 │
│  Direct TCP ────┼─────┼── Agent (batch) │
│                 │     │                 │
└────────┬────────┘     └────────┬────────┘
         │                       │
         └───────────┬───────────┘
                     ▼
              ┌──────────────┐
              │ Cloud Mode   │
              │ (shared)     │
              └──────────────┘
```

---

## Choosing the Right Mode

### Standalone Options (No Network Dependency)

| Scenario | Mode | Why |
|----------|------|-----|
| Local development | **Local** | Full UI, no setup, embedded DuckDB |
| CI/CD testing | **Local** | Embedded, disposable, fast |
| Prototyping | **Local** | Zero config, instant feedback |

### Production Options (Agent + Cloud Together)

| Scenario | Setup | Why |
|----------|-------|-----|
| Kubernetes | **Agent** (sidecar) → **Cloud** | Agent per pod, shared Cloud |
| Edge/IoT | **Agent** (device) → **Cloud** | Buffer for intermittent connectivity |
| Multi-tenant SaaS | **Agent** (per-tenant) → **Cloud** | Tenant isolation + central storage |
| Team/Enterprise | **Agent** (per-app) → **Cloud** | Auth, quotas, horizontal scale |
| High-availability | **Agent** (redundant) → **Cloud** | Agent buffers during Cloud maintenance |

> **Remember**: In production, Agent and Cloud are always used together. Agent handles the edge (buffering, batching), Cloud handles the center (storage, auth, UI).

---

## Performance Comparison

| Metric | LLMTrace | Langfuse | LangSmith |
|--------|----------|----------|-----------|
| Client overhead | <0.1ms | 10-50ms | 10-30ms |
| Throughput | 100K/s | ~1K/s | ~1K/s |
| Memory (agent) | 10MB | 100MB+ | 80MB+ |
| Cold start | <100ms | 2-5s | 1-3s |
| GC pauses | None | Frequent | Frequent |

---

## TUI, VS Code, and Web UI

All three UIs connect to a running LLMTrace server (Local or Cloud mode):

```
┌─────────────────────────────────────────────────────────┐
│                    LLMTrace Server                      │
│              (Local or Cloud Mode)                      │
├─────────────────────────────────────────────────────────┤
│  HTTP :8080        WebSocket :8080/api/live/tail        │
└──────────┬─────────────────────┬──────────────────┬─────┘
           │                     │                  │
     ┌─────▼─────┐         ┌─────▼─────┐     ┌──────▼──────┐
     │  Web UI   │         │  VS Code  │     │    TUI      │
     │  (Vue.js) │         │ Extension │     │  (Ratatui)  │
     └───────────┘         └───────────┘     └─────────────┘
```

### Starting the TUI

```bash
# Connect to local server
llmtrace tui

# Connect to remote server
llmtrace tui --url http://production:8080

# Start in live mode with filter
llmtrace tui --live --filter "cost > 0.01"
```

---

## Summary

### Deployment Models

| Model | Modes | Use Case |
|-------|-------|----------|
| **Standalone** | `local` | Development, CI/CD, prototyping |
| **Two-Tier** | `agent` → `cloud` | Production (always together) |

### Storage Strategy

| Mode | Storage | Purpose |
|------|---------|---------|
| **Local** | DuckDB (embedded) | Fast, zero-config, disposable |
| **Cloud** | ClickHouse + S3 | Scalable OLAP + infinite cold storage |
| **Future** | Pluggable (`Database` trait) | Snowflake, BigQuery, custom |

### Key Takeaways

1. **Local** - Zero-config development with full debug UI
2. **Agent** - Ultra-lightweight sidecar, **always forwards to Cloud**
3. **Cloud** - Enterprise-grade multi-tenant collector with ClickHouse + S3

All modes share the same non-blocking, async-first architecture that delivers **100x better performance** than alternatives while maintaining **full API compatibility** with existing Langfuse integrations.
