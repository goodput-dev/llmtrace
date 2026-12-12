# Docker Deployment

Deploy LLMTrace using Docker for easy containerized deployments.

## Quick Start

```bash
# Local mode (development)
docker run -d \
  --name llmtrace \
  -p 8080:8080 \
  -v llmtrace-data:/data \
  ghcr.io/llmtrace/llmtrace:latest local

# Cloud mode (production)
docker run -d \
  --name llmtrace \
  -p 8080:8080 \
  -p 9001:9001 \
  -e LLMTRACE_STORAGE_TYPE=clickhouse \
  -e LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace \
  ghcr.io/llmtrace/llmtrace:latest cloud
```

## Images

### Official Images

```bash
# Latest stable
ghcr.io/llmtrace/llmtrace:latest

# Specific version
ghcr.io/llmtrace/llmtrace:v0.1.0

# Development
ghcr.io/llmtrace/llmtrace:dev
```

### Image Size

| Image | Size |
|-------|------|
| llmtrace:latest | ~50 MB |
| llmtrace:dev | ~100 MB |

## Docker Compose

### Local Development

```yaml
# docker-compose.yml
version: '3.8'

services:
  llmtrace:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: local
    ports:
      - "8080:8080"    # UI
      - "9001:9001"    # API
    volumes:
      - llmtrace-data:/data
    environment:
      - LLMTRACE_LOG_LEVEL=info
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3

volumes:
  llmtrace-data:
```

### Production with ClickHouse

```yaml
# docker-compose-prod.yml
version: '3.8'

services:
  llmtrace:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: cloud
    ports:
      - "8080:8080"
      - "9001:9001"
    environment:
      - LLMTRACE_STORAGE_TYPE=clickhouse
      - LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace
      - LLMTRACE_AUTH_ENABLED=true
      - LLMTRACE_AUTH_SECRET=${AUTH_SECRET}
    depends_on:
      - clickhouse
    restart: unless-stopped
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3

  clickhouse:
    image: clickhouse/clickhouse-server:latest
    ports:
      - "9000:9000"
      - "8123:8123"
    volumes:
      - clickhouse-data:/var/lib/clickhouse
    environment:
      - CLICKHOUSE_DB=llmtrace
      - CLICKHOUSE_USER=llmtrace
      - CLICKHOUSE_PASSWORD=${CLICKHOUSE_PASSWORD}
    ulimits:
      nofile:
        soft: 262144
        hard: 262144

volumes:
  clickhouse-data:
```

### Full Stack with S3

```yaml
# docker-compose-full.yml
version: '3.8'

services:
  llmtrace:
    image: ghcr.io/llmtrace/llmtrace:latest
    command: cloud
    ports:
      - "8080:8080"
      - "9001:9001"
    environment:
      - LLMTRACE_STORAGE_TYPE=hybrid
      - LLMTRACE_STORAGE_URL=clickhouse://clickhouse:9000/llmtrace
      - LLMTRACE_S3_BUCKET=llmtrace-data
      - LLMTRACE_S3_REGION=us-east-1
      - AWS_ACCESS_KEY_ID=${AWS_ACCESS_KEY_ID}
      - AWS_SECRET_ACCESS_KEY=${AWS_SECRET_ACCESS_KEY}
      - LLMTRACE_AUTH_ENABLED=true
      - LLMTRACE_AUTH_SECRET=${AUTH_SECRET}
      - LLMTRACE_RATE_LIMIT_RPS=100
    depends_on:
      - clickhouse
    restart: unless-stopped

  clickhouse:
    image: clickhouse/clickhouse-server:latest
    volumes:
      - clickhouse-data:/var/lib/clickhouse
      - ./clickhouse-config.xml:/etc/clickhouse-server/config.d/config.xml
    environment:
      - CLICKHOUSE_DB=llmtrace
    ulimits:
      nofile:
        soft: 262144
        hard: 262144

  nginx:
    image: nginx:alpine
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - ./nginx.conf:/etc/nginx/nginx.conf
      - ./certs:/etc/nginx/certs
    depends_on:
      - llmtrace

volumes:
  clickhouse-data:
```

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `LLMTRACE_HOST` | Bind address | `0.0.0.0` |
| `LLMTRACE_PORT` | API port | `9001` |
| `LLMTRACE_UI_PORT` | UI port | `8080` |
| `LLMTRACE_STORAGE_TYPE` | Storage backend | `duckdb` |
| `LLMTRACE_STORAGE_URL` | Storage connection URL | - |
| `LLMTRACE_S3_BUCKET` | S3 bucket | - |
| `LLMTRACE_S3_REGION` | S3 region | `us-east-1` |
| `LLMTRACE_AUTH_ENABLED` | Enable auth | `false` |
| `LLMTRACE_AUTH_SECRET` | JWT secret | - |
| `LLMTRACE_RATE_LIMIT_RPS` | Rate limit | `100` |
| `LLMTRACE_LOG_LEVEL` | Log level | `info` |

## Volumes

### Data Persistence

```yaml
volumes:
  llmtrace-data:
    driver: local
    driver_opts:
      type: none
      device: /data/llmtrace
      o: bind
```

### Configuration

```yaml
services:
  llmtrace:
    volumes:
      - ./config.toml:/etc/llmtrace/config.toml:ro
      - ./plugins:/etc/llmtrace/plugins:ro
```

## Networking

### Port Mapping

| Port | Service | Protocol |
|------|---------|----------|
| 8080 | UI/HTTP API | HTTP |
| 9001 | Trace Ingestion | TCP/IPC |

### Internal Network

```yaml
networks:
  llmtrace-net:
    driver: bridge
    ipam:
      config:
        - subnet: 172.28.0.0/16

services:
  llmtrace:
    networks:
      - llmtrace-net

  clickhouse:
    networks:
      - llmtrace-net
```

## Health Checks

```yaml
services:
  llmtrace:
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 10s
```

## Resource Limits

```yaml
services:
  llmtrace:
    deploy:
      resources:
        limits:
          cpus: '2'
          memory: 2G
        reservations:
          cpus: '0.5'
          memory: 512M
```

## Logging

### JSON Logs

```yaml
services:
  llmtrace:
    logging:
      driver: json-file
      options:
        max-size: "100m"
        max-file: "3"
```

### Fluentd

```yaml
services:
  llmtrace:
    logging:
      driver: fluentd
      options:
        fluentd-address: localhost:24224
        tag: llmtrace
```

## TLS/SSL

### With Nginx

```yaml
services:
  nginx:
    image: nginx:alpine
    ports:
      - "443:443"
    volumes:
      - ./nginx-ssl.conf:/etc/nginx/nginx.conf
      - ./certs:/etc/nginx/certs
```

```nginx
# nginx-ssl.conf
server {
    listen 443 ssl;
    server_name llmtrace.example.com;

    ssl_certificate /etc/nginx/certs/cert.pem;
    ssl_certificate_key /etc/nginx/certs/key.pem;

    location / {
        proxy_pass http://llmtrace:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
    }
}
```

### With Traefik

```yaml
services:
  traefik:
    image: traefik:v2.10
    command:
      - "--api.insecure=true"
      - "--providers.docker=true"
      - "--entrypoints.websecure.address=:443"
      - "--certificatesresolvers.letsencrypt.acme.tlschallenge=true"
      - "--certificatesresolvers.letsencrypt.acme.email=admin@example.com"
      - "--certificatesresolvers.letsencrypt.acme.storage=/letsencrypt/acme.json"
    ports:
      - "443:443"
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
      - ./letsencrypt:/letsencrypt

  llmtrace:
    labels:
      - "traefik.enable=true"
      - "traefik.http.routers.llmtrace.rule=Host(`llmtrace.example.com`)"
      - "traefik.http.routers.llmtrace.tls.certresolver=letsencrypt"
```

## Scaling

### Horizontal Scaling

```yaml
services:
  llmtrace:
    deploy:
      replicas: 3
```

```bash
docker-compose up -d --scale llmtrace=3
```

### Load Balancer

```yaml
services:
  haproxy:
    image: haproxy:latest
    ports:
      - "8080:8080"
    volumes:
      - ./haproxy.cfg:/usr/local/etc/haproxy/haproxy.cfg
    depends_on:
      - llmtrace
```

## Backup

### Volume Backup

```bash
# Backup
docker run --rm \
  -v llmtrace-data:/data \
  -v $(pwd):/backup \
  alpine tar czf /backup/llmtrace-backup.tar.gz /data

# Restore
docker run --rm \
  -v llmtrace-data:/data \
  -v $(pwd):/backup \
  alpine tar xzf /backup/llmtrace-backup.tar.gz -C /
```

### Database Backup

```bash
# ClickHouse
docker exec clickhouse \
  clickhouse-client --query "BACKUP DATABASE llmtrace TO Disk('backups', 'llmtrace-$(date +%Y%m%d).zip')"
```

## Upgrade

```bash
# Pull new image
docker-compose pull

# Restart with new image
docker-compose up -d

# Verify
docker-compose logs llmtrace
```

## Troubleshooting

### View Logs

```bash
docker-compose logs -f llmtrace
```

### Shell Access

```bash
docker exec -it llmtrace /bin/sh
```

### Check Resources

```bash
docker stats llmtrace
```

### Network Debug

```bash
docker exec llmtrace curl -v http://clickhouse:9000
```

## Production Checklist

- [ ] Use specific image version, not `:latest`
- [ ] Configure resource limits
- [ ] Set up health checks
- [ ] Configure logging
- [ ] Enable TLS
- [ ] Set up backups
- [ ] Configure monitoring
- [ ] Use secrets for sensitive data
- [ ] Set restart policy

## Next Steps

- [Kubernetes](kubernetes.md) - Kubernetes deployment
- [Self-Hosted](self-hosted.md) - General deployment
- [Cloud Mode](cloud.md) - Cloud mode features
