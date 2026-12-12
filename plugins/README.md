# LLMTrace Plugins

This directory contains example Rhai plugins for extending LLMTrace functionality.

## What are Plugins?

Plugins allow you to extend LLMTrace by adding custom logic that runs at specific points in the observation/trace lifecycle. They are written in Rhai, a simple scripting language for Rust.

## Plugin Structure

Every plugin should have:

1. A `config()` function that returns plugin metadata
2. One or more hook functions that match the hooks declared in config

### Example Plugin

```rhai
// Plugin configuration
fn config() {
    #{
        name: "my_plugin",
        description: "What this plugin does",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",  // Optional: "llm", "database", "api", or () for all
        enabled: true
    }
}

// Hook function
fn on_before_observation_store(observation) {
    log("Processing observation: " + observation.id);

    // Access and modify metadata
    let metadata = observation.metadata;
    set_metadata(metadata, "my_key", "my_value");
    observation.metadata = metadata;
}
```

## Available Hooks

### Observation Hooks
- `before_observation_create` - Before an observation is created
- `after_observation_create` - After an observation is created
- `before_observation_store` - Before an observation is stored in the database
- `after_observation_store` - After an observation is stored
- `before_observation_complete` - Before an observation is completed
- `after_observation_complete` - After an observation is completed

### Trace Hooks
- `before_trace_create` - Before a trace is created
- `after_trace_create` - After a trace is created
- `before_trace_store` - Before a trace is stored in the database
- `after_trace_store` - After a trace is stored
- `before_trace_complete` - Before a trace is completed
- `after_trace_complete` - After a trace is completed

## Plugin API Functions

### Metadata Functions
- `set_metadata(data, key, value)` - Set a metadata key
- `get_metadata(data, key)` - Get a metadata value
- `has_metadata(data, key)` - Check if metadata key exists
- `remove_metadata(data, key)` - Remove a metadata key

### Logging Functions
- `log(message)` - Log an info message
- `warn(message)` - Log a warning message
- `error(message)` - Log an error message

### Utility Functions
- `parse_json(json_str)` - Parse JSON string to object
- `to_json(value)` - Convert value to JSON string
- `count_tokens(text)` - Count tokens in text (simple word count)
- `extract_pattern(text, pattern)` - Extract pattern from text
- `duration_ms(start_time, end_time)` - Calculate duration in milliseconds

## Example Plugins

### 1. Token Counter (`token_counter.rhai`)
Counts tokens in LLM input/output and adds metadata:
- `input_tokens` - Number of input tokens
- `output_tokens` - Number of output tokens
- `total_tokens` - Total tokens used

### 2. Latency Analyzer (`latency_analyzer.rhai`)
Analyzes and categorizes observation latency:
- `latency_ms` - Latency in milliseconds
- `latency_category` - excellent, good, fair, slow, very_slow, timeout_risk
- `performance_score` - Score from 0-5
- `performance_warning` - Set to true for slow requests

### 3. Cost Calculator (`cost_calculator.rhai`)
Estimates costs for LLM API calls:
- `cost_input_usd` - Cost of input tokens
- `cost_output_usd` - Cost of output tokens
- `cost_total_usd` - Total cost
- `cost_model` - Model name used for pricing
- `cost_warning` - Set to true for expensive calls (>$0.10)

### 4. Error Detector (`error_detector.rhai`)
Detects and categorizes errors:
- `has_error` - Boolean indicating if error was detected
- `error_type` - timeout, rate_limit, auth_error, not_found, server_error, etc.
- `error_severity` - low, medium, high

## Loading Plugins

Plugins are loaded from this directory when LLMTrace starts in local mode:

```bash
llmtrace local --plugins ./plugins
```

Or specify a specific plugin:

```bash
llmtrace local --plugin ./plugins/token_counter.rhai
```

## Writing Custom Plugins

1. Create a new `.rhai` file in this directory
2. Define a `config()` function with your plugin metadata
3. Define hook functions matching your hooks (e.g., `on_before_observation_store`)
4. Use the Plugin API to access and modify data
5. Test your plugin by loading it with LLMTrace

## Best Practices

1. **Keep plugins focused** - Each plugin should do one thing well
2. **Use appropriate hooks** - Choose hooks that match your use case
3. **Handle errors gracefully** - Check if data exists before accessing it
4. **Log useful information** - Help with debugging by logging key events
5. **Don't block** - Plugins should execute quickly to avoid slowing down tracing
6. **Document metadata** - Comment what metadata keys your plugin adds
