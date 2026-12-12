# Quick Start

Get LLMTrace running and trace your first LLM call in under 5 minutes.

## Prerequisites

- Python 3.8+ or Node.js 18+
- An LLM API key (OpenAI, Anthropic, etc.)

## Step 1: Start the Collector

Choose your preferred method:

=== "Binary"

    ```bash
    # Download the latest release
    curl -fsSL https://get.llmtrace.io | sh

    # Start local mode with UI
    llmtrace local --ui-port 8080
    ```

=== "Docker"

    ```bash
    docker run -d \
      --name llmtrace \
      -p 8080:8080 \
      -p 9001:9001 \
      -v llmtrace-data:/data \
      ghcr.io/llmtrace/llmtrace:latest local
    ```

=== "From Source"

    ```bash
    # Clone and build
    git clone https://github.com/llmtrace/llmtrace.git
    cd llmtrace
    cargo build --release

    # Run
    ./target/release/llmtrace local --ui-port 8080
    ```

You should see:

```
🚀 Starting LLMTrace in Local Mode
   Storage: /tmp/llmtrace.db
   Listen:  ipc:///tmp/llmtrace.ipc
   UI:      http://localhost:8080

✓ Collector started
✓ UI server started

✨ LLMTrace is ready!
   Press Ctrl+C to stop
```

## Step 2: Install the SDK

=== "Python"

    ```bash
    pip install llmtrace
    ```

=== "TypeScript/Node.js"

    ```bash
    npm install @llmtrace/client
    ```

## Step 3: Instrument Your Code

=== "Python (Decorator)"

    ```python
    import openai
    from llmtrace import trace, generation, configure

    # Configure connection (optional - defaults to localhost)
    configure(host="localhost", port=8080)

    @trace(name="customer-support-agent")
    def handle_customer_query(query: str):
        """Handle a customer support query."""

        @generation(model="gpt-4")
        def get_response(prompt: str):
            response = openai.chat.completions.create(
                model="gpt-4",
                messages=[
                    {"role": "system", "content": "You are a helpful assistant."},
                    {"role": "user", "content": prompt}
                ]
            )
            return response.choices[0].message.content

        return get_response(query)

    # Run it
    result = handle_customer_query("How do I reset my password?")
    print(result)
    ```

=== "Python (Context Manager)"

    ```python
    import openai
    from llmtrace import trace, ManualObservation

    with trace(name="data-analysis"):
        # Track a span
        with ManualObservation(name="fetch-data", observation_type="span") as obs:
            obs.set_input({"query": "SELECT * FROM users"})
            data = fetch_from_database()
            obs.set_output({"rows": len(data)})

        # Track a generation
        with ManualObservation(name="analyze", observation_type="generation", model="gpt-4") as obs:
            obs.set_input({"data_summary": summarize(data)})
            analysis = openai.chat.completions.create(
                model="gpt-4",
                messages=[{"role": "user", "content": f"Analyze: {data}"}]
            )
            obs.set_output(analysis.choices[0].message.content)
    ```

=== "TypeScript"

    ```typescript
    import OpenAI from 'openai';
    import { LLMTraceClient, trace, generation } from '@llmtrace/client';

    const client = new LLMTraceClient({
      baseUrl: 'http://localhost:8080'
    });

    const openai = new OpenAI();

    async function handleQuery(query: string) {
      return await trace({ name: 'customer-support' }, async (t) => {
        const response = await generation(
          { name: 'get-response', model: 'gpt-4' },
          async () => {
            return await openai.chat.completions.create({
              model: 'gpt-4',
              messages: [{ role: 'user', content: query }]
            });
          }
        );

        return response.choices[0].message.content;
      });
    }

    // Run it
    const result = await handleQuery("How do I reset my password?");
    console.log(result);
    ```

## Step 4: View Your Traces

Open [http://localhost:8080](http://localhost:8080) in your browser.

You'll see:

1. **Dashboard** - Overview of traces, latency, and costs
2. **Trace List** - All traces with search and filters
3. **Trace Detail** - Observation tree, inputs/outputs, timing

![LLMTrace Dashboard](../assets/dashboard-preview.png)

## What's Next?

- [Your First Trace](first-trace.md) - Deep dive into trace structure
- [Python SDK](../sdk/python.md) - Full Python SDK reference
- [Cost Tracking](../guides/cost-tracking.md) - Track LLM costs automatically
- [Live Debugging](../guides/live-debugging.md) - Debug with breakpoints

## Troubleshooting

### Connection refused

Make sure the collector is running:

```bash
# Check if port is in use
lsof -i :8080

# Check collector logs
llmtrace local --ui-port 8080 2>&1 | tee llmtrace.log
```

### No traces appearing

1. Check your SDK configuration points to the correct host/port
2. Verify the trace decorator/context manager is being executed
3. Check for errors in your application logs

### High latency

LLMTrace adds minimal overhead (~1ms), but if you're seeing high latency:

1. Use IPC mode for local development (default)
2. Enable batching for production workloads
3. Check network connectivity to the collector

Need help? Join our [Discord](https://discord.gg/llmtrace) or open a [GitHub issue](https://github.com/llmtrace/llmtrace/issues).
