# TypeScript SDK

The TypeScript SDK provides first-class TypeScript support for instrumenting your Node.js LLM applications.

## Installation

```bash
npm install @llmtrace/client
# or
yarn add @llmtrace/client
# or
pnpm add @llmtrace/client
```

## Quick Start

```typescript
import { LLMTraceClient, trace, generation } from '@llmtrace/client';
import OpenAI from 'openai';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080'
});

const openai = new OpenAI();

async function runAgent(prompt: string) {
  return await trace({ name: 'my-agent' }, async () => {
    const response = await generation(
      { name: 'llm-call', model: 'gpt-4' },
      async () => {
        return await openai.chat.completions.create({
          model: 'gpt-4',
          messages: [{ role: 'user', content: prompt }]
        });
      }
    );
    return response.choices[0].message.content;
  });
}

const result = await runAgent('Hello!');
```

## Configuration

### Client Initialization

```typescript
import { LLMTraceClient } from '@llmtrace/client';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080',   // Collector URL
  projectId: 'my-project',            // Project ID
  environment: 'production',          // Environment
  debug: false                        // Debug logging
});
```

### With Authentication

```typescript
const client = new LLMTraceClient({
  baseUrl: 'https://cloud.llmtrace.io',
  apiKey: 'pk_...',
  apiSecret: 'sk_...'
});
```

### Environment Variables

```bash
export LLMTRACE_BASE_URL=http://localhost:8080
export LLMTRACE_PROJECT_ID=my-project
export LLMTRACE_API_KEY=pk_...
export LLMTRACE_API_SECRET=sk_...
export LLMTRACE_ENVIRONMENT=production
```

```typescript
// Uses environment variables automatically
const client = new LLMTraceClient();
```

## Traces

### Basic Trace

```typescript
import { trace } from '@llmtrace/client';

const result = await trace({ name: 'my-workflow' }, async (t) => {
  // Your code here
  return result;
});
```

### With Options

```typescript
const result = await trace({
  name: 'customer-support',
  userId: 'user_123',
  sessionId: 'session_456',
  tags: ['production', 'priority:high'],
  metadata: { version: '2.0' }
}, async (t) => {
  return handleRequest(query);
});
```

### Setting Input/Output

```typescript
const result = await trace({ name: 'workflow' }, async (t) => {
  t.setInput({ query: 'Hello' });

  const result = await process();

  t.setOutput({ response: result });
  return result;
});
```

## Generations

### Basic Generation

```typescript
import { generation } from '@llmtrace/client';

const response = await generation(
  { name: 'llm-call', model: 'gpt-4' },
  async () => {
    return await openai.chat.completions.create({
      model: 'gpt-4',
      messages: [{ role: 'user', content: prompt }]
    });
  }
);
```

### With Options

```typescript
const response = await generation({
  name: 'classifier',
  model: 'gpt-4',
  modelParameters: {
    temperature: 0.0,
    maxTokens: 100
  },
  metadata: { promptVersion: 'v2' }
}, async (g) => {
  g.setInput({ text: inputText });

  const result = await openai.chat.completions.create({...});

  g.setOutput(result.choices[0].message.content);
  g.setTokens(result.usage.prompt_tokens, result.usage.completion_tokens);

  return result;
});
```

## Spans

### Basic Span

```typescript
import { span } from '@llmtrace/client';

const result = await span({ name: 'data-processing' }, async (s) => {
  const cleaned = await clean(data);
  const transformed = await transform(cleaned);
  return transformed;
});
```

### With Input/Output

```typescript
const result = await span({ name: 'database-query' }, async (s) => {
  s.setInput({ query: sql, params });

  const results = await database.query(sql, params);

  s.setOutput({ rowCount: results.length });
  return results;
});
```

### Nested Spans

```typescript
await trace({ name: 'pipeline' }, async () => {
  await span({ name: 'stage-1' }, async () => {
    await span({ name: 'substep-1a' }, async () => {
      // Nested span
    });
  });

  await span({ name: 'stage-2' }, async () => {
    // Second stage
  });
});
```

## Events

```typescript
import { event } from '@llmtrace/client';

await trace({ name: 'workflow' }, async () => {
  event({ name: 'started' });

  // Processing...
  event({ name: 'checkpoint', metadata: { step: 1 } });

  // More processing...
  event({ name: 'completed', metadata: { success: true } });
});
```

## Error Handling

Errors are automatically captured:

```typescript
await trace({ name: 'agent' }, async () => {
  // If this throws, the error is captured in the trace
  const response = await callLlm();
  return response;
});
```

### Manual Error Recording

```typescript
await trace({ name: 'agent' }, async (t) => {
  try {
    return await riskyOperation();
  } catch (e) {
    if (e instanceof RecoverableError) {
      t.addEvent('error-recovered', { error: e.message });
      return await fallback();
    }
    t.setError(e as Error);
    throw e;
  }
});
```

## Parallel Operations

```typescript
await trace({ name: 'parallel-agent' }, async () => {
  const results = await Promise.all([
    generation({ name: 'task-1', model: 'gpt-4' }, async () => {
      return await openai.chat.completions.create({...});
    }),
    generation({ name: 'task-2', model: 'gpt-4' }, async () => {
      return await openai.chat.completions.create({...});
    }),
    generation({ name: 'task-3', model: 'gpt-4' }, async () => {
      return await openai.chat.completions.create({...});
    })
  ]);

  return results;
});
```

## Context Propagation

### Automatic

Context propagates automatically through async/await:

```typescript
async function parent() {
  await trace({ name: 'parent' }, async () => {
    await child(); // Automatically linked
  });
}

async function child() {
  await span({ name: 'child' }, async () => {
    await grandchild(); // Automatically linked
  });
}
```

### Manual (Distributed Systems)

```typescript
import { getTraceContext, withTraceContext } from '@llmtrace/client';

// In the caller
const context = getTraceContext();
await sendToWorker(context);

// In the worker
await withTraceContext(receivedContext, async () => {
  await trace({ name: 'worker' }, async () => {
    // Linked to parent trace
  });
});
```

## Querying Traces

### Search

```typescript
const traces = await client.searchTraces({
  name: 'customer-support',
  userId: 'user_123',
  startTime: new Date(Date.now() - 24 * 60 * 60 * 1000),
  tags: ['production'],
  limit: 100
});
```

### Get by ID

```typescript
const trace = await client.getTrace('trace_id_123');
console.log(trace.observations);
```

### Get Metrics

```typescript
const metrics = await client.getMetrics({
  startTime: new Date(Date.now() - 7 * 24 * 60 * 60 * 1000),
  groupBy: ['name', 'model']
});
```

## Flushing

```typescript
import { flush, shutdown } from '@llmtrace/client';

// Force flush pending traces
await flush();

// On application shutdown
process.on('beforeExit', async () => {
  await shutdown();
});
```

## Types

### TraceOptions

```typescript
interface TraceOptions {
  name: string;
  userId?: string;
  sessionId?: string;
  tags?: string[];
  metadata?: Record<string, unknown>;
  captureInput?: boolean;
  captureOutput?: boolean;
}
```

### GenerationOptions

```typescript
interface GenerationOptions {
  name?: string;
  model: string;
  modelParameters?: {
    temperature?: number;
    maxTokens?: number;
    topP?: number;
    [key: string]: unknown;
  };
  metadata?: Record<string, unknown>;
  captureInput?: boolean;
  captureOutput?: boolean;
}
```

### SpanOptions

```typescript
interface SpanOptions {
  name: string;
  metadata?: Record<string, unknown>;
  captureInput?: boolean;
  captureOutput?: boolean;
}
```

### EventOptions

```typescript
interface EventOptions {
  name: string;
  metadata?: Record<string, unknown>;
  timestamp?: Date;
}
```

### TraceContext

```typescript
interface TraceContext {
  setInput(input: unknown): void;
  setOutput(output: unknown): void;
  setError(error: Error): void;
  addEvent(name: string, metadata?: Record<string, unknown>): void;
}
```

### GenerationContext

```typescript
interface GenerationContext extends TraceContext {
  setTokens(inputTokens: number, outputTokens: number): void;
  setCost(costUsd: number): void;
}
```

## Express Middleware

```typescript
import express from 'express';
import { expressMiddleware } from '@llmtrace/client';

const app = express();

app.use(expressMiddleware({
  projectId: 'my-project',
  environment: 'production'
}));

app.post('/chat', async (req, res) => {
  // Traces are automatically created for each request
  const result = await handleChat(req.body);
  res.json(result);
});
```

## Next.js Integration

```typescript
// middleware.ts
import { withLLMTrace } from '@llmtrace/client/next';

export default withLLMTrace({
  projectId: 'my-project',
  environment: process.env.NODE_ENV
});
```

```typescript
// app/api/chat/route.ts
import { trace, generation } from '@llmtrace/client';

export async function POST(req: Request) {
  return await trace({ name: 'chat-api' }, async () => {
    const { prompt } = await req.json();
    const response = await callLlm(prompt);
    return Response.json({ response });
  });
}
```

## Next Steps

- [OpenAI Integration](openai.md) - Auto-instrument OpenAI calls
- [REST API](../api/rest.md) - Direct API access
- [WebSocket API](../api/websocket.md) - Real-time streaming
