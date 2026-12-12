# Langfuse Data Model Integration

This document explains how we've incorporated Langfuse data structures into the LLMTrace Rust core implementation.

## Overview

We've analyzed the Langfuse codebase and incorporated its data models into our Rust implementation to ensure compatibility and data consistency between local and remote modes. This allows for a unified UI experience regardless of the deployment mode.

## Key Data Models

### 1. Trace Model

Based on Langfuse's `TraceDomain`, our `Trace` model includes:

- **Core Identifiers**: `id`, `project_id`
- **Metadata**: `name`, `environment`, `tags`, `version`, `release`
- **User Context**: `user_id`, `session_id`
- **Data Fields**: `input`, `output`, `metadata`
- **State Management**: `bookmarked`, `public`
- **Timestamps**: `timestamp`, `created_at`, `updated_at`

### 2. Observation Model

Based on Langfuse's `ObservationSchema`, our `Observation` model includes:

- **Core Identifiers**: `id`, `trace_id`, `project_id`, `parent_observation_id`
- **Type System**: `observation_type` (SPAN, EVENT, GENERATION, AGENT, TOOL, CHAIN, RETRIEVER, EVALUATOR, EMBEDDING, GUARDRAIL)
- **Metadata**: `name`, `environment`, `version`, `metadata`
- **State Management**: `level` (DEBUG, DEFAULT, WARNING, ERROR), `status_message`
- **Timing**: `start_time`, `end_time`, `completion_start_time`, `latency`, `time_to_first_token`
- **LLM-Specific Fields**: `model`, `internal_model_id`, `model_parameters`, `prompt_id`, `prompt_name`, `prompt_version`
- **Usage & Cost Tracking**: `usage_details`, `cost_details`, `provided_cost_details`, `input_cost`, `output_cost`, `total_cost`, `input_usage`, `output_usage`, `total_usage`
- **Timestamps**: `created_at`, `updated_at`

### 3. Score Model

Based on Langfuse's `ScoreSchema`, our `Score` model includes:

- **Core Identifiers**: `id`, `project_id`, `trace_id`, `observation_id`
- **Metadata**: `name`, `environment`, `metadata`
- **Value System**: `value` (numeric), `string_value` (categorical/boolean), `data_type` (CATEGORICAL, NUMERIC, BOOLEAN)
- **Source Tracking**: `source` (ANNOTATION, API, EVAL), `author_user_id`
- **Context**: `session_id`, `dataset_run_id`, `config_id`, `queue_id`
- **Documentation**: `comment`
- **Timestamps**: `timestamp`, `created_at`, `updated_at`

### 4. Session Model

Based on Langfuse's `TraceSession`, our `Session` model includes:

- **Core Identifiers**: `id`, `project_id`
- **State Management**: `bookmarked`, `public`, `environment`
- **Timestamps**: `created_at`, `updated_at`

## Key Features Implemented

### 1. Generation-Like Observation Types

We've implemented the `is_generation_like()` method on `ObservationType` to identify observation types that could include LLM calls:

- GENERATION
- AGENT
- TOOL
- CHAIN
- RETRIEVER
- EVALUATOR
- EMBEDDING
- GUARDRAIL

This allows for consistent handling of LLM-specific fields across these observation types.

### 2. Comprehensive Metadata Support

All models support rich metadata through `HashMap<String, Option<JsonValue>>`, allowing for flexible storage of key-value pairs with JSON values.

### 3. Usage and Cost Tracking

Observations include comprehensive usage and cost tracking fields, supporting both user-provided and calculated values:

- `usage_details`: Detailed token usage breakdown
- `cost_details`: Detailed cost breakdown
- `provided_cost_details`: User-provided cost details
- Aggregated fields: `input_cost`, `output_cost`, `total_cost`, `input_usage`, `output_usage`, `total_usage`

### 4. Flexible Timing Information

Observations include multiple timing fields to capture the full lifecycle:

- `start_time`: When the observation began
- `end_time`: When the observation completed
- `completion_start_time`: When generation began (for LLM calls)
- `latency`: Total time taken
- `time_to_first_token`: Time to first token (for LLM calls)

## Storage Implementation

Our DuckDB storage implementation includes tables that match these data models:

1. **traces**: Stores trace information
2. **observations**: Stores observation information
3. **scores**: Stores score information
4. **sessions**: Stores session information

Each table includes all relevant fields from the corresponding data models, ensuring data consistency between local and remote modes.

## API Compatibility

The client API has been updated to match these data models, providing methods for:

- Creating and updating traces
- Creating, updating, and ending observations
- Creating scores
- Flushing and shutting down the client

## Benefits

This implementation provides several key benefits:

1. **Data Consistency**: Unified data models ensure consistent UI experience between local and remote modes
2. **Langfuse Compatibility**: Direct mapping to Langfuse data structures ensures compatibility
3. **Rich Feature Support**: Full support for all Langfuse features including usage tracking, cost tracking, and metadata
4. **Extensibility**: Well-defined data models that can be extended as needed
5. **Performance**: Efficient data structures designed for high-performance tracing

## Future Work

Planned enhancements include:

1. **ClickHouse Storage Backend**: Implementing the remote storage backend using ClickHouse
2. **TLS+TCP Transport**: Adding secure remote communication support
3. **Advanced Features**: Implementing datasets, experiments, and media processing
4. **Performance Optimizations**: Adding batching, compression, and caching