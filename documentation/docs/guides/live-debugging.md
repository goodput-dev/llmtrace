# Live Debugging

Debug your LLM applications in real-time with live tail, breakpoints, and interactive inspection.

## Live Tail

Watch traces as they happen:

### Start Live Tail

```bash
# CLI
llmtrace tail

# With filters
llmtrace tail --name "customer-support" --has-error
```

### UI

Open http://localhost:8080/live to see:

```
┌─────────────────────────────────────────────────────────┐
│  LIVE TAIL                              ● Recording     │
├─────────────────────────────────────────────────────────┤
│  10:30:45  customer-support  ✓  1.2s  $0.003           │
│  10:30:47  data-analysis     ✓  0.8s  $0.001           │
│  10:30:48  code-review       ✗  2.3s  $0.005           │
│  10:30:50  customer-support  ✓  1.5s  $0.004           │
└─────────────────────────────────────────────────────────┘
```

### Filter Live Stream

```python
from llmtrace.debug import live_tail

# Only show errors
for trace in live_tail(has_error=True):
    print(f"Error in {trace.name}: {trace.error}")

# Filter by trace name
for trace in live_tail(name="customer-support"):
    print(trace)
```

## Debug Mode

### Enable Debug Mode

```python
from llmtrace import configure

configure(
    debug=True,
    debug_level="verbose"
)
```

Output:

```
[LLMTrace] Trace started: customer-support (abc123)
[LLMTrace] ├── Span started: classify
[LLMTrace] │   └── Generation: gpt-4
[LLMTrace] │       Input: "Classify this query..."
[LLMTrace] │       Output: "BILLING"
[LLMTrace] │       Tokens: 15 in, 1 out
[LLMTrace] │       Cost: $0.0005
[LLMTrace] │       Latency: 456ms
[LLMTrace] ├── Span completed: classify (456ms)
[LLMTrace] ├── Span started: respond
[LLMTrace] │   └── Generation: gpt-4
[LLMTrace] │       ...
```

## Breakpoints

### Code Breakpoints

Pause execution at specific points:

```python
from llmtrace.debug import breakpoint

@trace(name="agent")
def run_agent(query: str):
    intent = classify(query)

    # Pause here and inspect
    breakpoint(
        name="after-classify",
        data={"intent": intent, "query": query}
    )

    response = respond(query, intent)
    return response
```

When hit, the debugger UI shows:

```
┌─────────────────────────────────────────────────────────┐
│  BREAKPOINT: after-classify                             │
├─────────────────────────────────────────────────────────┤
│  Trace: customer-support                                │
│  Location: agent.py:15                                  │
│                                                         │
│  Variables:                                             │
│  ├── intent: "BILLING"                                  │
│  └── query: "How do I update my payment..."            │
│                                                         │
│  [Continue] [Step] [Inspect] [Abort]                   │
└─────────────────────────────────────────────────────────┘
```

### Conditional Breakpoints

```python
breakpoint(
    name="check-error",
    condition=lambda: response.status != "success",
    data={"response": response}
)
```

### Remote Breakpoints

Set breakpoints from the UI without code changes:

```python
from llmtrace.debug import enable_remote_breakpoints

enable_remote_breakpoints()

# Now you can set breakpoints from the UI
# on any @trace or @span decorated function
```

## Interactive Inspection

### Trace Inspector

Click on a trace in the UI to open the inspector:

```
┌─────────────────────────────────────────────────────────┐
│  TRACE INSPECTOR: customer-support                      │
├───────────────────┬─────────────────────────────────────┤
│  Observation Tree │  Details                            │
│                   │                                     │
│  ▼ TRACE          │  Name: customer-support             │
│    ▼ classify     │  ID: abc-123-def                    │
│      ● gpt-4      │  Duration: 2.3s                     │
│    ▼ respond      │  Tokens: 456                        │
│      ● gpt-4      │  Cost: $0.0089                      │
│                   │                                     │
│                   │  Input:                             │
│                   │  {"query": "How do I..."}           │
│                   │                                     │
│                   │  Output:                            │
│                   │  {"response": "To update..."}       │
└───────────────────┴─────────────────────────────────────┘
```

### Observation Drill-Down

Click on any observation to see:

- **Input/Output** - Full content with syntax highlighting
- **Timing** - Start, end, duration, TTFT
- **Tokens** - Input, output, total counts
- **Cost** - Calculated cost
- **Model Parameters** - Temperature, max_tokens, etc.

### JSON Explorer

Expand and search through complex inputs/outputs:

```
Input {
  messages: [
    {
      role: "system",
      content: "You are a helpful assistant..."
    },
    {
      role: "user",
      content: "How do I update my payment method?"
    }
  ],
  temperature: 0.7,
  max_tokens: 500
}
```

## Timeline View

Visualize execution flow:

```
0ms         500ms        1000ms       1500ms       2000ms
├───────────┼────────────┼────────────┼────────────┤
│ classify  ████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│ 450ms
│   └ gpt-4 ░░████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░│ 420ms
│ respond   ░░░░░░░░░░████████████████████████████│ 1200ms
│   └ gpt-4 ░░░░░░░░░░░░████████████████████████░░│ 1100ms
```

Shows:
- Sequential vs parallel execution
- Where time is spent
- Latency bottlenecks

## Error Debugging

### Error Details

When a trace has an error:

```
┌─────────────────────────────────────────────────────────┐
│  ERROR in: customer-support                             │
├─────────────────────────────────────────────────────────┤
│  Type: RateLimitError                                   │
│  Message: Rate limit exceeded. Please retry after 60s   │
│                                                         │
│  Location: respond → gpt-4                              │
│                                                         │
│  Stack Trace:                                           │
│    File "agent.py", line 45, in respond                │
│      response = openai.chat.completions.create(...)     │
│    File "openai/client.py", line 123, in create        │
│      raise RateLimitError(...)                          │
│                                                         │
│  Context:                                               │
│  ├── Model: gpt-4                                       │
│  ├── Retry: 3/3                                         │
│  └── Wait: 60s                                          │
└─────────────────────────────────────────────────────────┘
```

### Error Patterns

Find common errors:

```python
from llmtrace import query_errors

errors = query_errors(
    start_time=datetime.now() - timedelta(hours=1),
    group_by="error_type"
)

for error_type, count in errors.items():
    print(f"{error_type}: {count}")
```

## Replay

### Replay Trace

Re-run a trace with the same inputs:

```python
from llmtrace.debug import replay_trace

result = replay_trace(
    trace_id="abc-123-def",
    with_breakpoints=True
)
```

### Compare Runs

```python
from llmtrace.debug import compare_traces

diff = compare_traces(
    trace_id_a="original-trace",
    trace_id_b="replayed-trace"
)

print(diff.summary())
# Shows differences in outputs, timing, costs
```

## Logging Integration

### Capture Logs

Include application logs in traces:

```python
import logging
from llmtrace.debug import LLMTraceLogHandler

# Add handler
logging.getLogger().addHandler(LLMTraceLogHandler())

@trace(name="agent")
def run_agent():
    logging.info("Starting agent")
    result = process()
    logging.info(f"Result: {result}")
    return result
```

Logs appear in trace details:

```
├── TRACE: agent
│   ├── LOG: INFO - Starting agent
│   ├── GENERATION: gpt-4
│   └── LOG: INFO - Result: success
```

## WebSocket API

### Connect to Live Stream

```typescript
const ws = new WebSocket('ws://localhost:8080/ws/live');

ws.onmessage = (event) => {
  const trace = JSON.parse(event.data);
  console.log(`New trace: ${trace.name}`);
};

// Filter
ws.send(JSON.stringify({
  type: 'subscribe',
  filters: { name: 'customer-support' }
}));
```

### Python Client

```python
from llmtrace.debug import LiveClient

client = LiveClient("ws://localhost:8080/ws/live")

@client.on_trace
def handle_trace(trace):
    if trace.has_error:
        alert(f"Error in {trace.name}")

client.connect()
```

## Best Practices

### 1. Use Descriptive Names

```python
# Good - easy to filter and find
@trace(name="customer-support-classify-intent")

# Bad - hard to distinguish
@trace(name="process")
```

### 2. Add Context

```python
@trace(
    name="agent",
    metadata={
        "version": "2.1",
        "feature_flag": "new-prompt"
    }
)
```

### 3. Strategic Breakpoints

```python
# Before external calls
breakpoint(name="pre-api-call", data={"request": request})

# After critical decisions
breakpoint(name="decision-made", data={"choice": choice})
```

### 4. Monitor in Production

```python
# Use live tail with alerts
for trace in live_tail(has_error=True):
    send_alert(trace)
```

## Next Steps

- [Evaluations](evaluations.md) - Measure output quality
- [Cost Tracking](cost-tracking.md) - Monitor costs
- [WebSocket API](../api/websocket.md) - Real-time integration
