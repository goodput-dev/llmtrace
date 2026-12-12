# Cost Tracking

LLMTrace automatically calculates and tracks costs for all LLM API calls, helping you understand and optimize your spending.

## How It Works

```
LLM API Call
    ↓
Token Count Captured
    ↓
Model Pricing Applied
    ↓
Cost Calculated & Stored
```

## Automatic Cost Calculation

When you use the SDK with integrations, costs are calculated automatically:

```python
from llmtrace.integrations.openai import instrument_openai
import openai

instrument_openai()

# Cost is automatically calculated
response = openai.chat.completions.create(
    model="gpt-4",
    messages=[{"role": "user", "content": "Hello!"}]
)
```

The trace includes:

```json
{
  "observation_type": "GENERATION",
  "model": "gpt-4",
  "input_tokens": 10,
  "output_tokens": 50,
  "cost_usd": 0.0033
}
```

## Viewing Costs

### Dashboard

The dashboard shows cost metrics:

- **Total Cost** - Sum of all trace costs
- **Cost by Model** - Breakdown per model
- **Cost by Trace** - Per-trace costs
- **Cost Trend** - Over time

### Trace Detail

Each trace shows:

```
┌─────────────────────────────────────┐
│  Trace: customer-support            │
├─────────────────────────────────────┤
│  Duration: 2.3s                     │
│  Tokens:   1,234 (in: 234, out: 1K) │
│  Cost:     $0.0456                  │
└─────────────────────────────────────┘
```

### Per-Observation Costs

```
├── GENERATION: classify (gpt-4)
│   └── Cost: $0.0012 (40 tokens)
├── GENERATION: respond (gpt-4)
│   └── Cost: $0.0044 (150 tokens)
```

## Cost Reports

### Daily Summary

```python
from llmtrace import get_cost_report

report = get_cost_report(
    start_time=datetime.now() - timedelta(days=1),
    group_by="day"
)

print(f"Yesterday's cost: ${report.total:.2f}")
```

### By Model

```python
report = get_cost_report(
    start_time=datetime.now() - timedelta(days=7),
    group_by="model"
)

for model, cost in report.by_model.items():
    print(f"{model}: ${cost:.2f}")
```

### By User

```python
report = get_cost_report(
    start_time=datetime.now() - timedelta(days=7),
    group_by="user_id"
)

for user_id, cost in report.by_user.items():
    print(f"User {user_id}: ${cost:.2f}")
```

### By Trace Name

```python
report = get_cost_report(
    start_time=datetime.now() - timedelta(days=7),
    group_by="trace_name"
)

for trace_name, cost in report.by_trace_name.items():
    print(f"{trace_name}: ${cost:.2f}")
```

## Custom Pricing

Override default pricing for your organization's rates:

### Global Configuration

```python
from llmtrace import configure

configure(
    model_costs={
        "gpt-4": {"input": 0.03, "output": 0.06},
        "gpt-4-turbo": {"input": 0.01, "output": 0.03},
        "gpt-3.5-turbo": {"input": 0.0005, "output": 0.0015},
        "claude-3-opus": {"input": 0.015, "output": 0.075},
        "claude-3-sonnet": {"input": 0.003, "output": 0.015}
    }
)
```

### Per-Integration

```python
from llmtrace.integrations.openai import instrument_openai

instrument_openai(
    model_costs={
        "gpt-4": {"input": 0.025, "output": 0.05}  # Custom rate
    }
)
```

### Cost Overrides

For specific scenarios:

```python
from llmtrace import ManualObservation

with ManualObservation(
    name="custom-model",
    observation_type="generation",
    model="custom-model-v1"
) as obs:
    result = call_custom_model()
    obs.set_tokens(100, 500)
    obs.set_cost(0.05)  # Manual cost override
```

## Default Pricing

Built-in pricing (as of early 2024):

### OpenAI

| Model | Input (per 1K) | Output (per 1K) |
|-------|----------------|-----------------|
| gpt-4-turbo | $0.01 | $0.03 |
| gpt-4 | $0.03 | $0.06 |
| gpt-3.5-turbo | $0.0005 | $0.0015 |
| text-embedding-3-small | $0.00002 | - |
| text-embedding-3-large | $0.00013 | - |

### Anthropic

| Model | Input (per 1K) | Output (per 1K) |
|-------|----------------|-----------------|
| claude-3-opus | $0.015 | $0.075 |
| claude-3-sonnet | $0.003 | $0.015 |
| claude-3-haiku | $0.00025 | $0.00125 |

## Cost Alerts

### Configure Alerts

```python
from llmtrace import configure_alerts

configure_alerts(
    cost_threshold_daily=100,    # Alert if daily cost > $100
    cost_threshold_trace=5,      # Alert if single trace > $5
    notification_email="alerts@company.com"
)
```

### Webhook Alerts

```python
configure_alerts(
    cost_threshold_daily=100,
    webhook_url="https://hooks.slack.com/services/..."
)
```

### Custom Alert Handler

```python
from llmtrace.events import on_cost_alert

@on_cost_alert
def handle_cost_alert(alert):
    print(f"Cost alert: {alert.type}")
    print(f"Current cost: ${alert.current_cost:.2f}")
    print(f"Threshold: ${alert.threshold:.2f}")
    send_slack_notification(alert)
```

## Cost Optimization

### Identify Expensive Traces

```python
from llmtrace import search_traces

expensive = search_traces(
    order_by="cost",
    order="desc",
    limit=10
)

for trace in expensive:
    print(f"{trace.name}: ${trace.cost:.4f}")
```

### Token Analysis

```python
from llmtrace import get_token_stats

stats = get_token_stats(
    trace_name="customer-support",
    start_time=datetime.now() - timedelta(days=7)
)

print(f"Avg input tokens: {stats.avg_input_tokens}")
print(f"Avg output tokens: {stats.avg_output_tokens}")
print(f"P95 input tokens: {stats.p95_input_tokens}")
```

### Model Comparison

```python
from llmtrace import compare_models

comparison = compare_models(
    trace_name="classify",
    models=["gpt-4", "gpt-3.5-turbo"],
    start_time=datetime.now() - timedelta(days=7)
)

for model, metrics in comparison.items():
    print(f"{model}:")
    print(f"  Avg cost: ${metrics.avg_cost:.4f}")
    print(f"  Avg latency: {metrics.avg_latency_ms}ms")
```

## Budget Controls

### Set Project Budget

```python
from llmtrace import set_budget

set_budget(
    project_id="prod-app",
    daily_limit=500,
    monthly_limit=10000,
    action="warn"  # or "block"
)
```

### Rate Limiting by Cost

```python
from llmtrace import configure

configure(
    max_cost_per_request=5.0,  # Reject traces over $5
    action="reject"
)
```

## Exporting Cost Data

### CSV Export

```python
from llmtrace import export_costs

export_costs(
    start_time=datetime.now() - timedelta(days=30),
    format="csv",
    output_path="costs.csv"
)
```

### API Query

```python
from llmtrace import get_cost_data

costs = get_cost_data(
    start_time=datetime.now() - timedelta(days=30),
    group_by=["day", "model"]
)

# Returns DataFrame-like structure
for row in costs:
    print(f"{row.date} {row.model}: ${row.cost:.2f}")
```

## Best Practices

### 1. Tag for Attribution

```python
@trace(
    name="agent",
    tags=["team:ml", "project:chatbot"],
    metadata={"cost_center": "engineering"}
)
def run_agent():
    pass
```

### 2. Monitor Regularly

Set up daily cost reports:

```python
from llmtrace import schedule_report

schedule_report(
    schedule="daily",
    recipients=["team@company.com"],
    include=["total_cost", "by_model", "top_traces"]
)
```

### 3. Use Appropriate Models

Track cost/quality trade-offs:

```python
# Compare GPT-4 vs GPT-3.5 for same task
@trace(name="classify", tags=[f"model:{model}"])
def classify(text: str, model: str):
    pass
```

### 4. Cache Results

Use caching to reduce duplicate calls:

```python
from llmtrace import span

@span(name="llm-with-cache")
def cached_call(prompt: str):
    cache_key = hash(prompt)
    if result := cache.get(cache_key):
        event(name="cache-hit")
        return result

    result = call_llm(prompt)
    cache.set(cache_key, result)
    return result
```

## Next Steps

- [Evaluations](evaluations.md) - Measure quality vs cost
- [Live Debugging](live-debugging.md) - Debug expensive traces
- [Python SDK](../sdk/python.md) - Full API reference
