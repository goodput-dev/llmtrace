//! MCP Tool implementations
//!
//! All tools use the HTTP API to communicate with LLMTrace server.
//! No direct database access.

use serde_json::json;

use super::client::LLMTraceClient;
use super::{McpConfig, ToolDefinition, ToolResult};

/// Definition for the query_traces tool
pub fn query_traces_definition() -> ToolDefinition {
    ToolDefinition {
        name: "query_traces".to_string(),
        description: "Execute a SQL query against the LLMTrace database. Only SELECT queries are allowed. Use this to analyze traces, calculate metrics, or find specific patterns.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "sql": {
                    "type": "string",
                    "description": "SQL query to execute. Only SELECT statements are allowed."
                },
                "limit": {
                    "type": "integer",
                    "description": "Maximum number of rows to return (default: 100, max: 10000)",
                    "default": 100
                }
            },
            "required": ["sql"]
        }),
    }
}

/// Execute the query_traces tool
pub async fn query_traces(
    client: &LLMTraceClient,
    config: &McpConfig,
    arguments: serde_json::Value,
) -> ToolResult {
    let sql = match arguments.get("sql").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolResult::error("Missing 'sql' parameter"),
    };

    // Security: Only allow SELECT queries
    let sql_upper = sql.trim().to_uppercase();
    if !sql_upper.starts_with("SELECT")
        && !sql_upper.starts_with("WITH")
        && !sql_upper.starts_with("EXPLAIN")
    {
        return ToolResult::error("Only SELECT, WITH, and EXPLAIN queries are allowed");
    }

    // Check for dangerous operations
    let forbidden = [
        "DROP", "DELETE", "INSERT", "UPDATE", "ALTER", "CREATE", "TRUNCATE",
    ];
    for word in forbidden {
        if sql_upper.contains(word) {
            return ToolResult::error(&format!("Query contains forbidden operation: {}", word));
        }
    }

    // Get limit
    let limit = arguments
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(100)
        .min(config.max_rows as u64) as usize;

    // Add LIMIT if not present
    let sql_with_limit = if sql_upper.contains("LIMIT") {
        sql.to_string()
    } else {
        format!("{} LIMIT {}", sql.trim_end_matches(';'), limit)
    };

    // Execute query via HTTP API
    match client.execute_query(&sql_with_limit).await {
        Ok(result) => ToolResult::success(json!({
            "columns": result.columns,
            "rows": result.rows,
            "row_count": result.row_count,
            "truncated": result.truncated,
            "query": sql_with_limit
        })),
        Err(e) => ToolResult::error(&format!("Query failed: {}", e)),
    }
}

/// Definition for the get_trace tool
pub fn get_trace_definition() -> ToolDefinition {
    ToolDefinition {
        name: "get_trace".to_string(),
        description: "Get detailed information about a specific trace including all its observations. Use this to understand what happened in a specific LLM interaction.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "trace_id": {
                    "type": "string",
                    "description": "The ID of the trace to retrieve"
                },
                "include_observations": {
                    "type": "boolean",
                    "description": "Whether to include all observations (default: true)",
                    "default": true
                }
            },
            "required": ["trace_id"]
        }),
    }
}

/// Execute the get_trace tool
pub async fn get_trace(client: &LLMTraceClient, arguments: serde_json::Value) -> ToolResult {
    let trace_id = match arguments.get("trace_id").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolResult::error("Missing 'trace_id' parameter"),
    };

    let include_observations = arguments
        .get("include_observations")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    // Get trace via HTTP API
    let trace = match client.get_trace(trace_id).await {
        Ok(t) => t,
        Err(e) => return ToolResult::error(&e),
    };

    let mut result = serde_json::to_value(&trace).unwrap_or(json!({}));

    // Get observations if requested
    if include_observations {
        match client.get_observations(trace_id).await {
            Ok(observations) => {
                result["observations"] = serde_json::to_value(&observations).unwrap_or(json!([]));
                result["observation_count"] = json!(observations.len());
            }
            Err(e) => {
                result["observations_error"] = json!(e);
            }
        }
    }

    ToolResult::success(result)
}

/// Definition for the search_errors tool
pub fn search_errors_definition() -> ToolDefinition {
    ToolDefinition {
        name: "search_errors".to_string(),
        description: "Search for errors in recent traces. Use this to quickly identify and debug issues in LLM applications.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "hours": {
                    "type": "integer",
                    "description": "How many hours back to search (default: 24, max: 168)",
                    "default": 24
                },
                "limit": {
                    "type": "integer",
                    "description": "Maximum number of errors to return (default: 20)",
                    "default": 20
                },
                "search_text": {
                    "type": "string",
                    "description": "Optional text to search for in error messages"
                }
            }
        }),
    }
}

/// Execute the search_errors tool
pub async fn search_errors(client: &LLMTraceClient, arguments: serde_json::Value) -> ToolResult {
    let hours = arguments
        .get("hours")
        .and_then(|v| v.as_u64())
        .unwrap_or(24)
        .min(168) as i64;

    let limit = arguments
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(20) as usize;

    let search_text = arguments
        .get("search_text")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // Build SQL query for errors
    let mut sql = format!(
        "SELECT o.id, o.trace_id, o.name, o.observation_type, o.level, o.status_message,
                o.start_time, o.model, o.input, o.output
         FROM observations o
         WHERE o.level = 'ERROR'
           AND o.start_time >= NOW() - INTERVAL '{} hours'",
        hours
    );

    if let Some(ref text) = search_text {
        // Escape single quotes in search text
        let escaped = text.replace('\'', "''");
        sql.push_str(&format!(
            " AND (o.status_message LIKE '%{}%' OR o.name LIKE '%{}%')",
            escaped, escaped
        ));
    }

    sql.push_str(&format!(" ORDER BY o.start_time DESC LIMIT {}", limit));

    // Execute query via HTTP API
    match client.execute_query(&sql).await {
        Ok(result) => ToolResult::success(json!({
            "errors": result.rows,
            "columns": result.columns,
            "count": result.row_count,
            "hours_searched": hours,
            "search_text": search_text
        })),
        Err(e) => {
            // If SQL fails, provide a helpful error
            ToolResult::error(&format!(
                "Query failed: {}. Make sure the LLMTrace server is running.",
                e
            ))
        }
    }
}
