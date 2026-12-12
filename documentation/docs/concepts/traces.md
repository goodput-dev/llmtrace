# Traces

Traces are the fundamental unit of observability in LLMTrace. Each trace represents a complete execution of your LLM application.

## Trace Structure

```python
{
    "id": "550e8400-e29b-41d4-a716-446655440000",
    "name": "customer-support-agent",
    "project_id": "proj_abc123",
    "timestamp": "2024-01-15T10:30:00Z",
    "end_time": "2024-01-15T10:30:05Z",
    "environment": "production",
    "user_id": "user_123",
    "session_id": "session_456",
    "tags": ["gpt-4", "support", "priority:high"],
    "metadata": {
        "version": "1.2.0",
        "feature_flags": ["new_model"]
    },
    "has_error": false,
    "input": {"query": "How do I reset my password?"},
    "output": {"response": "To reset your password..."}
}
```

## Creating Traces

### Decorator Style

The most common way to create traces:

```python
from llmtrace import trace

@trace(name="my-agent")
def run_agent(prompt: str):
    # Your code here
    return result
```

### Context Manager Style

For more control:

```python
from llmtrace import trace

def run_agent(prompt: str):
    with trace(name="my-agent") as t:
        t.set_input({"prompt": prompt})
        result = process(prompt)
        t.set_output({"result": result})
        return result
```

### Manual Style

For maximum flexibility:

```python
from llmtrace import Trace

t = Trace(name="my-agent")
t.start()
try:
    result = process(prompt)
    t.set_output(result)
except Exception as e:
    t.set_error(e)
    raise
finally:
    t.end()
```

## Trace Options

### Basic Options

```python
@trace(
    name="agent",                    # Required: descriptive name
    user_id="user_123",              # Optional: track by user
    session_id="session_456",        # Optional: group related traces
    environment="production",        # Optional: deployment environment
    tags=["gpt-4", "support"],       # Optional: searchable labels
    metadata={"version": "1.0"}      # Optional: arbitrary data
)
def run_agent():
    pass
```

### Input/Output Capture

```python
@trace(name="agent", capture_input=True, capture_output=True)
def run_agent(prompt: str):
    return generate_response(prompt)
```

By default:
- `capture_input=True` - Function arguments are captured
- `capture_output=True` - Return value is captured

Disable for sensitive data:

```python
@trace(name="agent", capture_input=False)
def run_agent(api_key: str, prompt: str):
    # api_key won't be logged
    pass
```

## Trace Lifecycle

```
┌─────────────────────────────────────────────────────────┐
│                      TRACE LIFECYCLE                     │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  Created ──► Running ──► Completed                      │
│                │              │                         │
│                ▼              ▼                         │
│             Error          Success                      │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

### States

1. **Created** - Trace initialized but not started
2. **Running** - Trace is actively recording
3. **Completed** - Trace finished (success or error)

## Nested Traces

Traces can be nested for complex workflows:

```python
@trace(name="orchestrator")
def run_orchestrator():

    @trace(name="sub-agent-1")
    def run_sub_agent_1():
        pass

    @trace(name="sub-agent-2")
    def run_sub_agent_2():
        pass

    run_sub_agent_1()
    run_sub_agent_2()
```

This creates separate traces linked by parent reference.

## Async Traces

Full async/await support:

```python
@trace(name="async-agent")
async def run_agent(prompt: str):
    result = await async_llm_call(prompt)
    return result
```

With context manager:

```python
async def run_agent(prompt: str):
    async with trace(name="async-agent") as t:
        result = await async_llm_call(prompt)
        t.set_output(result)
        return result
```

## Error Handling

Errors are automatically captured:

```python
@trace(name="agent")
def run_agent():
    # If this raises, the trace captures the error
    response = call_llm()
    return response
```

The trace will include:

```python
{
    "has_error": true,
    "error": {
        "type": "APIError",
        "message": "Rate limit exceeded",
        "stack_trace": "..."
    }
}
```

### Manual Error Handling

```python
from llmtrace import trace

with trace(name="agent") as t:
    try:
        result = risky_operation()
    except RecoverableError as e:
        t.add_event("error-recovered", {"error": str(e)})
        result = fallback_operation()
    except FatalError as e:
        t.set_error(e)
        raise
```

## Searching Traces

### By Time

```python
from llmtrace import search_traces
from datetime import datetime, timedelta

traces = search_traces(
    start_time=datetime.now() - timedelta(hours=24),
    end_time=datetime.now()
)
```

### By Tags

```python
traces = search_traces(
    tags=["production", "error"]
)
```

### By User

```python
traces = search_traces(
    user_id="user_123"
)
```

### Full-Text Search

```python
traces = search_traces(
    query="password reset"
)
```

## Trace Aggregations

Get metrics across traces:

```python
from llmtrace import get_trace_metrics

metrics = get_trace_metrics(
    start_time=datetime.now() - timedelta(days=7),
    group_by="name"
)

# Returns:
# {
#     "customer-support": {
#         "count": 1523,
#         "avg_duration_ms": 2340,
#         "error_rate": 0.02,
#         "total_tokens": 456000,
#         "total_cost": 12.34
#     }
# }
```

## Trace Export

Export traces for analysis:

```python
from llmtrace import export_traces

# Export as JSON
traces = export_traces(
    start_time=datetime.now() - timedelta(hours=1),
    format="json"
)

# Export as CSV
export_traces(
    start_time=datetime.now() - timedelta(hours=1),
    format="csv",
    output_path="traces.csv"
)
```

## Best Practices

### Naming

Use action-oriented, descriptive names:

```python
# Good
@trace(name="generate-customer-response")
@trace(name="classify-support-ticket")
@trace(name="extract-entities")

# Bad
@trace(name="main")
@trace(name="process")
@trace(name="run")
```

### Tagging Strategy

Use consistent tag formats:

```python
tags=[
    "env:production",      # Environment
    "team:ml",             # Team ownership
    "model:gpt-4",         # Model used
    "priority:high",       # Priority level
    "feature:new-ui"       # Feature flag
]
```

### Metadata Usage

Include debugging context:

```python
metadata={
    "version": "2.1.0",
    "commit_sha": "abc123",
    "experiment_id": "exp_456",
    "user_cohort": "premium"
}
```

## Next Steps

- [Observations](observations.md) - Understanding observation types
- [Cost Tracking](../guides/cost-tracking.md) - Track LLM costs
- [Python SDK](../sdk/python.md) - Full API reference
