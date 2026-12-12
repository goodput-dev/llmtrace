# REST API

The LLMTrace REST API provides programmatic access to traces, observations, projects, and analytics.

## Base URL

```
Local:  http://localhost:8080/api/v1
Cloud:  https://api.llmtrace.io/v1
```

## Authentication

Include your API key in the `Authorization` header:

```bash
curl -H "Authorization: Bearer pk_your_api_key:sk_your_secret" \
  https://api.llmtrace.io/v1/traces
```

See [Authentication](authentication.md) for details.

## Traces

### List Traces

```http
GET /traces
```

Query parameters:

| Parameter | Type | Description |
|-----------|------|-------------|
| `name` | string | Filter by trace name |
| `user_id` | string | Filter by user ID |
| `session_id` | string | Filter by session ID |
| `environment` | string | Filter by environment |
| `has_error` | boolean | Filter by error status |
| `start_time` | ISO 8601 | Start of time range |
| `end_time` | ISO 8601 | End of time range |
| `tags` | string[] | Filter by tags (comma-separated) |
| `limit` | integer | Max results (default: 50, max: 1000) |
| `offset` | integer | Pagination offset |
| `order_by` | string | Sort field (timestamp, duration, cost) |
| `order` | string | Sort order (asc, desc) |

Example:

```bash
curl "http://localhost:8080/api/v1/traces?name=customer-support&limit=10"
```

Response:

```json
{
  "traces": [
    {
      "id": "550e8400-e29b-41d4-a716-446655440000",
      "name": "customer-support",
      "project_id": "proj_abc123",
      "timestamp": "2024-01-15T10:30:00Z",
      "end_time": "2024-01-15T10:30:02Z",
      "duration_ms": 2000,
      "environment": "production",
      "user_id": "user_123",
      "session_id": "session_456",
      "tags": ["gpt-4", "support"],
      "has_error": false,
      "total_tokens": 456,
      "cost_usd": 0.0089
    }
  ],
  "total": 142,
  "has_more": true
}
```

### Get Trace

```http
GET /traces/{trace_id}
```

Response:

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "name": "customer-support",
  "project_id": "proj_abc123",
  "timestamp": "2024-01-15T10:30:00Z",
  "end_time": "2024-01-15T10:30:02Z",
  "duration_ms": 2000,
  "environment": "production",
  "user_id": "user_123",
  "session_id": "session_456",
  "tags": ["gpt-4", "support"],
  "metadata": {
    "version": "2.0"
  },
  "input": {
    "query": "How do I reset my password?"
  },
  "output": {
    "response": "To reset your password..."
  },
  "has_error": false,
  "observations": [
    {
      "id": "obs_123",
      "trace_id": "550e8400...",
      "parent_observation_id": null,
      "name": "classify",
      "observation_type": "GENERATION",
      "model": "gpt-4",
      "start_time": "2024-01-15T10:30:00.100Z",
      "end_time": "2024-01-15T10:30:00.600Z",
      "duration_ms": 500,
      "input_tokens": 50,
      "output_tokens": 10,
      "cost_usd": 0.002
    }
  ]
}
```

### Create Trace

```http
POST /traces
```

Request body:

```json
{
  "name": "my-trace",
  "project_id": "proj_abc123",
  "environment": "production",
  "user_id": "user_123",
  "session_id": "session_456",
  "tags": ["api"],
  "metadata": {
    "version": "1.0"
  },
  "input": {
    "query": "Hello"
  }
}
```

Response:

```json
{
  "id": "new-trace-id",
  "name": "my-trace",
  "timestamp": "2024-01-15T10:30:00Z",
  "status": "running"
}
```

### Update Trace

```http
PATCH /traces/{trace_id}
```

Request body:

```json
{
  "output": {
    "response": "Hello back!"
  },
  "end_time": "2024-01-15T10:30:02Z"
}
```

### Delete Trace

```http
DELETE /traces/{trace_id}
```

Query parameters:

| Parameter | Type | Description |
|-----------|------|-------------|
| `hard` | boolean | Permanent delete (default: false = soft delete) |

## Observations

### List Observations

```http
GET /traces/{trace_id}/observations
```

Response:

```json
{
  "observations": [
    {
      "id": "obs_123",
      "trace_id": "550e8400...",
      "parent_observation_id": null,
      "name": "classify",
      "observation_type": "GENERATION",
      "model": "gpt-4",
      "start_time": "2024-01-15T10:30:00.100Z",
      "end_time": "2024-01-15T10:30:00.600Z",
      "duration_ms": 500,
      "input": {...},
      "output": {...},
      "input_tokens": 50,
      "output_tokens": 10,
      "cost_usd": 0.002
    }
  ]
}
```

### Create Observation

```http
POST /traces/{trace_id}/observations
```

Request body:

```json
{
  "name": "llm-call",
  "observation_type": "GENERATION",
  "model": "gpt-4",
  "parent_observation_id": "parent_obs_id",
  "input": {
    "messages": [...]
  },
  "model_parameters": {
    "temperature": 0.7
  }
}
```

### Update Observation

```http
PATCH /observations/{observation_id}
```

Request body:

```json
{
  "output": {
    "content": "Response text"
  },
  "input_tokens": 100,
  "output_tokens": 50,
  "end_time": "2024-01-15T10:30:01Z"
}
```

## Projects

### List Projects

```http
GET /projects
```

Response:

```json
{
  "projects": [
    {
      "id": "proj_abc123",
      "name": "Production App",
      "description": "Main production application",
      "created_at": "2024-01-01T00:00:00Z",
      "settings": {
        "retention_days": 30
      }
    }
  ]
}
```

### Create Project

```http
POST /projects
```

Request body:

```json
{
  "name": "New Project",
  "description": "Project description",
  "settings": {
    "retention_days": 30,
    "rate_limit_rps": 100
  }
}
```

### Get Project

```http
GET /projects/{project_id}
```

### Update Project

```http
PATCH /projects/{project_id}
```

### Delete Project

```http
DELETE /projects/{project_id}
```

## API Keys

### List API Keys

```http
GET /projects/{project_id}/api-keys
```

Response:

```json
{
  "api_keys": [
    {
      "id": "key_abc123",
      "name": "Production Server",
      "prefix": "pk_abc...",
      "scopes": ["traces:write", "traces:read"],
      "created_at": "2024-01-01T00:00:00Z",
      "expires_at": "2025-01-01T00:00:00Z",
      "last_used_at": "2024-01-15T10:30:00Z"
    }
  ]
}
```

### Create API Key

```http
POST /projects/{project_id}/api-keys
```

Request body:

```json
{
  "name": "New Key",
  "scopes": ["traces:write", "traces:read"],
  "expires_in_days": 365
}
```

Response:

```json
{
  "id": "key_xyz789",
  "name": "New Key",
  "api_key": "pk_full_key_here",
  "secret": "sk_full_secret_here"
}
```

> **Note**: The secret is only returned once at creation time.

### Revoke API Key

```http
DELETE /projects/{project_id}/api-keys/{key_id}
```

## Metrics

### Get Metrics

```http
GET /metrics
```

Query parameters:

| Parameter | Type | Description |
|-----------|------|-------------|
| `start_time` | ISO 8601 | Start of time range |
| `end_time` | ISO 8601 | End of time range |
| `group_by` | string | Group by field (name, model, environment) |
| `interval` | string | Time interval (hour, day, week) |

Response:

```json
{
  "metrics": {
    "total_traces": 10234,
    "total_tokens": 5678900,
    "total_cost_usd": 123.45,
    "avg_duration_ms": 1234,
    "error_rate": 0.02
  },
  "by_group": {
    "customer-support": {
      "traces": 5000,
      "tokens": 2500000,
      "cost_usd": 60.00
    }
  },
  "time_series": [
    {
      "timestamp": "2024-01-15T00:00:00Z",
      "traces": 500,
      "tokens": 250000,
      "cost_usd": 5.00
    }
  ]
}
```

### Get Dashboard Data

```http
GET /dashboard
```

Response:

```json
{
  "summary": {
    "total_traces": 10234,
    "traces_today": 542,
    "total_cost_usd": 123.45,
    "cost_today_usd": 12.34,
    "error_rate": 0.02
  },
  "charts": {
    "traces_over_time": [...],
    "cost_by_model": [...],
    "latency_percentiles": [...]
  },
  "recent_traces": [...]
}
```

## Search

### Search Traces

```http
POST /search/traces
```

Request body:

```json
{
  "query": "password reset",
  "filters": {
    "name": "customer-support",
    "environment": "production",
    "start_time": "2024-01-01T00:00:00Z",
    "has_error": false
  },
  "limit": 50,
  "offset": 0
}
```

Response:

```json
{
  "results": [
    {
      "trace": {...},
      "score": 0.95,
      "highlights": {
        "input": "How do I <em>reset</em> my <em>password</em>?"
      }
    }
  ],
  "total": 42,
  "facets": {
    "environment": {
      "production": 30,
      "staging": 12
    }
  }
}
```

## Evaluations

### Create Evaluation

```http
POST /traces/{trace_id}/evaluations
```

Request body:

```json
{
  "name": "quality-score",
  "score": 0.85,
  "passed": true,
  "metadata": {
    "evaluator": "gpt-4-judge"
  }
}
```

### List Evaluations

```http
GET /traces/{trace_id}/evaluations
```

## Health

### Health Check

```http
GET /health
```

Response:

```json
{
  "status": "ok",
  "service": "llmtrace",
  "version": "0.1.0",
  "uptime_seconds": 86400
}
```

### Ready Check

```http
GET /ready
```

Response:

```json
{
  "ready": true,
  "storage": "ok",
  "auth": "ok"
}
```

## Error Responses

All errors return a consistent format:

```json
{
  "error": {
    "code": "NOT_FOUND",
    "message": "Trace not found",
    "details": {
      "trace_id": "invalid-id"
    }
  }
}
```

### Error Codes

| Code | HTTP Status | Description |
|------|-------------|-------------|
| `BAD_REQUEST` | 400 | Invalid request format |
| `UNAUTHORIZED` | 401 | Missing or invalid auth |
| `FORBIDDEN` | 403 | Insufficient permissions |
| `NOT_FOUND` | 404 | Resource not found |
| `RATE_LIMITED` | 429 | Too many requests |
| `INTERNAL_ERROR` | 500 | Server error |

## Rate Limiting

Rate limits are per API key:

- **Default**: 100 requests/second
- **Burst**: 200 requests

Rate limit headers:

```http
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 95
X-RateLimit-Reset: 1705312800
```

## Pagination

Paginated endpoints return:

```json
{
  "data": [...],
  "total": 1000,
  "limit": 50,
  "offset": 100,
  "has_more": true
}
```

Use `offset` for pagination:

```bash
# Page 1
curl "http://localhost:8080/api/v1/traces?limit=50&offset=0"

# Page 2
curl "http://localhost:8080/api/v1/traces?limit=50&offset=50"
```

## Next Steps

- [WebSocket API](websocket.md) - Real-time streaming
- [Authentication](authentication.md) - Auth details
- [Python SDK](../sdk/python.md) - SDK documentation
