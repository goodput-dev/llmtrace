# WebSocket API

The WebSocket API provides real-time streaming of traces and observations.

## Connection

### Endpoint

```
ws://localhost:8080/ws
wss://api.llmtrace.io/ws  (Cloud)
```

### Authentication

Include the API key as a query parameter or in the first message:

```javascript
// Query parameter
const ws = new WebSocket('ws://localhost:8080/ws?token=pk_key:sk_secret');

// Or send auth message first
ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'auth',
    token: 'pk_key:sk_secret'
  }));
};
```

## Message Format

All messages use JSON:

```json
{
  "type": "message_type",
  "id": "optional_message_id",
  "payload": {}
}
```

## Subscriptions

### Subscribe to Traces

```json
{
  "type": "subscribe",
  "channel": "traces",
  "filters": {
    "name": "customer-support",
    "environment": "production",
    "has_error": true
  }
}
```

Response:

```json
{
  "type": "subscribed",
  "channel": "traces",
  "subscription_id": "sub_abc123"
}
```

### Subscribe to Observations

```json
{
  "type": "subscribe",
  "channel": "observations",
  "filters": {
    "trace_id": "trace_123"
  }
}
```

### Subscribe to Metrics

```json
{
  "type": "subscribe",
  "channel": "metrics",
  "interval": "1m"
}
```

### Unsubscribe

```json
{
  "type": "unsubscribe",
  "subscription_id": "sub_abc123"
}
```

## Live Tail

### Start Live Tail

```json
{
  "type": "subscribe",
  "channel": "live_tail",
  "filters": {
    "name": "customer-support"
  }
}
```

### Receive Events

```json
{
  "type": "trace",
  "subscription_id": "sub_abc123",
  "payload": {
    "id": "trace_xyz",
    "name": "customer-support",
    "timestamp": "2024-01-15T10:30:00Z",
    "status": "running"
  }
}
```

### Trace Updates

```json
{
  "type": "trace_update",
  "subscription_id": "sub_abc123",
  "payload": {
    "id": "trace_xyz",
    "status": "completed",
    "duration_ms": 2000,
    "has_error": false
  }
}
```

### Observation Events

```json
{
  "type": "observation",
  "subscription_id": "sub_abc123",
  "payload": {
    "id": "obs_123",
    "trace_id": "trace_xyz",
    "name": "llm-call",
    "observation_type": "GENERATION",
    "status": "started"
  }
}
```

## Streaming Trace Creation

### Start Trace

```json
{
  "type": "trace_start",
  "payload": {
    "name": "my-trace",
    "project_id": "proj_abc",
    "environment": "production",
    "input": {"query": "Hello"}
  }
}
```

Response:

```json
{
  "type": "trace_started",
  "payload": {
    "id": "trace_new123",
    "name": "my-trace"
  }
}
```

### Add Observation

```json
{
  "type": "observation_start",
  "payload": {
    "trace_id": "trace_new123",
    "name": "llm-call",
    "observation_type": "GENERATION",
    "model": "gpt-4"
  }
}
```

### Update Observation

```json
{
  "type": "observation_update",
  "payload": {
    "id": "obs_456",
    "output": {"content": "Response"},
    "input_tokens": 100,
    "output_tokens": 50
  }
}
```

### End Observation

```json
{
  "type": "observation_end",
  "payload": {
    "id": "obs_456",
    "status": "completed"
  }
}
```

### End Trace

```json
{
  "type": "trace_end",
  "payload": {
    "id": "trace_new123",
    "output": {"response": "Done"},
    "status": "completed"
  }
}
```

## Server-Sent Events (SSE)

For simpler streaming, use SSE:

### Endpoint

```
GET /api/v1/stream/traces
```

### Headers

```http
Accept: text/event-stream
Authorization: Bearer pk_key:sk_secret
```

### Query Parameters

| Parameter | Type | Description |
|-----------|------|-------------|
| `name` | string | Filter by trace name |
| `environment` | string | Filter by environment |
| `has_error` | boolean | Filter by error status |

### Example

```javascript
const eventSource = new EventSource(
  '/api/v1/stream/traces?name=customer-support',
  {
    headers: {
      'Authorization': 'Bearer pk_key:sk_secret'
    }
  }
);

eventSource.onmessage = (event) => {
  const trace = JSON.parse(event.data);
  console.log('New trace:', trace);
};

eventSource.addEventListener('trace_update', (event) => {
  const update = JSON.parse(event.data);
  console.log('Trace updated:', update);
});
```

### Event Types

| Event | Description |
|-------|-------------|
| `trace` | New trace started |
| `trace_update` | Trace updated |
| `trace_end` | Trace completed |
| `observation` | New observation |
| `observation_update` | Observation updated |
| `observation_end` | Observation completed |
| `heartbeat` | Keep-alive (every 30s) |

## Client Libraries

### JavaScript/TypeScript

```typescript
import { LLMTraceWebSocket } from '@llmtrace/client';

const ws = new LLMTraceWebSocket({
  url: 'ws://localhost:8080/ws',
  token: 'pk_key:sk_secret'
});

ws.on('connected', () => {
  console.log('Connected');
});

// Subscribe to live tail
ws.subscribe('traces', {
  name: 'customer-support'
}, (trace) => {
  console.log('New trace:', trace);
});

// Subscribe to specific trace
ws.subscribe('observations', {
  trace_id: 'trace_123'
}, (observation) => {
  console.log('Observation:', observation);
});

// Clean up
ws.close();
```

### Python

```python
from llmtrace import WebSocketClient

client = WebSocketClient(
    url="ws://localhost:8080/ws",
    token="pk_key:sk_secret"
)

@client.on_trace
def handle_trace(trace):
    print(f"New trace: {trace.name}")

@client.on_observation
def handle_observation(obs):
    print(f"Observation: {obs.name}")

# Start with filters
client.connect(filters={
    "name": "customer-support"
})
```

## Connection Management

### Heartbeat

Server sends heartbeats every 30 seconds:

```json
{
  "type": "heartbeat",
  "timestamp": "2024-01-15T10:30:00Z"
}
```

### Reconnection

Handle disconnects with exponential backoff:

```javascript
const ws = new LLMTraceWebSocket({
  url: 'ws://localhost:8080/ws',
  reconnect: true,
  reconnectInterval: 1000,
  maxReconnectAttempts: 10
});

ws.on('reconnected', () => {
  // Re-subscribe after reconnect
  ws.resubscribeAll();
});
```

### Connection State

```json
{
  "type": "connection_state",
  "payload": {
    "status": "connected",
    "subscriptions": ["sub_abc123", "sub_def456"],
    "connected_at": "2024-01-15T10:00:00Z"
  }
}
```

## Error Handling

### Error Messages

```json
{
  "type": "error",
  "error": {
    "code": "SUBSCRIPTION_FAILED",
    "message": "Invalid filter: unknown field 'foo'",
    "subscription_id": "sub_abc123"
  }
}
```

### Error Codes

| Code | Description |
|------|-------------|
| `AUTH_FAILED` | Authentication failed |
| `SUBSCRIPTION_FAILED` | Subscription error |
| `RATE_LIMITED` | Too many messages |
| `INVALID_MESSAGE` | Malformed message |
| `INTERNAL_ERROR` | Server error |

## Rate Limiting

WebSocket rate limits:

| Limit | Value |
|-------|-------|
| Messages per second | 50 |
| Subscriptions per connection | 100 |
| Connections per API key | 10 |

When rate limited:

```json
{
  "type": "error",
  "error": {
    "code": "RATE_LIMITED",
    "message": "Too many messages",
    "retry_after_ms": 1000
  }
}
```

## Examples

### Live Dashboard

```javascript
const ws = new LLMTraceWebSocket({ url, token });

// Subscribe to metrics
ws.subscribe('metrics', { interval: '1m' }, (metrics) => {
  updateDashboard(metrics);
});

// Subscribe to errors
ws.subscribe('traces', { has_error: true }, (trace) => {
  showErrorAlert(trace);
});
```

### Trace Debugger

```javascript
// Watch specific trace
ws.subscribe('observations', { trace_id }, (obs) => {
  addToTree(obs);
});

ws.subscribe('traces', { trace_id }, (update) => {
  updateTraceHeader(update);
});
```

### Log Aggregation

```python
@client.on_trace
async def forward_to_datadog(trace):
    await datadog.send_trace(trace)

@client.on_observation
async def forward_observation(obs):
    if obs.observation_type == "GENERATION":
        await datadog.send_generation(obs)

client.connect()
```

## Next Steps

- [REST API](rest.md) - REST endpoints
- [Authentication](authentication.md) - Auth details
- [Live Debugging](../guides/live-debugging.md) - Debugging guide
