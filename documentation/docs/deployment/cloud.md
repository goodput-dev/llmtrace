# Cloud Mode

Cloud mode is designed for production deployments with multi-tenancy, authentication, rate limiting, and durable storage.

## Overview

```
┌─────────────────────────────────────────────────────────────┐
│                       Cloud Mode                             │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  Agents/SDKs ──► TCP/TLS ──► Auth ──► Rate Limit ──► Store │
│                                                              │
│  ┌──────────┐   ┌──────────┐   ┌────────────────────────┐  │
│  │ Project A│   │ Project B│   │ Storage (CH/S3)        │  │
│  │ - Traces │   │ - Traces │   │ - Partitioned by tenant│  │
│  │ - Quotas │   │ - Quotas │   │ - Compressed           │  │
│  └──────────┘   └──────────┘   └────────────────────────┘  │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

## Quick Start

```bash
# Start cloud mode with ClickHouse
llmtrace cloud \
  --storage-type clickhouse \
  --storage-url "clickhouse://localhost:9000/llmtrace" \
  --require-auth \
  --ui-port 8080
```

## Configuration

### Full Configuration

```toml
# config.toml
[server]
mode = "cloud"
host = "0.0.0.0"
port = 9001
ui_port = 8080
shutdown_timeout_secs = 30

[storage]
type = "clickhouse"
url = "clickhouse://user:pass@localhost:9000/llmtrace"

[storage.clickhouse]
cluster = "default"
distributed = true
async_inserts = true
insert_quorum = 1
max_connections = 50

[storage.s3]
bucket = "llmtrace-data"
region = "us-east-1"
prefix = "traces/"
partition_by = "day"

[auth]
enabled = true
secret_key = "${LLMTRACE_AUTH_SECRET}"
token_expiry_hours = 24
refresh_enabled = true

[rate_limit]
enabled = true
requests_per_second = 100
burst = 200
per_tenant = true

[quotas]
enabled = true
default_traces_per_day = 100000
default_storage_gb = 10
enforce = "warn"  # warn, soft, hard

[retention]
default_days = 30
max_days = 365
auto_archive = true
archive_after_days = 7

[multi_tenant]
enabled = true
isolation = "strict"  # strict, shared
default_project = "default"

[tls]
enabled = true
cert_file = "/etc/llmtrace/tls/cert.pem"
key_file = "/etc/llmtrace/tls/key.pem"

[plugins]
directory = "/etc/llmtrace/plugins"
enabled = ["pii-redactor", "cost-alerter"]
```

## Authentication

### Enable Auth

```bash
llmtrace cloud --require-auth --auth-secret "your-secret-key"
```

### Create Initial Admin

```bash
llmtrace admin create \
  --email admin@company.com \
  --password "secure-password"
```

### API Key Management

```bash
# List projects
llmtrace project list

# Create project
llmtrace project create --name "Production App"

# Create API key
llmtrace api-key create \
  --project prod-app \
  --name "Server Key" \
  --scopes traces:write,traces:read
```

### OAuth Configuration

```toml
[auth.oauth]
enabled = true

[auth.oauth.github]
client_id = "..."
client_secret = "${GITHUB_CLIENT_SECRET}"
allowed_orgs = ["mycompany"]

[auth.oauth.google]
client_id = "..."
client_secret = "${GOOGLE_CLIENT_SECRET}"
allowed_domains = ["company.com"]
```

## Multi-Tenancy

### Strict Isolation

Each tenant has completely separate data:

```toml
[multi_tenant]
enabled = true
isolation = "strict"
```

Storage is partitioned:

```
s3://bucket/
├── tenant-a/
│   ├── traces/
│   └── observations/
└── tenant-b/
    ├── traces/
    └── observations/
```

### Project Hierarchy

```
Organization
├── Project: prod-app
│   ├── Environment: production
│   └── Environment: staging
└── Project: ml-experiments
    └── Environment: development
```

### Create Projects

```python
from llmtrace.admin import create_project

project = create_project(
    name="Production App",
    settings={
        "retention_days": 90,
        "rate_limit_rps": 500,
        "quotas": {
            "traces_per_day": 1000000,
            "storage_gb": 100
        }
    }
)
```

## Rate Limiting

### Configuration

```toml
[rate_limit]
enabled = true
requests_per_second = 100
burst = 200
per_tenant = true
algorithm = "token_bucket"  # token_bucket, sliding_window
```

### Per-Project Limits

```python
from llmtrace.admin import set_rate_limit

set_rate_limit(
    project_id="prod-app",
    requests_per_second=1000,
    burst=2000
)
```

### Response Headers

```http
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 95
X-RateLimit-Reset: 1705312800
```

## Quotas

### Default Quotas

```toml
[quotas]
enabled = true
default_traces_per_day = 100000
default_storage_gb = 10
default_api_calls_per_minute = 1000
```

### Per-Project Quotas

```python
from llmtrace.admin import set_quotas

set_quotas(
    project_id="prod-app",
    quotas={
        "traces_per_day": 1000000,
        "storage_gb": 500,
        "api_calls_per_minute": 10000
    }
)
```

### Enforcement

```toml
[quotas]
enforce = "hard"  # Options:
                  # warn: Log warnings only
                  # soft: Reject with 429 but allow brief overages
                  # hard: Strict rejection
```

### Quota Alerts

```python
from llmtrace.admin import configure_quota_alerts

configure_quota_alerts(
    project_id="prod-app",
    thresholds={
        "80%": "warn",
        "90%": "email",
        "100%": "reject"
    },
    notification_email="ops@company.com"
)
```

## Storage

### ClickHouse (Recommended)

```toml
[storage]
type = "clickhouse"
url = "clickhouse://user:pass@ch1:9000,ch2:9000/llmtrace"

[storage.clickhouse]
cluster = "llmtrace_cluster"
distributed = true
replication_factor = 2
async_inserts = true
```

### S3 for Long-Term Storage

```toml
[storage]
type = "hybrid"

[storage.clickhouse]
url = "clickhouse://localhost:9000/llmtrace"
retention_days = 7  # Keep recent in CH

[storage.s3]
bucket = "llmtrace-archive"
region = "us-east-1"
partition_by = "day"
compression = "zstd"
```

### Data Tiering

```
Hot (0-7 days)   → ClickHouse (fast queries)
Warm (7-30 days) → ClickHouse cold storage
Cold (30+ days)  → S3 Parquet (archive)
```

## High Availability

### Deployment

```yaml
# docker-compose-ha.yml
version: '3'
services:
  llmtrace-1:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: cloud
    environment:
      - LLMTRACE_NODE_ID=node-1
      - LLMTRACE_CLUSTER_ENABLED=true
      - LLMTRACE_CLUSTER_NODES=llmtrace-1:9002,llmtrace-2:9002
    ports:
      - "9001:9001"

  llmtrace-2:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: cloud
    environment:
      - LLMTRACE_NODE_ID=node-2
      - LLMTRACE_CLUSTER_ENABLED=true
      - LLMTRACE_CLUSTER_NODES=llmtrace-1:9002,llmtrace-2:9002
    ports:
      - "9011:9001"

  haproxy:
    image: haproxy:latest
    ports:
      - "8080:8080"
      - "9001:9001"
    volumes:
      - ./haproxy.cfg:/usr/local/etc/haproxy/haproxy.cfg
```

### Load Balancer

```cfg
# haproxy.cfg
frontend tcp_front
    bind *:9001
    default_backend llmtrace_tcp

frontend http_front
    bind *:8080
    default_backend llmtrace_http

backend llmtrace_tcp
    balance leastconn
    server node1 llmtrace-1:9001 check
    server node2 llmtrace-2:9001 check

backend llmtrace_http
    balance roundrobin
    option httpchk GET /health
    server node1 llmtrace-1:8080 check
    server node2 llmtrace-2:8080 check
```

## Graceful Shutdown

```toml
[server]
shutdown_timeout_secs = 30
drain_connections = true
```

Shutdown sequence:

1. Stop accepting new connections
2. Wait for in-flight requests (up to timeout)
3. Flush pending writes to storage
4. Close storage connections
5. Exit

## Monitoring

### Metrics Endpoint

```bash
curl http://localhost:8080/metrics
```

### Key Metrics

```
# Tenants
llmtrace_tenants_active
llmtrace_tenant_traces_total{tenant="prod-app"}
llmtrace_tenant_quota_usage_percent{tenant="prod-app"}

# Rate Limiting
llmtrace_rate_limit_rejected_total
llmtrace_rate_limit_current_rps

# Storage
llmtrace_clickhouse_queries_total
llmtrace_s3_operations_total
llmtrace_storage_lag_seconds
```

### Health Checks

```bash
# Liveness
curl http://localhost:8080/health
# {"status":"ok","version":"0.1.0"}

# Readiness (includes storage check)
curl http://localhost:8080/ready
# {"ready":true,"storage":"ok","auth":"ok"}
```

## Security

### TLS Encryption

```toml
[tls]
enabled = true
cert_file = "/etc/llmtrace/tls/cert.pem"
key_file = "/etc/llmtrace/tls/key.pem"
min_version = "1.2"
```

### Audit Logging

```toml
[audit]
enabled = true
log_file = "/var/log/llmtrace/audit.log"
events = ["auth", "api_key", "project", "delete"]
```

### Data Encryption

```toml
[encryption]
enabled = true
key_source = "aws-kms"
key_id = "arn:aws:kms:..."
```

## Administration

### CLI Commands

```bash
# List projects
llmtrace admin projects list

# View project details
llmtrace admin projects show prod-app

# View quotas
llmtrace admin quotas show prod-app

# Export data
llmtrace admin export \
  --project prod-app \
  --start 2024-01-01 \
  --output traces.parquet
```

### Web Admin

Access at `http://localhost:8080/admin`:

- Project management
- API key management
- Quota monitoring
- User management

## Next Steps

- [Self-Hosted](self-hosted.md) - General deployment guide
- [Docker](docker.md) - Docker deployment
- [Kubernetes](kubernetes.md) - Kubernetes deployment
