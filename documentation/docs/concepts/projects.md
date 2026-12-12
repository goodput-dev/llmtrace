# Projects & Tenants

Projects provide isolation and organization for your traces. In multi-tenant deployments, projects map to tenants.

## Overview

```
Organization (Cloud Mode)
├── Project: production-app
│   ├── API Keys
│   ├── Traces
│   ├── Quotas
│   └── Team Members
├── Project: staging-app
│   └── ...
└── Project: ml-experiments
    └── ...
```

## Creating Projects

### Via UI

1. Navigate to **Projects**
2. Click **New Project**
3. Enter name and description
4. Configure settings

### Via API

```python
from llmtrace import create_project

project = create_project(
    name="my-app",
    description="Production application",
    settings={
        "retention_days": 30,
        "rate_limit_rps": 100
    }
)
```

### Via CLI

```bash
llmtrace project create \
  --name "my-app" \
  --description "Production application"
```

## Project Configuration

### Settings

| Setting | Description | Default |
|---------|-------------|---------|
| `retention_days` | How long to keep traces | 30 |
| `rate_limit_rps` | Max requests per second | 100 |
| `max_trace_size_kb` | Max trace payload size | 1024 |
| `sample_rate` | Trace sampling rate | 1.0 |

```python
from llmtrace import update_project

update_project(
    project_id="proj_abc123",
    settings={
        "retention_days": 90,
        "rate_limit_rps": 500,
        "sample_rate": 0.5  # Sample 50% of traces
    }
)
```

### Environment Variables

```bash
export LLMTRACE_PROJECT_ID=proj_abc123
```

Or in code:

```python
from llmtrace import configure

configure(project_id="proj_abc123")
```

## API Keys

Each project has its own API keys for authentication.

### Creating API Keys

```python
from llmtrace import create_api_key

key = create_api_key(
    project_id="proj_abc123",
    name="production-server",
    scopes=["traces:write", "traces:read"],
    expires_in_days=365
)

print(f"API Key: {key.api_key}")
print(f"Secret: {key.secret}")  # Only shown once!
```

### Key Scopes

| Scope | Description |
|-------|-------------|
| `traces:write` | Create traces and observations |
| `traces:read` | Query traces |
| `traces:delete` | Delete traces |
| `project:read` | Read project settings |
| `project:write` | Modify project settings |
| `admin` | Full access |

### Using API Keys

```python
from llmtrace import configure

configure(
    host="cloud.llmtrace.io",
    api_key="pk_...",
    api_secret="sk_..."
)
```

Or via environment:

```bash
export LLMTRACE_API_KEY=pk_...
export LLMTRACE_API_SECRET=sk_...
```

### Rotating Keys

```python
from llmtrace import rotate_api_key

new_key = rotate_api_key(
    project_id="proj_abc123",
    key_id="key_xyz789",
    grace_period_hours=24  # Old key works for 24h
)
```

## Multi-Tenancy

In cloud mode, each tenant is isolated:

### Tenant Isolation

```
┌─────────────────────────────────────────────────────┐
│                   LLMTrace Cloud                     │
├─────────────────────────────────────────────────────┤
│  ┌──────────┐  ┌──────────┐  ┌──────────┐          │
│  │ Tenant A │  │ Tenant B │  │ Tenant C │          │
│  ├──────────┤  ├──────────┤  ├──────────┤          │
│  │ Projects │  │ Projects │  │ Projects │          │
│  │ Traces   │  │ Traces   │  │ Traces   │          │
│  │ Quotas   │  │ Quotas   │  │ Quotas   │          │
│  └──────────┘  └──────────┘  └──────────┘          │
└─────────────────────────────────────────────────────┘
```

### Guarantees

- **Data Isolation** - Traces are stored separately
- **Access Control** - API keys only access their project
- **Resource Limits** - Quotas prevent noisy neighbors
- **Audit Logging** - All access is logged

## Quotas

Quotas prevent resource abuse:

### Default Quotas

| Resource | Default | Description |
|----------|---------|-------------|
| `traces_per_day` | 100,000 | Max traces per day |
| `storage_gb` | 10 | Max storage |
| `api_calls_per_minute` | 1,000 | Rate limit |
| `concurrent_connections` | 100 | Max connections |

### Checking Quotas

```python
from llmtrace import get_quota_usage

usage = get_quota_usage(project_id="proj_abc123")

print(f"Traces today: {usage.traces_today} / {usage.traces_limit}")
print(f"Storage: {usage.storage_gb} / {usage.storage_limit_gb} GB")
```

### Quota Exceeded Behavior

When quotas are exceeded:

1. **Soft Limit** - Warning logged, traces still accepted
2. **Hard Limit** - New traces rejected with 429 status
3. **Grace Period** - Brief overflow allowed, then blocked

```python
from llmtrace.exceptions import QuotaExceededError

try:
    with trace(name="agent"):
        pass
except QuotaExceededError as e:
    print(f"Quota exceeded: {e.resource}")
    print(f"Current: {e.current}, Limit: {e.limit}")
```

## Team Management

### Roles

| Role | Permissions |
|------|-------------|
| `owner` | Full access, billing, delete project |
| `admin` | Manage team, API keys, settings |
| `developer` | Create/read traces, use API |
| `viewer` | Read-only access |

### Adding Team Members

```python
from llmtrace import add_team_member

add_team_member(
    project_id="proj_abc123",
    email="developer@company.com",
    role="developer"
)
```

### Invitations

```python
from llmtrace import invite_user

invitation = invite_user(
    project_id="proj_abc123",
    email="new.user@company.com",
    role="developer",
    message="Join our LLMTrace project!"
)
```

## Project Templates

Create projects from templates:

```python
from llmtrace import create_project_from_template

project = create_project_from_template(
    name="new-app",
    template="production",  # or "development", "experiment"
    settings_overrides={
        "retention_days": 90
    }
)
```

### Built-in Templates

| Template | Use Case | Settings |
|----------|----------|----------|
| `development` | Local dev | Short retention, no rate limits |
| `staging` | Pre-prod | Medium retention, standard limits |
| `production` | Live apps | Long retention, strict limits |
| `experiment` | ML testing | Medium retention, high throughput |

## Migrating Projects

### Export Project Data

```bash
llmtrace project export \
  --project-id proj_abc123 \
  --output backup.json \
  --include-traces \
  --start-date 2024-01-01
```

### Import to New Project

```bash
llmtrace project import \
  --project-id proj_new456 \
  --input backup.json
```

## Best Practices

### Project Organization

```
# By Environment
production-app
staging-app
development-app

# By Team
team-ml-experiments
team-backend-api
team-frontend-chat

# By Feature
feature-customer-support
feature-code-assistant
feature-search
```

### API Key Management

1. **Separate keys per environment** - Don't share production keys
2. **Rotate regularly** - Set expiration dates
3. **Minimal scopes** - Only grant needed permissions
4. **Secure storage** - Use secrets management

### Quota Planning

1. **Start conservative** - Increase as needed
2. **Monitor usage** - Set up alerts
3. **Plan for spikes** - Allow burst capacity
4. **Archive old data** - Reduce storage costs

## Next Steps

- [Python SDK](../sdk/python.md) - SDK documentation
- [Authentication](../api/authentication.md) - Auth details
- [Self-Hosted](../deployment/self-hosted.md) - Deployment guide
