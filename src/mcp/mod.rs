//! Model Context Protocol (MCP) Server for LLMTrace
//!
//! Provides an MCP server that exposes LLMTrace data to AI assistants like Claude.
//! This enables AI-powered debugging and trace analysis.
//!
//! ## Architecture
//!
//! The MCP server connects to a running LLMTrace server via HTTP API.
//! It does NOT access the database directly - all queries go through the LLMTrace API.
//!
//! ```text
//! Claude Code ──stdio──► MCP Server ──HTTP──► LLMTrace Server ──► Storage
//! ```
//!
//! ## MCP Tools
//!
//! - `query_traces`: Execute SQL against the trace database
//! - `get_trace`: Get detailed trace with all observations
//! - `search_errors`: Search for errors in recent traces
//!
//! ## MCP Resources
//!
//! - `llmtrace://schema/traces`: Database schema information
//! - `llmtrace://templates/queries`: Common SQL query templates

pub mod client;
pub mod resources;
pub mod server;
pub mod tools;

pub use server::McpServer;

/// Configuration for the MCP server
#[derive(Debug, Clone)]
pub struct McpConfig {
    /// Server name
    pub name: String,
    /// Server version
    pub version: String,
    /// LLMTrace server URL to connect to
    pub server_url: String,
    /// Maximum query timeout in seconds
    pub query_timeout_secs: u64,
    /// Maximum rows to return from queries
    pub max_rows: usize,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            name: "llmtrace-mcp".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            server_url: "http://localhost:8080".to_string(),
            query_timeout_secs: 30,
            max_rows: 10000,
        }
    }
}

/// Tool definition for MCP
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolDefinition {
    /// Tool name
    pub name: String,
    /// Tool description
    pub description: String,
    /// JSON Schema for input parameters
    pub input_schema: serde_json::Value,
}

/// Resource definition for MCP
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ResourceDefinition {
    /// Resource URI
    pub uri: String,
    /// Resource name
    pub name: String,
    /// Resource description
    pub description: String,
    /// MIME type
    pub mime_type: String,
}

/// Result from a tool call
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolResult {
    /// Whether the call was successful
    pub success: bool,
    /// Result content (text or structured data)
    pub content: serde_json::Value,
    /// Error message if not successful
    pub error: Option<String>,
}

impl ToolResult {
    /// Create a successful result
    pub fn success(content: serde_json::Value) -> Self {
        Self {
            success: true,
            content,
            error: None,
        }
    }

    /// Create an error result
    pub fn error(message: &str) -> Self {
        Self {
            success: false,
            content: serde_json::Value::Null,
            error: Some(message.to_string()),
        }
    }
}

/// Get all tool definitions
pub fn get_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        tools::query_traces_definition(),
        tools::get_trace_definition(),
        tools::search_errors_definition(),
    ]
}

/// Get all resource definitions
pub fn get_resource_definitions() -> Vec<ResourceDefinition> {
    vec![
        resources::schema_traces_definition(),
        resources::query_templates_definition(),
    ]
}
