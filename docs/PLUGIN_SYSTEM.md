# LLMTrace Plugin System

## Overview

LLMTrace includes a powerful plugin system built on [Rhai](https://rhai.rs/), a lightweight embedded scripting language for Rust. This allows users to extend LLMTrace with custom functionality without modifying the core codebase.

## Why Rhai?

- **Embedded**: Runs inside the Rust binary, no external runtime needed
- **Fast**: Compiles to bytecode, suitable for hot-path execution
- **Safe**: Sandboxed execution, can't access system resources unless explicitly allowed
- **Easy**: JavaScript-like syntax, familiar to most developers
- **Rust Integration**: Excellent interop with Rust types and functions

## Plugin Use Cases

### 1. Custom Data Transformations
Transform traces, observations, or scores before storage:
```rhai
// plugins/pii_redactor.rhai
fn transform_trace(trace) {
    // Redact email addresses from inputs
    if trace.input != () {
        trace.input = redact_emails(trace.input);
    }
    trace
}
```

### 2. Custom Scoring/Evaluation
Add custom scoring logic:
```rhai
// plugins/custom_scorer.rhai
fn score_observation(obs) {
    let score = 0.0;

    // Check latency
    if obs.latency < 1000 {
        score += 50.0;
    }

    // Check token usage
    if obs.total_usage < 2000 {
        score += 50.0;
    }

    #{
        name: "performance_score",
        value: score,
        comment: "Custom performance scoring"
    }
}
```

### 3. Compatibility Layers
Add compatibility with other observability tools:
```rhai
// plugins/langfuse_compat.rhai
// Extend Langfuse compatibility for custom fields
fn transform_langfuse_observation(obs) {
    // Map custom Langfuse fields to LLMTrace format
    if obs.contains("langfuseCustomField") {
        obs.metadata = obs.metadata || #{};
        obs.metadata.custom = obs.langfuseCustomField;
    }
    obs
}
```

### 4. Webhooks and Notifications
Send notifications based on events:
```rhai
// plugins/slack_alerts.rhai
fn on_high_latency(obs) {
    if obs.latency > 5000 {
        send_webhook(
            "https://hooks.slack.com/...",
            `High latency detected: ${obs.latency}ms`
        );
    }
}
```

### 5. Custom Exporters
Export data to external systems:
```rhai
// plugins/prometheus_exporter.rhai
fn export_metrics(trace) {
    let metrics = #{
        trace_count: 1,
        total_latency: trace.observations.fold(0, |acc, obs| acc + obs.latency),
        total_cost: trace.observations.fold(0.0, |acc, obs| acc + obs.total_cost)
    };

    push_to_prometheus(metrics);
}
```

### 6. Custom Storage Backends
Implement custom storage logic (cloud mode):
```rhai
// plugins/redis_cache.rhai
fn cache_trace(trace) {
    // Cache frequently accessed traces in Redis
    if trace.bookmarked {
        redis_set(`trace:${trace.id}`, to_json(trace), 3600);
    }
}
```

### 7. Custom Authentication
Add custom auth methods:
```rhai
// plugins/ldap_auth.rhai
fn authenticate(api_key, project_id) {
    // Custom LDAP authentication
    ldap_verify(api_key, project_id)
}
```

### 8. Data Enrichment
Enrich traces with additional metadata:
```rhai
// plugins/geo_enrichment.rhai
fn enrich_trace(trace) {
    if trace.user_id != () {
        let user_info = lookup_user(trace.user_id);
        trace.metadata = trace.metadata || #{};
        trace.metadata.country = user_info.country;
        trace.metadata.timezone = user_info.timezone;
    }
    trace
}
```

## Plugin Architecture

### Plugin Lifecycle Hooks

Plugins can hook into various stages of the trace processing pipeline:

```rust
pub enum PluginHook {
    // Before storage
    OnTraceReceived,      // trace → modified_trace
    OnObservationReceived, // observation → modified_observation
    OnScoreReceived,      // score → modified_score

    // After storage
    OnTraceStored,        // trace → ()
    OnObservationStored,  // observation → ()

    // Queries
    OnTraceQuery,         // filters → modified_filters
    OnTraceResult,        // trace → modified_trace

    // Scoring
    OnCustomScore,        // observation → score[]

    // Authentication (cloud mode)
    OnAuthenticate,       // (api_key, project_id) → bool

    // Export
    OnExport,             // trace → ()
}
```

### Plugin Structure

```
plugins/
├── manifest.toml              # Plugin registry
├── core/                      # Built-in plugins
│   ├── pii_redactor.rhai
│   ├── cost_calculator.rhai
│   └── token_counter.rhai
├── compatibility/             # Compatibility layers
│   ├── langfuse.rhai
│   └── langsmith.rhai
└── custom/                    # User plugins
    ├── my_scorer.rhai
    └── my_webhook.rhai
```

### Plugin Manifest

```toml
# plugins/manifest.toml
[plugin.pii_redactor]
path = "core/pii_redactor.rhai"
hooks = ["OnTraceReceived", "OnObservationReceived"]
enabled = true
priority = 10  # Higher priority runs first

[plugin.custom_scorer]
path = "custom/my_scorer.rhai"
hooks = ["OnObservationStored"]
enabled = true
priority = 50

[plugin.slack_alerts]
path = "custom/slack_alerts.rhai"
hooks = ["OnObservationStored"]
enabled = true
priority = 100
config = { webhook_url = "https://hooks.slack.com/..." }
```

## Plugin API

### Available Functions

Plugins have access to a sandboxed API:

#### Data Access
```rhai
// Get trace by ID
let trace = get_trace("trace-123");

// Get observations for a trace
let observations = get_observations("trace-123");

// Store custom metadata
set_metadata("trace-123", "custom_field", "value");
```

#### HTTP Requests
```rhai
// Make HTTP request
let response = http_post(
    "https://api.example.com/webhook",
    #{
        content_type: "application/json",
        body: to_json(data)
    }
);
```

#### Logging
```rhai
// Log messages
log_info("Processing trace...");
log_warn("High latency detected");
log_error("Failed to send webhook");
```

#### Utilities
```rhai
// JSON operations
let json_str = to_json(object);
let obj = from_json(json_str);

// String operations
let redacted = redact_emails(text);
let masked = mask_pii(text);

// Time operations
let now = timestamp();
let duration = elapsed_since(start_time);
```

#### Storage Access (Limited)
```rhai
// Read-only access to storage
let traces = query_traces(#{
    project_id: "project-123",
    limit: 10,
    filter: "latency > 1000"
});
```

### Plugin Context

Each plugin receives a context with useful information:

```rhai
// Context available to all plugins
fn on_trace_received(trace, ctx) {
    print(`Plugin: ${ctx.plugin_name}`);
    print(`Mode: ${ctx.mode}`);          // "local", "agent", "cloud"
    print(`Project: ${ctx.project_id}`);  // Cloud mode only
    print(`Config: ${ctx.config}`);       // Plugin config from manifest

    trace
}
```

## Plugin Implementation in Rust

### Core Plugin Engine

```rust
// src/plugins/mod.rs
use rhai::{Engine, AST, Dynamic, Scope};
use std::collections::HashMap;

pub struct PluginEngine {
    engine: Engine,
    plugins: HashMap<String, Plugin>,
}

pub struct Plugin {
    name: String,
    ast: AST,
    hooks: Vec<PluginHook>,
    enabled: bool,
    priority: i32,
    config: HashMap<String, Dynamic>,
}

impl PluginEngine {
    pub fn new() -> Self {
        let mut engine = Engine::new();

        // Register API functions
        engine.register_fn("log_info", log_info);
        engine.register_fn("log_warn", log_warn);
        engine.register_fn("http_post", http_post);
        engine.register_fn("to_json", to_json);
        engine.register_fn("from_json", from_json);
        // ... more API functions

        Self {
            engine,
            plugins: HashMap::new(),
        }
    }

    pub fn load_plugin(&mut self, manifest: PluginManifest) -> Result<(), Error> {
        let script = std::fs::read_to_string(&manifest.path)?;
        let ast = self.engine.compile(&script)?;

        self.plugins.insert(manifest.name.clone(), Plugin {
            name: manifest.name,
            ast,
            hooks: manifest.hooks,
            enabled: manifest.enabled,
            priority: manifest.priority,
            config: manifest.config,
        });

        Ok(())
    }

    pub fn execute_hook(&self, hook: PluginHook, data: Dynamic) -> Result<Dynamic, Error> {
        let mut plugins: Vec<_> = self.plugins.values()
            .filter(|p| p.enabled && p.hooks.contains(&hook))
            .collect();

        // Sort by priority
        plugins.sort_by_key(|p| p.priority);

        let mut result = data;
        for plugin in plugins {
            let mut scope = Scope::new();
            scope.push("data", result);
            scope.push("ctx", self.create_context(&plugin));

            result = self.engine.call_fn(&mut scope, &plugin.ast, hook.function_name(), (result,))?;
        }

        Ok(result)
    }
}
```

### Usage in Collector

```rust
// src/collector/processor.rs
impl Collector {
    async fn process_trace(&self, mut trace: Trace) -> Result<(), Error> {
        // Execute plugin hook before storage
        if let Some(plugin_engine) = &self.plugin_engine {
            trace = plugin_engine.execute_hook(
                PluginHook::OnTraceReceived,
                Dynamic::from(trace)
            )?.cast::<Trace>();
        }

        // Store trace
        self.storage.store_trace(&trace).await?;

        // Execute plugin hook after storage
        if let Some(plugin_engine) = &self.plugin_engine {
            plugin_engine.execute_hook(
                PluginHook::OnTraceStored,
                Dynamic::from(trace)
            )?;
        }

        Ok(())
    }
}
```

## Configuration

### Enabling Plugins

```bash
# Local mode with plugins
llmtrace local \
  --storage /tmp/llmtrace.db \
  --listen ipc:///tmp/llmtrace.ipc \
  --plugins-dir ./plugins \
  --plugins-manifest ./plugins/manifest.toml

# Cloud mode with plugins
llmtrace cloud \
  --storage clickhouse://... \
  --listen tcp://0.0.0.0:9001 \
  --plugins-dir ./plugins \
  --plugins-manifest ./plugins/manifest.toml
```

### Runtime Plugin Management

Plugins can be enabled/disabled at runtime via API:

```bash
# Enable a plugin
curl -X POST http://localhost:8080/api/plugins/my_scorer/enable

# Disable a plugin
curl -X POST http://localhost:8080/api/plugins/my_scorer/disable

# Reload plugins
curl -X POST http://localhost:8080/api/plugins/reload
```

## Security Considerations

1. **Sandboxing**: Rhai runs in a sandbox with no file system or network access by default
2. **API Whitelist**: Only explicitly registered functions are available
3. **Resource Limits**:
   - Max execution time per plugin
   - Max memory usage
   - Max iterations in loops
4. **Plugin Validation**: Plugins are validated before loading
5. **Signed Plugins**: Optional signature verification for trusted plugins

## Example Plugin: Cost Optimizer

```rhai
// plugins/cost_optimizer.rhai
// Suggests optimizations based on usage patterns

fn on_observation_stored(obs, ctx) {
    if obs.total_cost > 0.1 {
        // High cost observation
        let suggestions = [];

        if obs.model == "gpt-4" {
            suggestions.push("Consider using gpt-3.5-turbo for this task");
        }

        if obs.input_usage > 3000 {
            suggestions.push("Input is large, consider summarization");
        }

        if suggestions.len() > 0 {
            log_info(`Cost optimization suggestions for ${obs.id}:`);
            for suggestion in suggestions {
                log_info(`  - ${suggestion}`);
            }

            // Store suggestions as metadata
            set_metadata(obs.trace_id, "cost_suggestions", suggestions);
        }
    }
}
```

## Roadmap Integration

Plugin system will be implemented in phases:

### Phase 3.5: Core Plugin System (After Agent Mode)
- Basic Rhai integration
- Plugin loading and manifest
- Core hooks (OnTraceReceived, OnObservationReceived)
- Built-in plugins (PII redactor, cost calculator)
- Plugin API (logging, JSON, HTTP)

### Phase 4.5: Advanced Plugin Features (After Cloud Mode)
- Additional hooks (OnAuthenticate, OnExport)
- Plugin marketplace/registry
- Hot reloading
- Plugin metrics and monitoring
- Signed plugins

### Phase 5: Plugin Ecosystem
- Community plugin repository
- Plugin development toolkit
- Plugin testing framework
- Documentation and examples
