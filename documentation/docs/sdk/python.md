# Python SDK

The Python SDK provides a simple, Pythonic interface for instrumenting your LLM applications.

## Installation

```bash
pip install llmtrace
```

With optional integrations:

```bash
# OpenAI auto-instrumentation
pip install llmtrace[openai]

# Anthropic auto-instrumentation
pip install llmtrace[anthropic]

# All integrations
pip install llmtrace[all]
```

## Quick Start

```python
from llmtrace import trace, generation, configure
import openai

# Configure connection (optional - defaults to localhost)
configure(host="localhost", port=8080)

@trace(name="my-agent")
def run_agent(prompt: str):
    @generation(model="gpt-4")
    def call_llm(input: str):
        response = openai.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": input}]
        )
        return response.choices[0].message.content

    return call_llm(prompt)

result = run_agent("Hello!")
```

## Configuration

### Basic Configuration

```python
from llmtrace import configure

configure(
    host="localhost",           # Collector host
    port=8080,                  # Collector port
    project_id="my-project",    # Project identifier
    environment="production",   # Environment name
    debug=False                 # Enable debug logging
)
```

### Authentication

```python
configure(
    host="cloud.llmtrace.io",
    api_key="pk_...",
    api_secret="sk_..."
)
```

### Environment Variables

```bash
export LLMTRACE_HOST=localhost
export LLMTRACE_PORT=8080
export LLMTRACE_PROJECT_ID=my-project
export LLMTRACE_API_KEY=pk_...
export LLMTRACE_API_SECRET=sk_...
export LLMTRACE_ENVIRONMENT=production
export LLMTRACE_DEBUG=false
```

## Traces

### Decorator

```python
from llmtrace import trace

@trace(name="my-workflow")
def run_workflow(data: dict):
    return process(data)
```

### With Options

```python
@trace(
    name="customer-support",
    user_id="user_123",
    session_id="session_456",
    tags=["production", "priority:high"],
    metadata={"version": "2.0"}
)
def handle_request(query: str):
    return respond(query)
```

### Context Manager

```python
from llmtrace import trace

def run_workflow(data: dict):
    with trace(name="my-workflow") as t:
        t.set_input({"data_size": len(data)})
        result = process(data)
        t.set_output({"result_size": len(result)})
        return result
```

### Async Support

```python
@trace(name="async-workflow")
async def run_async():
    result = await async_operation()
    return result

# Or with context manager
async def run_async():
    async with trace(name="async-workflow") as t:
        result = await async_operation()
        return result
```

## Generations

### Decorator

```python
from llmtrace import generation

@generation(model="gpt-4")
def call_openai(prompt: str):
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": prompt}]
    )
    return response.choices[0].message.content
```

### With Options

```python
@generation(
    name="classifier",
    model="gpt-4",
    model_parameters={
        "temperature": 0.0,
        "max_tokens": 100
    },
    metadata={"prompt_version": "v2"}
)
def classify(text: str):
    pass
```

### Manual Generation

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
    obs.set_cost(cost_usd=0.03)
```

## Spans

### Decorator

```python
from llmtrace import span

@span(name="data-processing")
def process_data(raw: dict):
    cleaned = clean(raw)
    transformed = transform(cleaned)
    return transformed
```

### Context Manager

```python
from llmtrace import ManualObservation

with ManualObservation(name="database-query", observation_type="span") as obs:
    obs.set_input({"query": sql})
    results = database.execute(sql)
    obs.set_output({"row_count": len(results)})
```

### Nested Spans

```python
@trace(name="pipeline")
def run_pipeline():
    @span(name="stage-1")
    def stage1():
        @span(name="substep-1a")
        def substep():
            pass
        substep()

    @span(name="stage-2")
    def stage2():
        pass

    stage1()
    stage2()
```

## Events

```python
from llmtrace import event

@trace(name="workflow")
def run():
    event(name="started")

    # Processing...
    event(name="checkpoint", metadata={"step": 1})

    # More processing...
    event(name="completed", metadata={"success": True})
```

## Input/Output Capture

### Automatic Capture

By default, function arguments and return values are captured:

```python
@trace(name="agent")
def run(prompt: str, config: dict):  # Captured as input
    return result  # Captured as output
```

### Disable Capture

For sensitive data:

```python
@trace(name="agent", capture_input=False, capture_output=False)
def run(api_key: str, prompt: str):
    return result
```

### Selective Capture

```python
from llmtrace import ManualObservation

@trace(name="agent")
def run(api_key: str, prompt: str):
    # Manually capture only safe data
    with ManualObservation(name="process", observation_type="span") as obs:
        obs.set_input({"prompt": prompt})  # Exclude api_key
        result = process(api_key, prompt)
        obs.set_output({"summary": result[:100]})  # Truncated
        return result
```

## Error Handling

Errors are automatically captured:

```python
@trace(name="agent")
def run():
    # If this raises, the error is captured in the trace
    response = call_llm()
    return response
```

### Manual Error Recording

```python
from llmtrace import trace

with trace(name="agent") as t:
    try:
        result = risky_operation()
    except RecoverableError as e:
        t.add_event("error-recovered", {"error": str(e)})
        result = fallback()
    except FatalError as e:
        t.set_error(e)
        raise
```

## Async/Parallel

### Async Functions

```python
import asyncio

@trace(name="parallel-agent")
async def run_parallel():
    @generation(model="gpt-4")
    async def call_llm(prompt: str):
        response = await async_openai.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": prompt}]
        )
        return response.choices[0].message.content

    results = await asyncio.gather(
        call_llm("Task 1"),
        call_llm("Task 2"),
        call_llm("Task 3")
    )
    return results
```

### Thread Safety

The SDK is thread-safe:

```python
from concurrent.futures import ThreadPoolExecutor

@trace(name="worker")
def worker(task):
    return process(task)

with ThreadPoolExecutor(max_workers=4) as executor:
    results = list(executor.map(worker, tasks))
```

## Context Propagation

### Automatic Propagation

Traces automatically propagate through the call stack:

```python
@trace(name="parent")
def parent():
    child()  # Automatically linked to parent trace

@span(name="child")
def child():
    grandchild()  # Automatically linked

@generation(model="gpt-4")
def grandchild():
    pass
```

### Manual Propagation

For distributed systems:

```python
from llmtrace import get_current_trace_context, set_trace_context

# In the caller
context = get_current_trace_context()
send_to_worker(context)

# In the worker
@trace(name="worker")
def worker():
    set_trace_context(received_context)
    process()
```

## Querying Traces

### Search Traces

```python
from llmtrace import search_traces

traces = search_traces(
    name="customer-support",
    user_id="user_123",
    start_time=datetime.now() - timedelta(hours=24),
    tags=["production"],
    limit=100
)
```

### Get Trace by ID

```python
from llmtrace import get_trace

trace = get_trace("trace_id_123")
print(trace.observations)
```

### Get Metrics

```python
from llmtrace import get_metrics

metrics = get_metrics(
    start_time=datetime.now() - timedelta(days=7),
    group_by=["name", "model"]
)
```

## Flushing

The SDK batches traces for efficiency. Force flush when needed:

```python
from llmtrace import flush

@trace(name="important")
def run():
    result = process()
    flush()  # Ensure trace is sent immediately
    return result
```

### Shutdown

Ensure all traces are sent on exit:

```python
from llmtrace import shutdown

try:
    main()
finally:
    shutdown()  # Flush pending traces
```

Or use atexit:

```python
import atexit
from llmtrace import shutdown

atexit.register(shutdown)
```

## API Reference

### configure()

```python
def configure(
    host: str = "localhost",
    port: int = 8080,
    project_id: Optional[str] = None,
    api_key: Optional[str] = None,
    api_secret: Optional[str] = None,
    environment: str = "development",
    debug: bool = False,
    batch_size: int = 100,
    flush_interval_ms: int = 1000,
    timeout_ms: int = 5000
) -> None
```

### @trace()

```python
def trace(
    name: str,
    user_id: Optional[str] = None,
    session_id: Optional[str] = None,
    tags: Optional[List[str]] = None,
    metadata: Optional[Dict] = None,
    capture_input: bool = True,
    capture_output: bool = True
)
```

### @generation()

```python
def generation(
    model: str,
    name: Optional[str] = None,
    model_parameters: Optional[Dict] = None,
    metadata: Optional[Dict] = None,
    capture_input: bool = True,
    capture_output: bool = True
)
```

### @span()

```python
def span(
    name: str,
    metadata: Optional[Dict] = None,
    capture_input: bool = True,
    capture_output: bool = True
)
```

### event()

```python
def event(
    name: str,
    metadata: Optional[Dict] = None,
    timestamp: Optional[datetime] = None
) -> None
```

### ManualObservation

```python
class ManualObservation:
    def __init__(
        self,
        name: str,
        observation_type: Literal["generation", "span", "event"],
        model: Optional[str] = None,
        metadata: Optional[Dict] = None
    )

    def set_input(self, input: Any) -> None
    def set_output(self, output: Any) -> None
    def set_tokens(self, input_tokens: int, output_tokens: int) -> None
    def set_cost(self, cost_usd: float) -> None
    def set_error(self, error: Exception) -> None
    def add_event(self, name: str, metadata: Optional[Dict] = None) -> None
```

## Next Steps

- [OpenAI Integration](openai.md) - Auto-instrument OpenAI calls
- [Anthropic Integration](anthropic.md) - Auto-instrument Claude calls
- [LangChain Integration](langchain.md) - Trace LangChain agents
