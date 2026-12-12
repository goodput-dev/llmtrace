# Concepts Overview

Understanding LLMTrace's core concepts will help you effectively instrument and debug your LLM applications.

## Core Data Model

LLMTrace uses a hierarchical data model designed specifically for LLM applications:

```
Project
└── Trace
    └── Observation
        ├── GENERATION (LLM calls)
        ├── SPAN (logical groupings)
        └── EVENT (point-in-time)
```

## Projects

A **project** is the top-level container for organizing your traces. Projects provide:

- **Isolation** - Separate traces by application, team, or environment
- **Access Control** - Per-project API keys and permissions
- **Quotas** - Resource limits per project
- **Analytics** - Aggregated metrics and insights

```python
from llmtrace import configure

configure(project_id="my-project")
```

## Traces

A **trace** represents a single execution of your application, from start to finish. Every trace has:

| Field | Description |
|-------|-------------|
| `id` | Unique identifier (UUID) |
| `name` | Human-readable name |
| `timestamp` | Start time |
| `environment` | dev, staging, production |
| `user_id` | Optional user identifier |
| `session_id` | Optional session grouping |
| `tags` | Searchable labels |
| `metadata` | Arbitrary JSON data |

```python
@trace(
    name="chat-completion",
    environment="production",
    user_id="user_123",
    tags=["gpt-4", "customer-support"]
)
def handle_chat():
    pass
```

## Observations

**Observations** are the building blocks within a trace. They form a tree structure representing the execution flow.

### Types

| Type | Purpose | Captures |
|------|---------|----------|
| **GENERATION** | LLM API calls | Model, tokens, cost, latency |
| **SPAN** | Logical groupings | Duration, input/output |
| **EVENT** | Point-in-time markers | Timestamp, metadata |

### Hierarchy

Observations nest naturally to show parent-child relationships:

```python
@trace(name="agent")
def run_agent():
    @span(name="planning")
    def plan():
        @generation(model="gpt-4")
        def think():
            return call_llm("Plan the task")
        return think()

    @span(name="execution")
    def execute():
        @generation(model="gpt-4")
        def act():
            return call_llm("Execute the plan")
        return act()

    plan()
    execute()
```

This creates:

```
Trace: agent
├── SPAN: planning
│   └── GENERATION: think
└── SPAN: execution
    └── GENERATION: act
```

## Generations

A **generation** specifically tracks LLM API calls. It automatically captures:

- **Model** - gpt-4, claude-3, etc.
- **Input tokens** - Prompt token count
- **Output tokens** - Completion token count
- **Cost** - Calculated from token counts
- **Latency** - Time to first token, total time
- **Messages** - Full input/output content

```python
@generation(model="gpt-4", name="classifier")
def classify(text: str):
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": text}]
    )
    return response.choices[0].message.content
```

## Spans

**Spans** group related operations without being specific to LLM calls:

```python
@span(name="data-preparation")
def prepare_data():
    # Database queries, transformations, etc.
    data = fetch_from_db()
    return transform(data)
```

Use spans for:

- Database operations
- API calls to other services
- Data processing steps
- Logical groupings

## Events

**Events** mark point-in-time occurrences within a trace:

```python
from llmtrace import event

@trace(name="agent")
def run_agent():
    event(name="agent-started", metadata={"version": "1.0"})

    result = process()

    event(name="agent-completed", metadata={"success": True})
    return result
```

Use events for:

- State transitions
- User actions
- Cache hits/misses
- Decision points

## Metadata

All entities support arbitrary metadata:

```python
@trace(
    name="analysis",
    metadata={
        "version": "2.1.0",
        "experiment_id": "exp_123",
        "feature_flags": ["new_model", "fast_path"]
    }
)
def analyze():
    pass
```

Metadata is:

- Searchable via the API
- Visible in the UI
- Useful for debugging and analytics

## Tags

Tags are string labels for filtering:

```python
@trace(
    name="agent",
    tags=["production", "high-priority", "customer:acme"]
)
def run_agent():
    pass
```

Best practices for tags:

- Use consistent naming: `env:production`, `team:ml`
- Keep them searchable: avoid UUIDs in tags
- Use metadata for complex data

## Sessions

Group related traces into sessions:

```python
from llmtrace import configure

configure(session_id="session_abc")

# All traces now belong to session_abc
@trace(name="turn-1")
def handle_turn_1():
    pass

@trace(name="turn-2")
def handle_turn_2():
    pass
```

Sessions are useful for:

- Multi-turn conversations
- User workflows
- A/B testing groups

## Environments

Separate traces by deployment environment:

```python
from llmtrace import configure
import os

configure(environment=os.getenv("ENV", "development"))
```

Common environments:

- `development` - Local development
- `staging` - Pre-production testing
- `production` - Live traffic

## Data Flow

```
Your Application
       │
       ▼ (SDK captures trace data)
┌──────────────┐
│  LLMTrace    │
│   Client     │
└──────┬───────┘
       │ (IPC / TCP)
       ▼
┌──────────────┐
│  Collector   │
└──────┬───────┘
       │
       ▼
┌──────────────┐     ┌──────────────┐
│   Storage    │ ◄── │   UI/API     │
│  (DuckDB/    │     │              │
│   S3/CH)     │     └──────────────┘
└──────────────┘
```

## Next Steps

- [Traces](traces.md) - Deep dive into traces
- [Observations](observations.md) - Understanding observation types
- [Projects](projects.md) - Project and tenant management
