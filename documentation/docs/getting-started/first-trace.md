# Your First Trace

This guide walks you through creating your first trace and understanding its structure.

## What is a Trace?

A **trace** represents a complete execution of your LLM application, from the initial request to the final response. Think of it as a detailed log of everything that happened during a single run.

Each trace contains:

- **Metadata** - Name, environment, user ID, tags
- **Observations** - Individual steps within the trace
- **Timing** - Start time, duration, latency breakdown
- **Metrics** - Token counts, costs, error rates

## Anatomy of a Trace

```
Trace: "customer-support-agent"
├── SPAN: "process-request"
│   ├── SPAN: "classify-intent"
│   │   └── GENERATION: "gpt-4" (classify)
│   ├── SPAN: "retrieve-context"
│   │   └── EVENT: "database-query"
│   └── GENERATION: "gpt-4" (respond)
└── EVENT: "response-sent"
```

### Observation Types

| Type | Purpose | Example |
|------|---------|---------|
| **SPAN** | Group related operations | "process-payment", "fetch-user-data" |
| **GENERATION** | LLM API calls | GPT-4 chat completion, Claude response |
| **EVENT** | Point-in-time occurrences | "user-clicked", "cache-hit" |

## Creating Your First Trace

### Python Example

```python
from llmtrace import trace, generation, span, event
import openai

@trace(name="customer-support", metadata={"version": "1.0"})
def handle_support_ticket(ticket_id: str, user_query: str):
    """Handle a customer support ticket with AI assistance."""

    # Span for the classification step
    @span(name="classify-intent")
    def classify():
        @generation(model="gpt-4", name="intent-classifier")
        def call_classifier(query: str):
            response = openai.chat.completions.create(
                model="gpt-4",
                messages=[
                    {"role": "system", "content": "Classify the user intent."},
                    {"role": "user", "content": query}
                ]
            )
            return response.choices[0].message.content

        return call_classifier(user_query)

    intent = classify()

    # Log an event
    event(name="intent-classified", metadata={"intent": intent})

    # Span for response generation
    @span(name="generate-response")
    def respond():
        @generation(model="gpt-4", name="response-generator")
        def generate(query: str, intent: str):
            response = openai.chat.completions.create(
                model="gpt-4",
                messages=[
                    {"role": "system", "content": f"User intent: {intent}"},
                    {"role": "user", "content": query}
                ]
            )
            return response.choices[0].message.content

        return generate(user_query, intent)

    return respond()

# Run it
result = handle_support_ticket("TICKET-123", "How do I reset my password?")
```

### TypeScript Example

```typescript
import OpenAI from 'openai';
import { trace, span, generation, event } from '@llmtrace/client';

const openai = new OpenAI();

async function handleSupportTicket(ticketId: string, userQuery: string) {
  return await trace({
    name: 'customer-support',
    metadata: { version: '1.0' }
  }, async () => {

    // Classify intent
    const intent = await span({ name: 'classify-intent' }, async () => {
      return await generation({
        name: 'intent-classifier',
        model: 'gpt-4'
      }, async () => {
        const response = await openai.chat.completions.create({
          model: 'gpt-4',
          messages: [
            { role: 'system', content: 'Classify the user intent.' },
            { role: 'user', content: userQuery }
          ]
        });
        return response.choices[0].message.content;
      });
    });

    // Log event
    event({ name: 'intent-classified', metadata: { intent } });

    // Generate response
    return await span({ name: 'generate-response' }, async () => {
      return await generation({
        name: 'response-generator',
        model: 'gpt-4'
      }, async () => {
        const response = await openai.chat.completions.create({
          model: 'gpt-4',
          messages: [
            { role: 'system', content: `User intent: ${intent}` },
            { role: 'user', content: userQuery }
          ]
        });
        return response.choices[0].message.content;
      });
    });
  });
}

// Run it
const result = await handleSupportTicket('TICKET-123', 'How do I reset my password?');
```

## Viewing Your Trace

Open [http://localhost:8080](http://localhost:8080) and navigate to **Traces**.

### Trace List View

You'll see your trace in the list with:

- **Name** - "customer-support"
- **Timestamp** - When it ran
- **Duration** - Total execution time
- **Status** - Success or error indicator

### Trace Detail View

Click on a trace to see:

1. **Overview Panel**
   - Total duration
   - Token count
   - Estimated cost
   - Tags and metadata

2. **Observation Tree**
   - Hierarchical view of all observations
   - Expand to see inputs/outputs
   - Click to view details

3. **Timeline View**
   - Waterfall visualization
   - See parallel vs sequential operations
   - Identify bottlenecks

## Adding Context

### Tags

Tags help you filter and search traces:

```python
@trace(name="agent", tags=["production", "high-priority", "customer:acme"])
def run_agent():
    pass
```

### User ID

Track traces per user:

```python
@trace(name="agent", user_id="user_123")
def run_agent():
    pass
```

### Session ID

Group related traces:

```python
@trace(name="agent", session_id="session_abc")
def run_agent():
    pass
```

### Environment

Separate dev/staging/production:

```python
from llmtrace import configure

configure(environment="production")  # Applies to all traces
```

## Capturing Inputs and Outputs

### Automatic Capture

The `@generation` decorator automatically captures LLM inputs and outputs:

```python
@generation(model="gpt-4")
def call_llm(prompt: str):
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": prompt}]
    )
    return response  # Automatically captured
```

### Manual Capture

For spans, you can manually set inputs/outputs:

```python
from llmtrace import ManualObservation

with ManualObservation(name="process-data", observation_type="span") as obs:
    obs.set_input({"data_size": len(data), "format": "json"})
    result = process(data)
    obs.set_output({"processed_count": len(result)})
```

## Error Handling

Errors are automatically captured:

```python
@trace(name="agent")
def run_agent():
    @generation(model="gpt-4")
    def call_llm():
        # If this raises an exception, it's captured in the trace
        response = openai.chat.completions.create(...)
        return response

    try:
        return call_llm()
    except Exception as e:
        # Error is recorded in the trace
        raise
```

The trace will show:

- Error message
- Stack trace
- Which observation failed
- Time of failure

## Best Practices

1. **Name traces descriptively** - Use action-oriented names like "generate-report" not "main"

2. **Use hierarchical spans** - Group related operations for easier debugging

3. **Add meaningful metadata** - Include version, feature flags, experiment IDs

4. **Tag strategically** - Use consistent tag formats for filtering

5. **Capture context early** - Set user_id, session_id at trace creation

## Next Steps

- [Cost Tracking](../guides/cost-tracking.md) - Track LLM costs automatically
- [Live Debugging](../guides/live-debugging.md) - Debug with breakpoints
- [Python SDK Reference](../sdk/python.md) - Full API documentation
