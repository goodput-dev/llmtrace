# Observations

Observations are the building blocks within a trace. They represent individual operations and form a tree structure showing the execution flow.

## Observation Types

LLMTrace supports three observation types:

| Type | Purpose | Key Metrics |
|------|---------|-------------|
| **GENERATION** | LLM API calls | Tokens, cost, model, latency |
| **SPAN** | Logical groupings | Duration, input/output |
| **EVENT** | Point-in-time markers | Timestamp, metadata |

## Generations

Generations track LLM API calls with automatic metric capture.

### Basic Usage

```python
from llmtrace import generation
import openai

@generation(model="gpt-4")
def call_llm(prompt: str):
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": prompt}]
    )
    return response.choices[0].message.content
```

### Full Options

```python
@generation(
    name="intent-classifier",      # Descriptive name
    model="gpt-4",                 # Model identifier
    model_parameters={             # Model settings
        "temperature": 0.7,
        "max_tokens": 500
    },
    metadata={                     # Additional context
        "prompt_template": "v2",
        "use_case": "classification"
    }
)
def classify(text: str):
    pass
```

### Captured Metrics

Generations automatically capture:

```python
{
    "observation_type": "GENERATION",
    "model": "gpt-4",
    "input_tokens": 150,
    "output_tokens": 75,
    "total_tokens": 225,
    "cost_usd": 0.0067,
    "latency_ms": 1234,
    "time_to_first_token_ms": 456,
    "input": {
        "messages": [...]
    },
    "output": {
        "content": "..."
    }
}
```

### Context Manager Style

```python
from llmtrace import ManualObservation

with ManualObservation(
    name="llm-call",
    observation_type="generation",
    model="gpt-4"
) as obs:
    obs.set_input({"prompt": prompt})

    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": prompt}]
    )

    obs.set_output(response.choices[0].message.content)
    obs.set_tokens(
        input_tokens=response.usage.prompt_tokens,
        output_tokens=response.usage.completion_tokens
    )
```

## Spans

Spans group related operations and measure duration.

### Basic Usage

```python
from llmtrace import span

@span(name="data-preparation")
def prepare_data(raw_data: dict):
    cleaned = clean(raw_data)
    transformed = transform(cleaned)
    return transformed
```

### Nested Spans

```python
@trace(name="agent")
def run_agent():

    @span(name="planning")
    def plan():

        @span(name="gather-context")
        def gather():
            return fetch_context()

        @span(name="analyze")
        def analyze(context):
            return analyze_context(context)

        context = gather()
        return analyze(context)

    plan()
```

Creates:

```
TRACE: agent
└── SPAN: planning
    ├── SPAN: gather-context
    └── SPAN: analyze
```

### Manual Input/Output

```python
from llmtrace import ManualObservation

with ManualObservation(name="database-query", observation_type="span") as obs:
    obs.set_input({"query": "SELECT * FROM users", "limit": 100})

    results = database.execute(query)

    obs.set_output({
        "row_count": len(results),
        "columns": list(results[0].keys())
    })
```

### Async Spans

```python
@span(name="async-operation")
async def fetch_data():
    async with aiohttp.ClientSession() as session:
        response = await session.get(url)
        return await response.json()
```

## Events

Events mark point-in-time occurrences.

### Basic Usage

```python
from llmtrace import event

@trace(name="agent")
def run_agent():
    event(name="agent-started")

    # Processing...
    event(name="checkpoint", metadata={"step": 1})

    # More processing...
    event(name="agent-completed", metadata={"success": True})
```

### Event With Context

```python
event(
    name="cache-hit",
    metadata={
        "cache_key": "user_123_context",
        "ttl_remaining": 3600
    },
    timestamp=datetime.now()  # Optional: defaults to now
)
```

### Common Event Patterns

```python
# State transitions
event(name="state-change", metadata={"from": "pending", "to": "processing"})

# User actions
event(name="user-feedback", metadata={"rating": 5, "comment": "Great!"})

# System events
event(name="rate-limit-hit", metadata={"limit": 100, "current": 101})

# Decision points
event(name="model-selected", metadata={"model": "gpt-4", "reason": "complex-query"})
```

## Observation Hierarchy

Observations form a tree based on execution context:

```python
@trace(name="workflow")
def run_workflow():                          # Root

    @span(name="step-1")
    def step1():                             # Child of trace
        @generation(model="gpt-4")
        def gen1():                          # Child of step-1
            pass

        event(name="completed")              # Child of step-1

    @span(name="step-2")
    def step2():                             # Child of trace
        pass

    step1()
    step2()
```

Result:

```
TRACE: workflow
├── SPAN: step-1
│   ├── GENERATION: gen1
│   └── EVENT: completed
└── SPAN: step-2
```

## Observation Fields

All observations share common fields:

| Field | Type | Description |
|-------|------|-------------|
| `id` | UUID | Unique identifier |
| `trace_id` | UUID | Parent trace |
| `parent_observation_id` | UUID | Parent observation (if nested) |
| `name` | string | Descriptive name |
| `observation_type` | enum | GENERATION, SPAN, EVENT |
| `start_time` | timestamp | When started |
| `end_time` | timestamp | When ended |
| `metadata` | object | Arbitrary JSON |
| `input` | object | Input data |
| `output` | object | Output data |

### Generation-Specific Fields

| Field | Type | Description |
|-------|------|-------------|
| `model` | string | Model identifier |
| `model_parameters` | object | Temperature, max_tokens, etc. |
| `input_tokens` | int | Prompt tokens |
| `output_tokens` | int | Completion tokens |
| `total_tokens` | int | Sum of tokens |
| `cost_usd` | float | Calculated cost |
| `time_to_first_token_ms` | int | TTFT latency |

## Parallel Observations

Track concurrent operations:

```python
import asyncio

@trace(name="parallel-workflow")
async def run_parallel():

    @span(name="parallel-group")
    async def parallel():
        async def task1():
            with ManualObservation(name="task-1", observation_type="span"):
                await asyncio.sleep(1)

        async def task2():
            with ManualObservation(name="task-2", observation_type="span"):
                await asyncio.sleep(1)

        await asyncio.gather(task1(), task2())

    await parallel()
```

The timeline view shows overlapping execution.

## Error Handling

Errors are captured automatically:

```python
@span(name="risky-operation")
def risky():
    raise ValueError("Something went wrong")
```

The observation will have:

```python
{
    "has_error": true,
    "error": {
        "type": "ValueError",
        "message": "Something went wrong",
        "stack_trace": "..."
    }
}
```

### Partial Errors

```python
with ManualObservation(name="batch-process", observation_type="span") as obs:
    results = []
    errors = []

    for item in items:
        try:
            results.append(process(item))
        except Exception as e:
            errors.append({"item": item, "error": str(e)})

    obs.set_output({"results": results, "errors": errors})
    if errors:
        obs.set_level("warning")  # Not a complete failure
```

## Filtering Observations

In the UI, filter observations by:

- **Type** - Show only generations, spans, or events
- **Duration** - Find slow operations
- **Error** - Show failed observations
- **Name** - Search by observation name
- **Model** - Filter by LLM model

## Best Practices

### Naming

```python
# Good - descriptive and consistent
@span(name="fetch-user-context")
@generation(name="classify-intent", model="gpt-4")
event(name="cache-miss")

# Bad - vague or inconsistent
@span(name="step1")
@generation(name="LLM", model="gpt-4")
event(name="event")
```

### Granularity

```python
# Good - meaningful groupings
@span(name="user-authentication")
def authenticate():
    validate_token()
    fetch_user()
    check_permissions()

# Bad - too granular
@span(name="validate")
@span(name="fetch")
@span(name="check")
```

### Metadata

```python
# Good - useful debugging context
@generation(
    model="gpt-4",
    metadata={
        "prompt_version": "v2.1",
        "max_retries": 3,
        "cache_enabled": True
    }
)

# Bad - redundant or excessive
@generation(
    model="gpt-4",
    metadata={
        "timestamp": "...",  # Already captured
        "entire_config": {...}  # Too much data
    }
)
```

## Next Steps

- [Projects](projects.md) - Project and tenant management
- [Cost Tracking](../guides/cost-tracking.md) - Automatic cost calculation
- [Python SDK](../sdk/python.md) - Full API reference
