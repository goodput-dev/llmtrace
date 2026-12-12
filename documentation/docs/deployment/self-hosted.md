# Self-Hosted Deployment

Run LLMTrace on your own infrastructure with full control over data and configuration.

## Deployment Options

| Mode | Use Case | Storage | Auth |
|------|----------|---------|------|
| **Local** | Development | DuckDB | None |
| **Cloud** | Production | ClickHouse/S3 | Required |
| **Hybrid** | Mixed | DuckDB + S3 | Optional |

## Quick Start

### Binary

```bash
# Download
curl -fsSL https://get.llmtrace.io | sh

# Run local mode
llmtrace local --ui-port 8080

# Run cloud mode with ClickHouse
llmtrace cloud \
  --storage-type clickhouse \
  --storage-url clickhouse://localhost:9000/llmtrace \
  --ui-port 8080
```

### Docker

```bash
docker run -d \
  --name llmtrace \
  -p 8080:8080 \
  -p 9001:9001 \
  -v llmtrace-data:/data \
  ghcr.io/llmtrace/llmtrace:latest cloud
```

See [Docker Guide](docker.md) for detailed Docker deployment.

### Kubernetes

```bash
helm install llmtrace llmtrace/llmtrace \
  --namespace llmtrace \
  --create-namespace
```

See [Kubernetes Guide](kubernetes.md) for detailed Kubernetes deployment.

## Configuration

### Configuration File

Create `config.toml`:

```toml
[server]
host = "0.0.0.0"
port = 9001
ui_port = 8080

[storage]
type = "clickhouse"  # duckdb, clickhouse, s3, hybrid
url = "clickhouse://localhost:9000/llmtrace"

[storage.s3]
bucket = "llmtrace-traces"
region = "us-east-1"
prefix = "traces/"

[auth]
enabled = true
secret_key = "your-secret-key"  # For JWT signing

[rate_limit]
enabled = true
requests_per_second = 100
burst = 200

[retention]
default_days = 30
max_days = 365

[plugins]
directory = "/etc/llmtrace/plugins"
```

### Environment Variables

```bash
# Server
LLMTRACE_HOST=0.0.0.0
LLMTRACE_PORT=9001
LLMTRACE_UI_PORT=8080

# Storage
LLMTRACE_STORAGE_TYPE=clickhouse
LLMTRACE_STORAGE_URL=clickhouse://localhost:9000/llmtrace

# S3
LLMTRACE_S3_BUCKET=llmtrace-traces
LLMTRACE_S3_REGION=us-east-1
AWS_ACCESS_KEY_ID=...
AWS_SECRET_ACCESS_KEY=...

# Auth
LLMTRACE_AUTH_ENABLED=true
LLMTRACE_AUTH_SECRET_KEY=your-secret-key

# Rate limiting
LLMTRACE_RATE_LIMIT_RPS=100
```

### CLI Flags

```bash
llmtrace cloud \
  --host 0.0.0.0 \
  --port 9001 \
  --ui-port 8080 \
  --storage-type clickhouse \
  --storage-url "clickhouse://localhost:9000/llmtrace" \
  --require-auth \
  --rate-limit 100 \
  --config config.toml
```

## Storage Backends

### DuckDB (Local)

Best for: Development, single-node deployments

```toml
[storage]
type = "duckdb"
path = "/var/lib/llmtrace/data.db"
```

### ClickHouse

Best for: Production, high-throughput, analytics

```toml
[storage]
type = "clickhouse"
url = "clickhouse://user:password@host:9000/llmtrace"

[storage.clickhouse]
cluster = "default"
async_inserts = true
insert_quorum = 1
```

### S3 + Parquet

Best for: Long-term storage, cost optimization

```toml
[storage]
type = "s3"
bucket = "llmtrace-traces"
region = "us-east-1"
prefix = "traces/"

[storage.s3]
partition_by = "day"  # hour, day, month
compression = "zstd"
```

### Hybrid (DuckDB Cache + S3)

Best for: Fast queries with durable storage

```toml
[storage]
type = "hybrid"

[storage.s3]
bucket = "llmtrace-traces"
region = "us-east-1"

[storage.cache]
type = "duckdb"
path = "/tmp/llmtrace-cache.db"
max_size_gb = 10
ttl_hours = 24
```

## High Availability

### Multi-Node Deployment

```yaml
# docker-compose-ha.yml
version: '3'
services:
  llmtrace-1:
    image: ghcr.io/llmtrace/llmtrace:latest
    environment:
      - LLMTRACE_NODE_ID=node-1
      - LLMTRACE_STORAGE_TYPE=clickhouse
      - LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace

  llmtrace-2:
    image: ghcr.io/llmtrace/llmtrace:latest
    environment:
      - LLMTRACE_NODE_ID=node-2
      - LLMTRACE_STORAGE_TYPE=clickhouse
      - LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace

  load-balancer:
    image: nginx
    ports:
      - "8080:80"
    volumes:
      - ./nginx.conf:/etc/nginx/nginx.conf
```

### Load Balancer Config

```nginx
# nginx.conf
upstream llmtrace {
    least_conn;
    server llmtrace-1:8080;
    server llmtrace-2:8080;
}

server {
    listen 80;

    location / {
        proxy_pass http://llmtrace;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
    }
}
```

## Monitoring

### Health Checks

```bash
# Liveness
curl http://localhost:8080/health

# Readiness
curl http://localhost:8080/ready
```

### Prometheus Metrics

```toml
[metrics]
enabled = true
port = 9090
path = "/metrics"
```

Exposed metrics:

```
# Traces
llmtrace_traces_total{status="success"}
llmtrace_traces_total{status="error"}
llmtrace_trace_duration_seconds

# Observations
llmtrace_observations_total{type="GENERATION"}
llmtrace_tokens_total{model="gpt-4"}
llmtrace_cost_usd_total

# System
llmtrace_storage_size_bytes
llmtrace_active_connections
llmtrace_requests_per_second
```

### Grafana Dashboard

Import the official dashboard:

```bash
# Dashboard ID: 12345
grafana-cli dashboards install 12345
```

### Alerting

```yaml
# alertmanager.yml
groups:
  - name: llmtrace
    rules:
      - alert: HighErrorRate
        expr: rate(llmtrace_traces_total{status="error"}[5m]) > 0.1
        for: 5m
        labels:
          severity: warning

      - alert: HighLatency
        expr: histogram_quantile(0.95, llmtrace_trace_duration_seconds) > 5
        for: 5m
        labels:
          severity: warning

      - alert: StorageFull
        expr: llmtrace_storage_size_bytes / llmtrace_storage_limit_bytes > 0.9
        for: 10m
        labels:
          severity: critical
```

## Security

### TLS

```toml
[tls]
enabled = true
cert_file = "/etc/llmtrace/tls/cert.pem"
key_file = "/etc/llmtrace/tls/key.pem"
```

Or with Let's Encrypt:

```toml
[tls]
enabled = true
auto_tls = true
domains = ["llmtrace.example.com"]
email = "admin@example.com"
```

### Network Policies

```yaml
# k8s network policy
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: llmtrace
spec:
  podSelector:
    matchLabels:
      app: llmtrace
  policyTypes:
    - Ingress
    - Egress
  ingress:
    - from:
        - namespaceSelector:
            matchLabels:
              name: application
      ports:
        - port: 9001
  egress:
    - to:
        - namespaceSelector:
            matchLabels:
              name: storage
```

### Secrets Management

```yaml
# Kubernetes secrets
apiVersion: v1
kind: Secret
metadata:
  name: llmtrace-secrets
type: Opaque
stringData:
  auth-secret: "your-jwt-secret"
  s3-access-key: "..."
  s3-secret-key: "..."
```

## Backup & Recovery

### Backup

```bash
# DuckDB backup
llmtrace backup --output /backup/llmtrace-$(date +%Y%m%d).db

# S3 sync
aws s3 sync s3://llmtrace-traces s3://llmtrace-backup/

# ClickHouse backup
clickhouse-backup create
```

### Restore

```bash
# DuckDB restore
llmtrace restore --input /backup/llmtrace-20240115.db

# S3 restore
aws s3 sync s3://llmtrace-backup/ s3://llmtrace-traces/
```

## Upgrades

### Rolling Update

```bash
# Kubernetes
kubectl set image deployment/llmtrace \
  llmtrace=ghcr.io/llmtrace/llmtrace:v0.2.0

# Docker Compose
docker-compose pull
docker-compose up -d --no-deps llmtrace
```

### Database Migrations

Migrations run automatically on startup:

```bash
# Check pending migrations
llmtrace migrate --status

# Run manually
llmtrace migrate --up
```

## Troubleshooting

### Logs

```bash
# Docker
docker logs llmtrace -f

# Kubernetes
kubectl logs -f deployment/llmtrace

# Systemd
journalctl -u llmtrace -f
```

### Debug Mode

```bash
llmtrace cloud --log-level debug
```

### Common Issues

**Connection refused**
```bash
# Check if service is running
systemctl status llmtrace
netstat -tlnp | grep 8080
```

**Storage errors**
```bash
# Check ClickHouse
clickhouse-client -q "SELECT 1"

# Check S3
aws s3 ls s3://llmtrace-traces/
```

**Memory issues**
```bash
# Increase limits
LLMTRACE_MAX_MEMORY_GB=4 llmtrace cloud
```

## Next Steps

- [Docker Guide](docker.md) - Docker deployment details
- [Kubernetes Guide](kubernetes.md) - Kubernetes deployment
- [Cloud Mode](cloud.md) - Cloud mode features
