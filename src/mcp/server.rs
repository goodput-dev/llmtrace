//! MCP Server implementation
//!
//! Implements the Model Context Protocol for exposing LLMTrace to AI assistants.
//! Connects to LLMTrace server via HTTP API - never accesses database directly.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use super::client::LLMTraceClient;
use super::resources;
use super::tools;
use super::{get_resource_definitions, get_tool_definitions, McpConfig, ToolResult};

/// MCP Server that handles protocol messages
pub struct McpServer {
    /// HTTP client for LLMTrace API
    client: Arc<LLMTraceClient>,
    /// Configuration
    config: McpConfig,
}

impl McpServer {
    /// Create a new MCP server
    pub fn new(config: McpConfig) -> Result<Self, String> {
        let client = LLMTraceClient::new(&config.server_url, config.query_timeout_secs)?;
        Ok(Self {
            client: Arc::new(client),
            config,
        })
    }

    /// Get the HTTP client
    pub fn client(&self) -> &LLMTraceClient {
        &self.client
    }

    /// Get the config
    pub fn config(&self) -> &McpConfig {
        &self.config
    }

    /// Get server info
    pub fn get_info(&self) -> ServerInfo {
        ServerInfo {
            name: self.config.name.clone(),
            version: self.config.version.clone(),
            protocol_version: "2024-11-05".to_string(),
            capabilities: ServerCapabilities {
                tools: true,
                resources: true,
                prompts: false,
            },
        }
    }

    /// List available tools
    pub fn list_tools(&self) -> Vec<super::ToolDefinition> {
        get_tool_definitions()
    }

    /// List available resources
    pub fn list_resources(&self) -> Vec<super::ResourceDefinition> {
        get_resource_definitions()
    }

    /// Call a tool
    pub async fn call_tool(&self, name: &str, arguments: serde_json::Value) -> ToolResult {
        match name {
            "query_traces" => tools::query_traces(&self.client, &self.config, arguments).await,
            "get_trace" => tools::get_trace(&self.client, arguments).await,
            "search_errors" => tools::search_errors(&self.client, arguments).await,
            _ => ToolResult::error(&format!("Unknown tool: {}", name)),
        }
    }

    /// Read a resource
    pub async fn read_resource(&self, uri: &str) -> Result<ResourceContent, String> {
        match uri {
            "llmtrace://schema/traces" => {
                let content = resources::get_schema_traces();
                Ok(ResourceContent {
                    uri: uri.to_string(),
                    mime_type: "text/plain".to_string(),
                    text: Some(content),
                    blob: None,
                })
            }
            "llmtrace://templates/queries" => {
                let content = resources::get_query_templates();
                Ok(ResourceContent {
                    uri: uri.to_string(),
                    mime_type: "text/plain".to_string(),
                    text: Some(content),
                    blob: None,
                })
            }
            _ => Err(format!("Unknown resource: {}", uri)),
        }
    }

    /// Handle an MCP request message
    pub async fn handle_request(&self, request: McpRequest) -> McpResponse {
        match request.method.as_str() {
            "initialize" => {
                let info = self.get_info();
                McpResponse::success(request.id, serde_json::to_value(info).unwrap())
            }
            "tools/list" => {
                let tools = self.list_tools();
                McpResponse::success(request.id, serde_json::json!({ "tools": tools }))
            }
            "tools/call" => {
                if let Some(params) = request.params {
                    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let arguments = params
                        .get("arguments")
                        .cloned()
                        .unwrap_or(serde_json::Value::Object(Default::default()));
                    let result = self.call_tool(name, arguments).await;

                    if result.success {
                        McpResponse::success(
                            request.id,
                            serde_json::json!({
                                "content": [{"type": "text", "text": result.content.to_string()}]
                            }),
                        )
                    } else {
                        McpResponse::error(request.id, -1, result.error.unwrap_or_default())
                    }
                } else {
                    McpResponse::error(request.id, -32602, "Missing params".to_string())
                }
            }
            "resources/list" => {
                let resources = self.list_resources();
                McpResponse::success(request.id, serde_json::json!({ "resources": resources }))
            }
            "resources/read" => {
                if let Some(params) = request.params {
                    let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                    match self.read_resource(uri).await {
                        Ok(content) => McpResponse::success(
                            request.id,
                            serde_json::json!({
                                "contents": [content]
                            }),
                        ),
                        Err(e) => McpResponse::error(request.id, -1, e),
                    }
                } else {
                    McpResponse::error(request.id, -32602, "Missing params".to_string())
                }
            }
            _ => McpResponse::error(
                request.id,
                -32601,
                format!("Method not found: {}", request.method),
            ),
        }
    }
}

/// Server info response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub protocol_version: String,
    pub capabilities: ServerCapabilities,
}

/// Server capabilities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerCapabilities {
    pub tools: bool,
    pub resources: bool,
    pub prompts: bool,
}

/// Resource content
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceContent {
    pub uri: String,
    pub mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
}

/// MCP Request message
#[derive(Debug, Clone, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

/// MCP Response message
#[derive(Debug, Clone, Serialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<McpError>,
}

/// MCP Error
#[derive(Debug, Clone, Serialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
}

impl McpResponse {
    /// Create a success response
    pub fn success(id: serde_json::Value, result: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Create an error response
    pub fn error(id: serde_json::Value, code: i32, message: String) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(McpError { code, message }),
        }
    }
}
