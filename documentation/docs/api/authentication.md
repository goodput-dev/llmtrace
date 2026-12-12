# Authentication

LLMTrace uses API keys for authentication in production environments. Local mode runs without authentication by default.

## API Key Structure

Each API key consists of two parts:

- **Public Key** (`pk_...`) - Identifies the key
- **Secret Key** (`sk_...`) - Authenticates requests

Both are required for authentication:

```
pk_abc123def456...
sk_xyz789ghi012...
```

## Authentication Methods

### Bearer Token

Combine the public and secret keys:

```bash
curl -H "Authorization: Bearer pk_abc123:sk_xyz789" \
  https://api.llmtrace.io/v1/traces
```

### Header Authentication

Alternatively, use separate headers:

```bash
curl \
  -H "X-API-Key: pk_abc123" \
  -H "X-API-Secret: sk_xyz789" \
  https://api.llmtrace.io/v1/traces
```

### SDK Configuration

=== "Python"

    ```python
    from llmtrace import configure

    configure(
        host="api.llmtrace.io",
        api_key="pk_abc123",
        api_secret="sk_xyz789"
    )
    ```

=== "TypeScript"

    ```typescript
    const client = new LLMTraceClient({
      baseUrl: 'https://api.llmtrace.io',
      apiKey: 'pk_abc123',
      apiSecret: 'sk_xyz789'
    });
    ```

### Environment Variables

```bash
export LLMTRACE_API_KEY=pk_abc123
export LLMTRACE_API_SECRET=sk_xyz789
```

## Creating API Keys

### Via UI

1. Navigate to **Settings** → **API Keys**
2. Click **Create API Key**
3. Enter a name and select scopes
4. Copy the secret key (shown only once)

### Via API

```bash
curl -X POST https://api.llmtrace.io/v1/projects/proj_123/api-keys \
  -H "Authorization: Bearer pk_admin:sk_admin_secret" \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Production Server",
    "scopes": ["traces:write", "traces:read"],
    "expires_in_days": 365
  }'
```

Response:

```json
{
  "id": "key_abc123",
  "name": "Production Server",
  "api_key": "pk_abc123def456...",
  "secret": "sk_xyz789ghi012...",
  "scopes": ["traces:write", "traces:read"],
  "expires_at": "2025-01-15T00:00:00Z"
}
```

> **Important**: The secret is only returned at creation time. Store it securely.

### Via CLI

```bash
llmtrace api-key create \
  --project proj_123 \
  --name "Production Server" \
  --scopes traces:write,traces:read
```

## API Key Scopes

Scopes control what actions an API key can perform:

| Scope | Permissions |
|-------|-------------|
| `traces:write` | Create traces and observations |
| `traces:read` | Query traces |
| `traces:delete` | Delete traces |
| `project:read` | Read project settings |
| `project:write` | Modify project settings |
| `api-keys:read` | List API keys |
| `api-keys:write` | Create/revoke API keys |
| `admin` | Full access |

### Minimal Scopes

Use the minimal scopes needed:

```python
# For application tracing only
configure(api_key="pk_app", api_secret="sk_app")
# Scopes: traces:write

# For dashboards/monitoring
configure(api_key="pk_monitor", api_secret="sk_monitor")
# Scopes: traces:read

# For admin tasks
configure(api_key="pk_admin", api_secret="sk_admin")
# Scopes: admin
```

## Key Rotation

### Rotate a Key

```bash
curl -X POST https://api.llmtrace.io/v1/api-keys/key_abc123/rotate \
  -H "Authorization: Bearer pk_admin:sk_admin" \
  -d '{
    "grace_period_hours": 24
  }'
```

Response:

```json
{
  "id": "key_abc123",
  "new_secret": "sk_new_secret...",
  "old_secret_expires_at": "2024-01-16T10:30:00Z"
}
```

During the grace period, both old and new secrets work.

### Automated Rotation

```python
from llmtrace.admin import rotate_key

# Rotate with 24-hour grace period
new_secret = rotate_key(
    key_id="key_abc123",
    grace_period_hours=24
)

# Update your secret storage
update_secret("LLMTRACE_API_SECRET", new_secret)
```

## Key Expiration

### Set Expiration

```bash
curl -X POST https://api.llmtrace.io/v1/projects/proj_123/api-keys \
  -H "Authorization: Bearer pk_admin:sk_admin" \
  -d '{
    "name": "Temporary Key",
    "scopes": ["traces:write"],
    "expires_in_days": 30
  }'
```

### Extend Expiration

```bash
curl -X PATCH https://api.llmtrace.io/v1/api-keys/key_abc123 \
  -H "Authorization: Bearer pk_admin:sk_admin" \
  -d '{
    "expires_at": "2025-12-31T23:59:59Z"
  }'
```

## Revoking Keys

### Revoke Immediately

```bash
curl -X DELETE https://api.llmtrace.io/v1/api-keys/key_abc123 \
  -H "Authorization: Bearer pk_admin:sk_admin"
```

### List Active Keys

```bash
curl https://api.llmtrace.io/v1/projects/proj_123/api-keys \
  -H "Authorization: Bearer pk_admin:sk_admin"
```

## Security Best Practices

### 1. Never Commit Keys

Add to `.gitignore`:

```
.env
.env.local
*.key
```

Use environment variables:

```python
import os
from llmtrace import configure

configure(
    api_key=os.environ["LLMTRACE_API_KEY"],
    api_secret=os.environ["LLMTRACE_API_SECRET"]
)
```

### 2. Use Secrets Management

```python
# AWS Secrets Manager
import boto3
from llmtrace import configure

secrets = boto3.client('secretsmanager')
secret = secrets.get_secret_value(SecretId='llmtrace-keys')
keys = json.loads(secret['SecretString'])

configure(
    api_key=keys['api_key'],
    api_secret=keys['api_secret']
)
```

### 3. Separate Keys per Environment

```bash
# Development
LLMTRACE_API_KEY=pk_dev_...
LLMTRACE_API_SECRET=sk_dev_...

# Staging
LLMTRACE_API_KEY=pk_staging_...
LLMTRACE_API_SECRET=sk_staging_...

# Production
LLMTRACE_API_KEY=pk_prod_...
LLMTRACE_API_SECRET=sk_prod_...
```

### 4. Rotate Regularly

Set up automated rotation:

```yaml
# GitHub Action for monthly rotation
name: Rotate API Keys
on:
  schedule:
    - cron: '0 0 1 * *'  # First of each month

jobs:
  rotate:
    runs-on: ubuntu-latest
    steps:
      - name: Rotate LLMTrace Key
        run: |
          NEW_SECRET=$(llmtrace api-key rotate --key $KEY_ID)
          # Update secrets storage
```

### 5. Monitor Key Usage

```bash
curl https://api.llmtrace.io/v1/api-keys/key_abc123/usage \
  -H "Authorization: Bearer pk_admin:sk_admin"
```

Response:

```json
{
  "key_id": "key_abc123",
  "last_used_at": "2024-01-15T10:30:00Z",
  "usage": {
    "last_24h": 1523,
    "last_7d": 10234,
    "last_30d": 45678
  },
  "by_endpoint": {
    "POST /traces": 45000,
    "GET /traces": 678
  }
}
```

## Local Development

### Disable Authentication

For local development, authentication is disabled by default:

```bash
llmtrace local  # No auth required
```

### Enable Local Auth

For testing auth in development:

```bash
llmtrace local --require-auth

# Create a test key
llmtrace api-key create --name "Test Key"
```

## OAuth (Cloud Mode)

For the Production UI, LLMTrace supports OAuth:

### Supported Providers

- GitHub
- Google
- Microsoft
- Custom OIDC

### Configuration

```toml
# config.toml
[auth]
type = "oauth"

[auth.providers.github]
client_id = "..."
client_secret = "..."

[auth.providers.google]
client_id = "..."
client_secret = "..."
```

### User Mapping

OAuth users are mapped to projects:

```python
@on_user_login
def map_user_to_project(user):
    if user.email.endswith("@company.com"):
        return "prod-project"
    return "dev-project"
```

## Error Responses

### 401 Unauthorized

```json
{
  "error": {
    "code": "UNAUTHORIZED",
    "message": "Invalid or missing API key"
  }
}
```

### 403 Forbidden

```json
{
  "error": {
    "code": "FORBIDDEN",
    "message": "API key does not have required scope: traces:delete"
  }
}
```

### 429 Rate Limited

```json
{
  "error": {
    "code": "RATE_LIMITED",
    "message": "Rate limit exceeded",
    "retry_after_seconds": 60
  }
}
```

## Next Steps

- [REST API](rest.md) - API reference
- [Projects](../concepts/projects.md) - Project management
- [Self-Hosted](../deployment/self-hosted.md) - Deployment guide
