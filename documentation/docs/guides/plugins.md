# Custom Plugins

Extend LLMTrace with custom plugins written in Rhai scripting language.

## Overview

Plugins allow you to:

- **Transform Data** - Modify traces before storage
- **Add Metadata** - Enrich traces with custom data
- **Filter Traces** - Conditionally drop or modify traces
- **Custom Metrics** - Calculate custom metrics
- **Integrations** - Connect to external systems

## Quick Start

### Create Plugin

Create `plugins/my-plugin.rhai`:

```rhai
// Plugin metadata
fn name() { "my-plugin" }
fn version() { "1.0.0" }

// Called for each trace
fn on_trace(trace) {
    // Add custom metadata
    trace.metadata["processed_by"] = "my-plugin";

    // Return modified trace
    trace
}
```

### Enable Plugin

```bash
# Via CLI
llmtrace local --plugins-dir ./plugins

# Via config
llmtrace cloud --config config.toml
```

```toml
# config.toml
[plugins]
directory = "./plugins"
enabled = ["my-plugin"]
```

## Plugin Lifecycle

```
Trace Created
    ↓
on_trace_start(trace)    # Before processing
    ↓
[Observations collected]
    ↓
on_trace_end(trace)      # After observations
    ↓
on_before_store(trace)   # Before storage
    ↓
[Stored]
    ↓
on_after_store(trace)    # After storage
```

## Plugin Functions

### on_trace

Called for each trace:

```rhai
fn on_trace(trace) {
    // Access trace properties
    let name = trace.name;
    let id = trace.id;
    let env = trace.environment;

    // Modify trace
    trace.tags.push("processed");

    // Must return trace (or null to drop)
    trace
}
```

### on_observation

Called for each observation:

```rhai
fn on_observation(obs, trace) {
    // Access observation properties
    let type = obs.observation_type;
    let model = obs.model;
    let tokens = obs.total_tokens;

    // Modify observation
    if type == "GENERATION" {
        obs.metadata["token_density"] = tokens / obs.duration_ms;
    }

    obs
}
```

### on_generation

Called only for generation observations:

```rhai
fn on_generation(gen, trace) {
    // Calculate custom metrics
    let cost_per_token = gen.cost_usd / gen.total_tokens;
    gen.metadata["cost_per_token"] = cost_per_token;

    // Add warnings
    if gen.total_tokens > 10000 {
        gen.metadata["warning"] = "high_token_usage";
    }

    gen
}
```

## Use Cases

### PII Redaction

```rhai
fn name() { "pii-redactor" }

fn on_trace(trace) {
    // Redact email addresses
    trace.input = redact_emails(trace.input);
    trace.output = redact_emails(trace.output);
    trace
}

fn redact_emails(text) {
    // Simple regex replacement
    text.replace_regex(
        r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
        "[EMAIL REDACTED]"
    )
}
```

### Cost Alerting

```rhai
fn name() { "cost-alerter" }

fn on_trace(trace) {
    let cost = calculate_trace_cost(trace);

    if cost > 1.0 {
        // Send alert
        http_post(
            "https://hooks.slack.com/...",
            #{
                "text": `High cost trace: ${trace.name} - $${cost}`
            }
        );
    }

    trace
}

fn calculate_trace_cost(trace) {
    let total = 0.0;
    for obs in trace.observations {
        if obs.cost_usd != () {
            total += obs.cost_usd;
        }
    }
    total
}
```

### Custom Tagging

```rhai
fn name() { "auto-tagger" }

fn on_trace(trace) {
    // Tag by environment
    trace.tags.push(`env:${trace.environment}`);

    // Tag by model
    for obs in trace.observations {
        if obs.model != () {
            trace.tags.push(`model:${obs.model}`);
        }
    }

    // Tag by user segment
    if trace.user_id != () {
        let segment = get_user_segment(trace.user_id);
        trace.tags.push(`segment:${segment}`);
    }

    trace
}
```

### Sampling

```rhai
fn name() { "sampler" }

fn on_trace(trace) {
    // Sample 10% of non-error traces
    if !trace.has_error {
        if random() > 0.1 {
            return ();  // Drop trace
        }
    }

    trace
}
```

### Metrics Export

```rhai
fn name() { "prometheus-exporter" }

fn on_after_store(trace) {
    // Export to Prometheus
    let labels = #{
        "trace_name": trace.name,
        "environment": trace.environment
    };

    prometheus_gauge("llmtrace_duration_seconds", trace.duration_ms / 1000, labels);
    prometheus_counter("llmtrace_traces_total", 1, labels);
    prometheus_histogram("llmtrace_tokens", trace.total_tokens, labels);
}
```

## Built-in Functions

### String Operations

```rhai
let s = "Hello World";
s.len()              // 11
s.to_lower()         // "hello world"
s.to_upper()         // "HELLO WORLD"
s.contains("World")  // true
s.replace("World", "Rhai")  // "Hello Rhai"
s.split(" ")         // ["Hello", "World"]
s.trim()             // Remove whitespace
```

### Array Operations

```rhai
let arr = [1, 2, 3];
arr.push(4)          // [1, 2, 3, 4]
arr.pop()            // 4
arr.len()            // 3
arr.filter(|x| x > 1)  // [2, 3]
arr.map(|x| x * 2)   // [2, 4, 6]
arr.reduce(|a, b| a + b, 0)  // 6
```

### Map Operations

```rhai
let map = #{};
map["key"] = "value";
map.keys()           // ["key"]
map.values()         // ["value"]
map.contains("key")  // true
```

### HTTP Requests

```rhai
// GET request
let response = http_get("https://api.example.com/data");

// POST request
let response = http_post(
    "https://api.example.com/data",
    #{ "key": "value" }
);

// With headers
let response = http_request(
    "POST",
    "https://api.example.com/data",
    #{ "key": "value" },
    #{ "Authorization": "Bearer token" }
);
```

### Logging

```rhai
log_debug("Debug message");
log_info("Info message");
log_warn("Warning message");
log_error("Error message");
```

### JSON

```rhai
// Parse JSON
let data = json_parse('{"key": "value"}');

// Stringify
let json = json_stringify(#{ "key": "value" });
```

## Plugin Configuration

Plugins can accept configuration:

```rhai
fn name() { "configurable-plugin" }

fn init(config) {
    // Store config for later use
    GLOBAL_CONFIG = config;
}

fn on_trace(trace) {
    if GLOBAL_CONFIG.enable_feature {
        // Do something
    }
    trace
}
```

```toml
# config.toml
[plugins.configurable-plugin]
enable_feature = true
threshold = 100
```

## Error Handling

```rhai
fn on_trace(trace) {
    try {
        // Risky operation
        let result = external_api_call(trace);
        trace.metadata["result"] = result;
    } catch (err) {
        log_error(`Plugin error: ${err}`);
        // Continue without modification
    }

    trace
}
```

## Testing Plugins

### Unit Test

```rhai
// test_my_plugin.rhai
import "my-plugin" as plugin;

// Test trace
let test_trace = #{
    "id": "test-123",
    "name": "test-trace",
    "tags": [],
    "metadata": #{}
};

let result = plugin::on_trace(test_trace);

assert(result.tags.contains("processed"));
assert(result.metadata["processed_by"] == "my-plugin");
```

### Run Tests

```bash
llmtrace plugin test ./plugins
```

## Hot Reload

Plugins are hot-reloaded when files change:

```bash
# Start with hot reload
llmtrace local --plugins-dir ./plugins --watch

# Modify plugin
vim plugins/my-plugin.rhai

# Changes take effect immediately
```

## Performance

### Best Practices

1. **Avoid blocking operations** in `on_trace`
2. **Use async for HTTP calls** when possible
3. **Cache expensive computations**
4. **Filter early** to skip unnecessary processing

### Performance Metrics

```bash
llmtrace plugin stats

# Output:
# Plugin           | Calls  | Avg Time | Errors
# my-plugin        | 10,234 | 0.5ms    | 0
# pii-redactor     | 10,234 | 2.1ms    | 3
# cost-alerter     | 10,234 | 15ms     | 12
```

## Plugin Registry

### Share Plugins

```bash
# Publish to registry
llmtrace plugin publish ./my-plugin

# Install from registry
llmtrace plugin install pii-redactor

# List available
llmtrace plugin search
```

### Official Plugins

| Plugin | Description |
|--------|-------------|
| `pii-redactor` | Redact PII from traces |
| `cost-alerter` | Alert on high-cost traces |
| `prometheus-exporter` | Export metrics to Prometheus |
| `datadog-integration` | Send traces to Datadog |
| `slack-notifier` | Send notifications to Slack |

## Next Steps

- [REST API](../api/rest.md) - Extend with custom endpoints
- [WebSocket API](../api/websocket.md) - Real-time integrations
- [Self-Hosted](../deployment/self-hosted.md) - Deploy with plugins
