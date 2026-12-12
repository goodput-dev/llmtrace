# LLMTrace Python Shim

Python client for LLMTrace with stepwise debugging support and auto-instrumentation for popular LLM SDKs.

## Installation

```bash
pip install -e .
```

## Auto-Instrumentation

### OpenAI

```python
import llmtrace
from llmtrace.integrations import patch_openai

llmtrace.configure(host="localhost", port=8080, debug=True)
patch_openai()

# All OpenAI calls are now automatically traced
from openai import OpenAI
client = OpenAI()
response = client.chat.completions.create(
    model="gpt-4",
    messages=[{"role": "user", "content": "Hello"}]
)
```

### Anthropic

```python
import llmtrace
from llmtrace.integrations import patch_anthropic

llmtrace.configure(host="localhost", port=8080, debug=True)
patch_anthropic()

# All Anthropic calls are now automatically traced
from anthropic import Anthropic
client = Anthropic()
response = client.messages.create(
    model="claude-3-opus-20240229",
    messages=[{"role": "user", "content": "Hello"}]
)
```

### LangChain

```python
import llmtrace
from llmtrace.integrations.langchain import LLMTraceCallbackHandler

llmtrace.configure(host="localhost", port=8080, debug=True)

# Use as a callback handler
handler = LLMTraceCallbackHandler()
chain.invoke({"input": "Hello"}, config={"callbacks": [handler]})
```

### Langfuse Drop-in Replacement

```python
# Replace this:
# from langfuse import Langfuse
# langfuse = Langfuse()

# With this:
from llmtrace.integrations import LangfuseCompat
langfuse = LangfuseCompat()

# Same API as Langfuse
trace = langfuse.trace(name="my-trace")
generation = trace.generation(
    name="llm-call",
    model="gpt-4",
    input={"prompt": "Hello"},
    output={"response": "Hi there!"}
)
```

## Manual Tracing

```python
import llmtrace

# Configure connection
llmtrace.configure(host="localhost", port=8080)

# Create a trace with context manager
with llmtrace.trace("my-pipeline") as trace_id:
    result = process_data()

# Or use decorators
@llmtrace.observation(name="process")
def process_data():
    return "result"

@llmtrace.generation(model="gpt-4")
def call_llm(prompt):
    return openai.chat.completions.create(...)
```

### Debug Mode

Enable debug mode to pause at breakpoints set in VS Code:

```python
import llmtrace

# Enable debug mode
llmtrace.configure(host="localhost", port=8080, debug=True)

@llmtrace.generation(model="gpt-4")
def my_llm_call(prompt):
    # Execution will pause here when breakpoint is set
    response = call_openai(prompt)
    return response
```

## API

### Configuration

- `llmtrace.configure(host, port, debug)` - Set collector connection

### Decorators

- `@llmtrace.observation(name, observation_type, model, metadata)` - Generic observation
- `@llmtrace.generation(name, model, metadata)` - LLM generation
- `@llmtrace.span(name, metadata)` - General span

### Context Managers

- `llmtrace.trace(name, user_id, session_id, tags, metadata)` - Create trace
- `llmtrace.ManualObservation(name, ...)` - Manual observation tracking
