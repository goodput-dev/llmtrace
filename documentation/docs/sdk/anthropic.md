# Anthropic Integration

Automatically instrument all Anthropic Claude API calls with zero code changes.

## Installation

=== "Python"

    ```bash
    pip install llmtrace[anthropic]
    ```

=== "TypeScript"

    ```bash
    npm install @llmtrace/client @anthropic-ai/sdk
    ```

## Quick Start

=== "Python"

    ```python
    from llmtrace.integrations.anthropic import instrument_anthropic
    import anthropic

    # Instrument Anthropic globally
    instrument_anthropic()

    # All Anthropic calls are now automatically traced
    client = anthropic.Anthropic()
    response = client.messages.create(
        model="claude-3-opus-20240229",
        max_tokens=1024,
        messages=[{"role": "user", "content": "Hello!"}]
    )
    ```

=== "TypeScript"

    ```typescript
    import { instrumentAnthropic } from '@llmtrace/client';
    import Anthropic from '@anthropic-ai/sdk';

    // Instrument Anthropic
    const anthropic = instrumentAnthropic(new Anthropic());

    // All calls are automatically traced
    const response = await anthropic.messages.create({
      model: 'claude-3-opus-20240229',
      max_tokens: 1024,
      messages: [{ role: 'user', content: 'Hello!' }]
    });
    ```

## Configuration

### Python

```python
from llmtrace.integrations.anthropic import instrument_anthropic

instrument_anthropic(
    capture_content=True,      # Capture message content
    capture_streaming=True,    # Capture streaming responses
    model_costs={              # Custom cost configuration
        "claude-3-opus-20240229": {"input": 0.015, "output": 0.075},
        "claude-3-sonnet-20240229": {"input": 0.003, "output": 0.015}
    }
)
```

### TypeScript

```typescript
import { instrumentAnthropic } from '@llmtrace/client';

const anthropic = instrumentAnthropic(new Anthropic(), {
  captureContent: true,
  captureStreaming: true,
  modelCosts: {
    'claude-3-opus-20240229': { input: 0.015, output: 0.075 },
    'claude-3-sonnet-20240229': { input: 0.003, output: 0.015 }
  }
});
```

## Captured Data

For each Anthropic call, the integration captures:

| Field | Description |
|-------|-------------|
| `model` | Model identifier (claude-3-opus, etc.) |
| `input` | Request messages |
| `output` | Response content |
| `input_tokens` | Prompt token count |
| `output_tokens` | Completion token count |
| `cost_usd` | Calculated cost |
| `latency_ms` | Total request time |
| `stop_reason` | Why generation stopped |

### Example Trace

```json
{
  "observation_type": "GENERATION",
  "name": "anthropic.messages.create",
  "model": "claude-3-opus-20240229",
  "input": {
    "messages": [
      {"role": "user", "content": "Explain quantum computing"}
    ],
    "system": "You are a helpful assistant.",
    "max_tokens": 1024
  },
  "output": {
    "content": [
      {"type": "text", "text": "Quantum computing is..."}
    ],
    "stop_reason": "end_turn"
  },
  "input_tokens": 15,
  "output_tokens": 245,
  "total_tokens": 260,
  "cost_usd": 0.0186,
  "latency_ms": 2340
}
```

## Supported APIs

### Messages

```python
# Automatically traced
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Hello"}]
)
```

### Messages with System Prompt

```python
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    system="You are a helpful coding assistant.",
    messages=[{"role": "user", "content": "Write a function"}]
)
```

### Multi-turn Conversations

```python
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    messages=[
        {"role": "user", "content": "What's Python?"},
        {"role": "assistant", "content": "Python is a programming language..."},
        {"role": "user", "content": "How do I install it?"}
    ]
)
```

## Streaming

Streaming responses are fully supported:

=== "Python"

    ```python
    from llmtrace import trace

    @trace(name="streaming-chat")
    def stream_chat(prompt: str):
        with client.messages.stream(
            model="claude-3-opus-20240229",
            max_tokens=1024,
            messages=[{"role": "user", "content": prompt}]
        ) as stream:
            for text in stream.text_stream:
                print(text, end="", flush=True)

        return stream.get_final_message()
    ```

=== "TypeScript"

    ```typescript
    import { trace } from '@llmtrace/client';

    async function streamChat(prompt: string) {
      return await trace({ name: 'streaming-chat' }, async () => {
        const stream = await anthropic.messages.stream({
          model: 'claude-3-opus-20240229',
          max_tokens: 1024,
          messages: [{ role: 'user', content: prompt }]
        });

        for await (const event of stream) {
          if (event.type === 'content_block_delta' &&
              event.delta.type === 'text_delta') {
            process.stdout.write(event.delta.text);
          }
        }

        return await stream.finalMessage();
      });
    }
    ```

## Tool Use

Tool use (function calling) is automatically captured:

```python
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    tools=[{
        "name": "get_weather",
        "description": "Get the weather for a location",
        "input_schema": {
            "type": "object",
            "properties": {
                "location": {"type": "string"}
            },
            "required": ["location"]
        }
    }],
    messages=[{"role": "user", "content": "What's the weather in Paris?"}]
)
```

The trace includes:

```json
{
  "output": {
    "content": [
      {
        "type": "tool_use",
        "id": "toolu_abc123",
        "name": "get_weather",
        "input": {"location": "Paris"}
      }
    ],
    "stop_reason": "tool_use"
  }
}
```

### Tool Results

```python
# Send tool result back
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    messages=[
        {"role": "user", "content": "What's the weather in Paris?"},
        {"role": "assistant", "content": [
            {"type": "tool_use", "id": "toolu_abc123", "name": "get_weather", "input": {"location": "Paris"}}
        ]},
        {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "toolu_abc123", "content": "72°F and sunny"}
        ]}
    ]
)
```

## Vision (Image Input)

Image inputs are captured (with optional content redaction):

```python
response = client.messages.create(
    model="claude-3-opus-20240229",
    max_tokens=1024,
    messages=[{
        "role": "user",
        "content": [
            {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "..."}},
            {"type": "text", "text": "What's in this image?"}
        ]
    }]
)
```

By default, image data is captured as metadata, not the full base64:

```json
{
  "input": {
    "messages": [{
      "role": "user",
      "content": [
        {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "[image data: 1.2MB]"}},
        {"type": "text", "text": "What's in this image?"}
      ]
    }]
  }
}
```

## Combining with Manual Tracing

```python
from llmtrace import trace, span

@trace(name="research-agent")
def research(topic: str):
    @span(name="gather-sources")
    def gather():
        # Automatically creates generation observation
        response = client.messages.create(
            model="claude-3-opus-20240229",
            max_tokens=2048,
            messages=[{"role": "user", "content": f"List sources for: {topic}"}]
        )
        return response.content[0].text

    @span(name="synthesize")
    def synthesize(sources: str):
        response = client.messages.create(
            model="claude-3-opus-20240229",
            max_tokens=4096,
            messages=[{"role": "user", "content": f"Synthesize: {sources}"}]
        )
        return response.content[0].text

    sources = gather()
    return synthesize(sources)
```

## Model Variants

All Claude 3 models are supported:

```python
# Claude 3 Opus (most capable)
client.messages.create(model="claude-3-opus-20240229", ...)

# Claude 3 Sonnet (balanced)
client.messages.create(model="claude-3-sonnet-20240229", ...)

# Claude 3 Haiku (fastest)
client.messages.create(model="claude-3-haiku-20240307", ...)

# Claude 3.5 Sonnet
client.messages.create(model="claude-3-5-sonnet-20241022", ...)
```

## Cost Calculation

Default costs are based on Anthropic's pricing:

| Model | Input (per 1K) | Output (per 1K) |
|-------|----------------|-----------------|
| claude-3-opus | $0.015 | $0.075 |
| claude-3-sonnet | $0.003 | $0.015 |
| claude-3-haiku | $0.00025 | $0.00125 |
| claude-3.5-sonnet | $0.003 | $0.015 |

Override with custom rates:

```python
instrument_anthropic(
    model_costs={
        "claude-3-opus-20240229": {"input": 0.015, "output": 0.075}
    }
)
```

## Privacy

### Disable Content Capture

```python
instrument_anthropic(capture_content=False)
```

### Selective Redaction

```python
from llmtrace.integrations.anthropic import configure_redaction

configure_redaction(
    redact_patterns=[
        r'\b\d{3}-\d{2}-\d{4}\b',  # SSN
        r'api[_-]?key[_-]?\w+'     # API keys
    ]
)
```

## Disabling for Specific Calls

```python
from llmtrace.integrations.anthropic import no_trace

with no_trace():
    # This call won't be traced
    response = client.messages.create(...)
```

## Troubleshooting

### Traces Not Appearing

1. Ensure `instrument_anthropic()` is called before creating the client
2. Verify LLMTrace collector is running
3. Enable debug mode:

```python
from llmtrace import configure
configure(debug=True)
```

### Token Counts Missing

Token counts are provided by Anthropic in the response. They should always be present for Messages API calls.

## Next Steps

- [OpenAI Integration](openai.md) - Trace OpenAI calls
- [LangChain Integration](langchain.md) - Trace LangChain agents
- [Cost Tracking](../guides/cost-tracking.md) - Detailed cost analysis
