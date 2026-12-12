//! MCP Resource definitions and content

use super::ResourceDefinition;

/// Definition for the schema/traces resource
pub fn schema_traces_definition() -> ResourceDefinition {
    ResourceDefinition {
        uri: "llmtrace://schema/traces".to_string(),
        name: "LLMTrace Database Schema".to_string(),
        description:
            "Schema information for the LLMTrace database tables (traces, observations, scores)"
                .to_string(),
        mime_type: "text/plain".to_string(),
    }
}

/// Get the schema/traces resource content
pub fn get_schema_traces() -> String {
    r#"# LLMTrace Database Schema

## Table: traces

Stores high-level trace information for LLM interactions.

| Column | Type | Description |
|--------|------|-------------|
| id | TEXT | Primary key - unique trace identifier |
| tenant_id | TEXT | Tenant identifier for multi-tenancy |
| name | TEXT | Human-readable trace name |
| timestamp | TIMESTAMP | When the trace started |
| environment | TEXT | Environment (dev, staging, prod) |
| tags | ARRAY[TEXT] | Tags for categorization |
| bookmarked | BOOLEAN | Whether trace is bookmarked |
| public | BOOLEAN | Whether trace is publicly accessible |
| release | TEXT | Release/version identifier |
| version | TEXT | API version |
| input | JSON | Input data for the trace |
| output | JSON | Output data from the trace |
| metadata | JSON | Additional metadata |
| session_id | TEXT | Session identifier |
| user_id | TEXT | User identifier |
| project_id | TEXT | Project identifier |
| created_at | TIMESTAMP | When record was created |
| updated_at | TIMESTAMP | When record was last updated |
| deleted_at | TIMESTAMP | Soft delete timestamp |
| deleted_by | TEXT | Who deleted the trace |
| deletion_reason | TEXT | Why trace was deleted |

## Table: observations

Stores individual observations (spans, generations, events) within traces.

| Column | Type | Description |
|--------|------|-------------|
| id | TEXT | Primary key - unique observation identifier |
| tenant_id | TEXT | Tenant identifier |
| trace_id | TEXT | Foreign key to traces table |
| project_id | TEXT | Project identifier |
| environment | TEXT | Environment |
| observation_type | TEXT | Type: SPAN, GENERATION, EVENT, AGENT, TOOL, etc. |
| start_time | TIMESTAMP | When observation started |
| end_time | TIMESTAMP | When observation ended |
| name | TEXT | Human-readable name |
| metadata | JSON | Additional metadata |
| parent_observation_id | TEXT | Parent observation for nesting |
| level | TEXT | Level: DEBUG, DEFAULT, WARNING, ERROR |
| status_message | TEXT | Status or error message |
| model | TEXT | LLM model used (for generations) |
| model_parameters | JSON | Model parameters (temperature, etc.) |
| input | JSON | Input to the operation |
| output | JSON | Output from the operation |
| latency | FLOAT | Duration in milliseconds |
| time_to_first_token | FLOAT | TTFT in milliseconds |
| input_cost | FLOAT | Cost of input tokens |
| output_cost | FLOAT | Cost of output tokens |
| total_cost | FLOAT | Total cost |
| input_usage | INTEGER | Input token count |
| output_usage | INTEGER | Output token count |
| total_usage | INTEGER | Total token count |
| created_at | TIMESTAMP | When record was created |
| updated_at | TIMESTAMP | When record was last updated |
| deleted_at | TIMESTAMP | Soft delete timestamp |

## Table: scores

Stores evaluation scores for traces and observations.

| Column | Type | Description |
|--------|------|-------------|
| id | TEXT | Primary key |
| tenant_id | TEXT | Tenant identifier |
| timestamp | TIMESTAMP | When score was created |
| project_id | TEXT | Project identifier |
| environment | TEXT | Environment |
| name | TEXT | Score name (e.g., "accuracy", "relevance") |
| value | FLOAT | Numeric score value |
| source | TEXT | Score source: API, ANNOTATION, EVAL |
| comment | TEXT | Human comment about the score |
| trace_id | TEXT | Associated trace |
| observation_id | TEXT | Associated observation (optional) |
| data_type | TEXT | NUMERIC, CATEGORICAL, BOOLEAN |
| string_value | TEXT | For categorical scores |
| created_at | TIMESTAMP | When record was created |

## Indexes

- traces: (id), (tenant_id, timestamp), (environment)
- observations: (id), (trace_id), (tenant_id, start_time), (level)
- scores: (id), (trace_id), (observation_id)

## Common Queries

See the "Query Templates" resource for example queries.
"#
    .to_string()
}

/// Definition for the templates/queries resource
pub fn query_templates_definition() -> ResourceDefinition {
    ResourceDefinition {
        uri: "llmtrace://templates/queries".to_string(),
        name: "LLMTrace Query Templates".to_string(),
        description: "Common SQL query templates for analyzing LLMTrace data".to_string(),
        mime_type: "text/plain".to_string(),
    }
}

/// Get the templates/queries resource content
pub fn get_query_templates() -> String {
    r#"# LLMTrace Query Templates

## Recent Traces

```sql
-- Get 10 most recent traces
SELECT id, name, timestamp, environment, user_id
FROM traces
WHERE deleted_at IS NULL
ORDER BY timestamp DESC
LIMIT 10
```

## Error Analysis

```sql
-- Find recent errors
SELECT o.id, o.trace_id, o.name, o.status_message, o.start_time, o.model
FROM observations o
WHERE o.level = 'ERROR'
  AND o.deleted_at IS NULL
ORDER BY o.start_time DESC
LIMIT 20
```

```sql
-- Error rate by model
SELECT
    model,
    COUNT(*) as total,
    SUM(CASE WHEN level = 'ERROR' THEN 1 ELSE 0 END) as errors,
    ROUND(100.0 * SUM(CASE WHEN level = 'ERROR' THEN 1 ELSE 0 END) / COUNT(*), 2) as error_rate
FROM observations
WHERE observation_type = 'GENERATION'
  AND model IS NOT NULL
GROUP BY model
ORDER BY error_rate DESC
```

## Cost Analysis

```sql
-- Total cost by day
SELECT
    DATE(start_time) as date,
    SUM(total_cost) as daily_cost,
    SUM(total_usage) as daily_tokens
FROM observations
WHERE total_cost IS NOT NULL
GROUP BY DATE(start_time)
ORDER BY date DESC
LIMIT 30
```

```sql
-- Expensive traces (cost > $0.10)
SELECT t.id, t.name, t.timestamp,
       SUM(o.total_cost) as total_cost,
       SUM(o.total_usage) as total_tokens
FROM traces t
JOIN observations o ON t.id = o.trace_id
WHERE o.total_cost IS NOT NULL
GROUP BY t.id, t.name, t.timestamp
HAVING SUM(o.total_cost) > 0.10
ORDER BY total_cost DESC
LIMIT 20
```

## Performance Analysis

```sql
-- Slow generations (latency > 5 seconds)
SELECT id, trace_id, name, model, latency, start_time
FROM observations
WHERE observation_type = 'GENERATION'
  AND latency > 5000
ORDER BY latency DESC
LIMIT 20
```

```sql
-- Average latency by model
SELECT
    model,
    COUNT(*) as count,
    ROUND(AVG(latency), 2) as avg_latency_ms,
    ROUND(AVG(time_to_first_token), 2) as avg_ttft_ms,
    ROUND(MAX(latency), 2) as max_latency_ms
FROM observations
WHERE observation_type = 'GENERATION'
  AND model IS NOT NULL
  AND latency IS NOT NULL
GROUP BY model
ORDER BY avg_latency_ms DESC
```

## Token Usage

```sql
-- Token usage by day
SELECT
    DATE(start_time) as date,
    SUM(input_usage) as input_tokens,
    SUM(output_usage) as output_tokens,
    SUM(total_usage) as total_tokens
FROM observations
WHERE observation_type = 'GENERATION'
GROUP BY DATE(start_time)
ORDER BY date DESC
LIMIT 30
```

```sql
-- Token usage by model
SELECT
    model,
    SUM(input_usage) as input_tokens,
    SUM(output_usage) as output_tokens,
    SUM(total_usage) as total_tokens,
    COUNT(*) as generation_count
FROM observations
WHERE observation_type = 'GENERATION'
  AND model IS NOT NULL
GROUP BY model
ORDER BY total_tokens DESC
```

## User Activity

```sql
-- Traces per user
SELECT
    user_id,
    COUNT(*) as trace_count,
    MAX(timestamp) as last_active
FROM traces
WHERE user_id IS NOT NULL
  AND deleted_at IS NULL
GROUP BY user_id
ORDER BY trace_count DESC
LIMIT 20
```

## Score Analysis

```sql
-- Average scores by name
SELECT
    name,
    AVG(value) as avg_score,
    MIN(value) as min_score,
    MAX(value) as max_score,
    COUNT(*) as count
FROM scores
WHERE data_type = 'NUMERIC'
GROUP BY name
ORDER BY count DESC
```

## Trace Details

```sql
-- Get full trace with observations
SELECT
    t.id as trace_id,
    t.name as trace_name,
    t.timestamp,
    o.id as observation_id,
    o.name as observation_name,
    o.observation_type,
    o.level,
    o.model,
    o.latency,
    o.total_cost,
    o.total_usage
FROM traces t
LEFT JOIN observations o ON t.id = o.trace_id
WHERE t.id = 'YOUR_TRACE_ID'
ORDER BY o.start_time
```

## Tips

1. Always use `deleted_at IS NULL` for accurate counts
2. Use `observation_type = 'GENERATION'` for LLM calls
3. Use `level = 'ERROR'` for error filtering
4. Costs are in USD, latency is in milliseconds
5. Token counts are individual tokens, not k-tokens
"#
    .to_string()
}
