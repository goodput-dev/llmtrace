//! Binary mode implementations
//!
//! LLMTrace can run in three different modes:
//! - Local: Development mode with embedded storage
//! - Agent: Sidecar proxy that forwards to cloud
//! - Cloud: Multi-tenant production collector

pub mod agent;
pub mod cloud;
pub mod cloud_listener;
pub mod cloud_middleware;
pub mod local;

pub use agent::{AgentMode, AgentModeConfig, TlsConfig as AgentTlsConfig};
pub use cloud::{CloudMode, CloudModeConfig, TlsConfig as CloudTlsConfig};
pub use cloud_listener::{CloudListener, ListenerConfig, ListenerStats};
pub use cloud_middleware::{
    AuthMiddleware, CloudContext, CloudMiddleware, MiddlewareAction, MiddlewareChain,
    QuotaMiddleware, RateLimitMiddleware, RejectReason, TenantContext,
};
pub use local::{LocalMode, LocalModeConfig};
