//! LLMTrace Core - High-Performance LLM Observability Platform
//!
//! This crate provides the core functionality for LLMTrace, an observability
//! platform for LLM applications with a Langfuse-shaped data model.
//!
//! ## Features
//!
//! - Fire-and-forget Rust client over nng
//! - Unified nng messaging layer (IPC/TCP/TLS)
//! - Three deployment modes (Local, Agent, Cloud)
//! - Abstract storage layer (DuckDB, ClickHouse, PostgreSQL, S3)
//! - Plugin system for extensibility (Rhai)
//! - Drop-in compatibility with Langfuse API

// Wide constructor signatures, large message enums and `from_str`/`add` helper
// names are part of the public API; changing them is out of scope for the archive.
#![allow(
    clippy::too_many_arguments,
    clippy::large_enum_variant,
    clippy::module_inception,
    clippy::should_implement_trait
)]

/// Client SDK for applications
pub mod client;

/// Binary mode implementations (local, agent, cloud)
pub mod modes;

/// Core tracing functionality
pub mod tracer;

/// Data models for traces, spans, and observations
pub mod models;

/// Storage layer with multiple backends
pub mod storage;

/// Queueing system for batching database writes
pub mod queue;

/// Messaging layer using nng (IPC/TCP/TLS)
pub mod messaging;

/// LLM observability media processing
pub mod observability_media;

/// Collector implementation
pub mod collector;

/// HTTP API and UI
pub mod api;

/// Debug UI with WebSocket support
pub mod debug_ui;

/// Debug controller for stepwise debugging
pub mod debug_controller;

/// Production UI for cloud mode
pub mod production_ui;

/// Configuration management
pub mod config;

/// Error types
pub mod error;

/// Utilities
pub mod utils;

/// Plugin system for extensibility
pub mod plugins;

/// Golden test framework for regression testing
pub mod golden_tests;

/// Authentication and authorization for multi-tenancy
pub mod auth;

/// Admin API for tenant management
pub mod admin_api;

/// Quota enforcement and usage tracking
pub mod quota;

/// Usage tracking background job
pub mod usage_tracker;

/// Rate limiting for cloud mode
pub mod rate_limit;

/// Prometheus metrics for observability
pub mod metrics;

/// Terminal User Interface
pub mod tui;

/// Model Context Protocol (MCP) Server
pub mod mcp;

/// Share API for shareable trace links
pub mod share_api;

// Re-exports for convenience (client SDK)
pub use client::LLMTraceClient;
pub use collector::LocalCollector;
pub use config::Config;
pub use error::Error;
pub use models::*;
pub use tracer::Tracer;

// Mode re-exports (for binary)
pub use modes::{AgentMode, CloudMode, LocalMode};

/// Initialize the LLMTrace client with default configuration
pub async fn init() -> Result<LLMTraceClient, Error> {
    let config = Config::default();
    LLMTraceClient::new(config).await
}

/// Initialize the LLMTrace client with custom configuration
pub async fn init_with_config(config: Config) -> Result<LLMTraceClient, Error> {
    LLMTraceClient::new(config).await
}
