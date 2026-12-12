# OpenAI Integration

Automatically instrument all OpenAI API calls with zero code changes.

## Installation

=== "Python"

    ```bash
    pip install llmtrace[openai]
    ```

=== "TypeScript"

    ```bash
    npm install @llmtrace/client openai
    ```

## Quick Start

=== "Python"

    ```python
    from llmtrace.integrations.openai import instrument_openai
    import openai

    # Instrument OpenAI globally
    instrument_openai()

    # All OpenAI calls are now automatically traced
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[{"role": "user", "content": "Hello!"}]
    )
    ```

=== "TypeScript"

    ```typescript
    import { instrumentOpenAI } from '@llmtrace/client';
    import OpenAI from 'openai';

    // Instrument OpenAI
    const openai = instrumentOpenAI(new OpenAI());

    // All calls are automatically traced
    const response = await openai.chat.completions.create({
      model: 'gpt-4',
      messages: [{ role: 'user', content: 'Hello!' }]
    });
    ```

## Configuration

### Python

```python
from llmtrace.integrations.openai import instrument_openai

instrument_openai(
    capture_content=True,      # Capture message content
    capture_streaming=True,    # Capture streaming responses
    model_costs={              # Custom cost configuration
        "gpt-4": {"input": 0.03, "output": 0.06},
        "gpt-3.5-turbo": {"input": 0.001, "output": 0.002}
    }
)
```

### TypeScript

```typescript
import { instrumentOpenAI } from '@llmtrace/client';

const openai = instrumentOpenAI(new OpenAI(), {
  captureContent: true,
  captureStreaming: true,
  modelCosts: {
    'gpt-4': { input: 0.03, output: 0.06 },
    'gpt-3.5-turbo': { input: 0.001, output: 0.002 }
  }
});
```

## Captured Data

For each OpenAI call, the integration captures:

| Field | Description |
|-------|-------------|
| `model` | Model identifier (gpt-4, gpt-3.5-turbo, etc.) |
| `input` | Request messages/prompt |
| `output` | Response content |
| `input_tokens` | Prompt token count |
| `output_tokens` | Completion token count |
| `cost_usd` | Calculated cost |
| `latency_ms` | Total request time |
| `time_to_first_token_ms` | TTFT for streaming |

### Example Trace

```json
{
  "observation_type": "GENERATION",
  "name": "openai.chat.completions.create",
  "model": "gpt-4",
  "input": {
    "messages": [
      {"role": "system", "content": "You are helpful."},
      {"role": "user", "content": "Hello!"}
    ],
    "temperature": 0.7,
    "max_tokens": 500
  },
  "output": {
    "content": "Hello! How can I help you today?",
    "role": "assistant"
  },
  "input_tokens": 25,
  "output_tokens": 12,
  "total_tokens": 37,
  "cost_usd": 0.0015,
  "latency_ms": 856
}
```

## Supported APIs

### Chat Completions

```python
# Automatically traced
response = openai.chat.completions.create(
    model="gpt-4",
    messages=[{"role": "user", "content": "Hello"}]
)
```

### Completions (Legacy)

```python
# Automatically traced
response = openai.completions.create(
    model="gpt-3.5-turbo-instruct",
    prompt="Hello"
)
```

### Embeddings

```python
# Automatically traced
response = openai.embeddings.create(
    model="text-embedding-ada-002",
    input="Hello world"
)
```

### Images

```python
# Automatically traced
response = openai.images.generate(
    model="dall-e-3",
    prompt="A sunset over mountains"
)
```

## Streaming

Streaming responses are fully supported:

=== "Python"

    ```python
    from llmtrace import trace

    @trace(name="streaming-chat")
    def stream_chat(prompt: str):
        stream = openai.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": prompt}],
            stream=True
        )

        full_response = ""
        for chunk in stream:
            if chunk.choices[0].delta.content:
                content = chunk.choices[0].delta.content
                full_response += content
                print(content, end="", flush=True)

        return full_response
    ```

=== "TypeScript"

    ```typescript
    import { trace } from '@llmtrace/client';

    async function streamChat(prompt: string) {
      return await trace({ name: 'streaming-chat' }, async () => {
        const stream = await openai.chat.completions.create({
          model: 'gpt-4',
          messages: [{ role: 'user', content: prompt }],
          stream: true
        });

        let fullResponse = '';
        for await (const chunk of stream) {
          const content = chunk.choices[0]?.delta?.content || '';
          fullResponse += content;
          process.stdout.write(content);
        }

        return fullResponse;
      });
    }
    ```

The integration captures:

- Time to first token
- Total response time
- Full response content
- Token counts (when available)

## Combining with Manual Tracing

Nest OpenAI calls within your traces:

```python
from llmtrace import trace, span

@trace(name="customer-support")
def handle_query(query: str):
    @span(name="classify")
    def classify():
        # Automatically creates a generation observation
        response = openai.chat.completions.create(
            model="gpt-4",
            messages=[
                {"role": "system", "content": "Classify the intent."},
                {"role": "user", "content": query}
            ]
        )
        return response.choices[0].message.content

    @span(name="respond")
    def respond(intent: str):
        # Another generation observation
        response = openai.chat.completions.create(
            model="gpt-4",
            messages=[
                {"role": "system", "content": f"Respond as {intent} support."},
                {"role": "user", "content": query}
            ]
        )
        return response.choices[0].message.content

    intent = classify()
    return respond(intent)
```

This creates:

```
TRACE: customer-support
├── SPAN: classify
│   └── GENERATION: openai.chat.completions.create (gpt-4)
└── SPAN: respond
    └── GENERATION: openai.chat.completions.create (gpt-4)
```

## Azure OpenAI

The integration works with Azure OpenAI:

=== "Python"

    ```python
    from openai import AzureOpenAI
    from llmtrace.integrations.openai import instrument_openai

    client = AzureOpenAI(
        api_key=os.environ["AZURE_OPENAI_API_KEY"],
        api_version="2024-02-15-preview",
        azure_endpoint=os.environ["AZURE_OPENAI_ENDPOINT"]
    )

    instrument_openai(client)

    response = client.chat.completions.create(
        model="gpt-4",  # Your deployment name
        messages=[{"role": "user", "content": "Hello"}]
    )
    ```

=== "TypeScript"

    ```typescript
    import { AzureOpenAI } from 'openai';
    import { instrumentOpenAI } from '@llmtrace/client';

    const client = instrumentOpenAI(new AzureOpenAI({
      apiKey: process.env.AZURE_OPENAI_API_KEY,
      apiVersion: '2024-02-15-preview',
      endpoint: process.env.AZURE_OPENAI_ENDPOINT
    }));

    const response = await client.chat.completions.create({
      model: 'gpt-4', // Your deployment name
      messages: [{ role: 'user', content: 'Hello' }]
    });
    ```

## Function Calling

Function calls are captured with full details:

```python
response = openai.chat.completions.create(
    model="gpt-4",
    messages=[{"role": "user", "content": "What's the weather in Paris?"}],
    tools=[{
        "type": "function",
        "function": {
            "name": "get_weather",
            "parameters": {...}
        }
    }]
)
```

The trace includes:

```json
{
  "output": {
    "content": null,
    "tool_calls": [{
      "id": "call_abc123",
      "type": "function",
      "function": {
        "name": "get_weather",
        "arguments": "{\"location\": \"Paris\"}"
      }
    }]
  }
}
```

## Disabling for Specific Calls

Use the context manager to skip tracing:

```python
from llmtrace.integrations.openai import no_trace

# This call won't be traced
with no_trace():
    response = openai.chat.completions.create(
        model="gpt-4",
        messages=[...]
    )
```

## Privacy

### Disable Content Capture

For sensitive applications:

```python
instrument_openai(capture_content=False)
```

Traces will show structure but not message content:

```json
{
  "input": {
    "messages": "[3 messages]",
    "model": "gpt-4"
  },
  "output": {
    "content": "[redacted]"
  }
}
```

### Selective Redaction

```python
from llmtrace.integrations.openai import configure_redaction

configure_redaction(
    redact_patterns=[
        r'\b\d{3}-\d{2}-\d{4}\b',  # SSN
        r'\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b'  # Email
    ]
)
```

## Cost Calculation

Default costs are based on OpenAI's pricing. Override for custom rates:

```python
instrument_openai(
    model_costs={
        "gpt-4-turbo-preview": {"input": 0.01, "output": 0.03},
        "gpt-4": {"input": 0.03, "output": 0.06},
        "gpt-3.5-turbo": {"input": 0.0005, "output": 0.0015}
    }
)
```

## Troubleshooting

### Traces Not Appearing

1. Ensure `instrument_openai()` is called before any OpenAI calls
2. Verify LLMTrace collector is running
3. Check for errors in debug mode:

```python
from llmtrace import configure
configure(debug=True)
```

### Missing Token Counts

Token counts depend on the OpenAI response including usage data:

```python
# Ensure stream_options includes usage for streaming
stream = openai.chat.completions.create(
    model="gpt-4",
    messages=[...],
    stream=True,
    stream_options={"include_usage": True}
)
```

## Next Steps

- [Anthropic Integration](anthropic.md) - Trace Claude calls
- [LangChain Integration](langchain.md) - Trace LangChain agents
- [Cost Tracking](../guides/cost-tracking.md) - Detailed cost analysis
