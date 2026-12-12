//! Cloud mode middleware for authentication, rate limiting, and quota checking
//!
//! This module provides the middleware chain for processing incoming messages
//! in cloud mode, including authentication, rate limiting, and quota enforcement.

use crate::error::Error;
use crate::messaging::Message;
use crate::quota::QuotaChecker;
use crate::rate_limit::{RateLimitError, TenantRateLimiter};
use async_trait::async_trait;
use sqlx::PgPool;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

/// Tenant context extracted from authentication
#[derive(Debug, Clone)]
pub struct TenantContext {
    /// Tenant ID (organization/project)
    pub tenant_id: Uuid,
    /// Tenant name
    pub tenant_name: String,
    /// API key ID used for authentication
    pub api_key_id: Uuid,
    /// Scopes/permissions granted
    pub scopes: Vec<String>,
}

impl TenantContext {
    /// Check if tenant has a specific scope
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes
            .iter()
            .any(|s| s == scope || s == "admin" || s == "*")
    }

    /// Require a specific scope (returns error if not present)
    pub fn require_scope(&self, scope: &str) -> Result<(), Error> {
        if self.has_scope(scope) {
            Ok(())
        } else {
            Err(Error::General(format!("Missing required scope: {}", scope)))
        }
    }
}

/// Context passed through middleware chain
#[derive(Debug)]
pub struct CloudContext {
    /// Authenticated tenant (set by auth middleware)
    pub tenant: Option<TenantContext>,
    /// API key used (set by auth middleware)
    pub api_key: Option<String>,
    /// Unique connection/request ID
    pub request_id: String,
    /// Remote address of client
    pub remote_addr: Option<SocketAddr>,
    /// When the request was received
    pub received_at: Instant,
    /// Custom metadata
    pub metadata: std::collections::HashMap<String, String>,
}

impl CloudContext {
    /// Create a new context
    pub fn new(request_id: String) -> Self {
        Self {
            tenant: None,
            api_key: None,
            request_id,
            remote_addr: None,
            received_at: Instant::now(),
            metadata: std::collections::HashMap::new(),
        }
    }

    /// Create context with remote address
    pub fn with_remote_addr(request_id: String, remote_addr: SocketAddr) -> Self {
        Self {
            remote_addr: Some(remote_addr),
            ..Self::new(request_id)
        }
    }

    /// Get tenant ID (returns error if not authenticated)
    pub fn tenant_id(&self) -> Result<Uuid, Error> {
        self.tenant
            .as_ref()
            .map(|t| t.tenant_id)
            .ok_or_else(|| Error::General("Not authenticated".to_string()))
    }

    /// Get tenant context (returns error if not authenticated)
    pub fn require_tenant(&self) -> Result<&TenantContext, Error> {
        self.tenant
            .as_ref()
            .ok_or_else(|| Error::General("Not authenticated".to_string()))
    }

    /// Request duration so far
    pub fn elapsed(&self) -> std::time::Duration {
        self.received_at.elapsed()
    }
}

/// Message wrapper with metadata
#[derive(Debug)]
pub struct MessageWrapper {
    /// The actual message
    pub message: Message,
    /// Raw bytes (for forwarding)
    pub raw_bytes: Option<Vec<u8>>,
}

impl MessageWrapper {
    /// Create a new message wrapper
    pub fn new(message: Message) -> Self {
        Self {
            message,
            raw_bytes: None,
        }
    }

    /// Create with raw bytes
    pub fn with_bytes(message: Message, bytes: Vec<u8>) -> Self {
        Self {
            message,
            raw_bytes: Some(bytes),
        }
    }

    /// Extract API key from message metadata
    /// Note: API key is typically passed in the CloudContext, not in the message itself.
    /// This method looks for api_key in metadata if present.
    pub fn extract_api_key(&self) -> Option<String> {
        // Messages don't have api_key fields directly -
        // API key should be passed via connection header or CloudContext
        // For now, check if metadata contains api_key
        match &self.message {
            Message::CreateTrace { metadata, .. } => metadata.as_ref().and_then(|m| {
                m.get("api_key")
                    .and_then(|v| v.as_str().map(|s| s.to_string()))
            }),
            Message::CreateObservation { metadata, .. } => metadata.as_ref().and_then(|m| {
                m.get("api_key")
                    .and_then(|v| v.as_str().map(|s| s.to_string()))
            }),
            _ => None,
        }
    }
}

/// Action returned by middleware
#[derive(Debug)]
pub enum MiddlewareAction {
    /// Continue to next middleware
    Continue,
    /// Stop processing and return error response
    Reject(RejectReason),
    /// Rate limit: delay and retry
    RateLimit {
        retry_after: std::time::Duration,
        tenant_id: Uuid,
    },
}

/// Reason for rejection
#[derive(Debug, Clone)]
pub enum RejectReason {
    /// Invalid or missing authentication
    Unauthorized(String),
    /// Valid auth but insufficient permissions
    Forbidden(String),
    /// Quota exceeded
    QuotaExceeded(String),
    /// Rate limit exceeded
    RateLimited { retry_after: std::time::Duration },
    /// Bad request
    BadRequest(String),
    /// Internal error
    InternalError(String),
}

impl RejectReason {
    /// Get HTTP-like status code
    pub fn status_code(&self) -> u16 {
        match self {
            RejectReason::Unauthorized(_) => 401,
            RejectReason::Forbidden(_) => 403,
            RejectReason::QuotaExceeded(_) => 429,
            RejectReason::RateLimited { .. } => 429,
            RejectReason::BadRequest(_) => 400,
            RejectReason::InternalError(_) => 500,
        }
    }

    /// Get error message
    pub fn message(&self) -> String {
        match self {
            RejectReason::Unauthorized(msg) => msg.clone(),
            RejectReason::Forbidden(msg) => msg.clone(),
            RejectReason::QuotaExceeded(msg) => msg.clone(),
            RejectReason::RateLimited { retry_after } => {
                format!("Rate limit exceeded. Retry after {:?}", retry_after)
            }
            RejectReason::BadRequest(msg) => msg.clone(),
            RejectReason::InternalError(msg) => msg.clone(),
        }
    }
}

/// Trait for cloud mode middleware
#[async_trait]
pub trait CloudMiddleware: Send + Sync {
    /// Process a message through this middleware
    async fn process(
        &self,
        message: &MessageWrapper,
        context: &mut CloudContext,
    ) -> Result<MiddlewareAction, Error>;

    /// Middleware name for logging
    fn name(&self) -> &'static str;
}

/// Authentication middleware
///
/// Validates API keys and extracts tenant context.
pub struct AuthMiddleware {
    /// PostgreSQL connection pool
    pg_pool: Arc<PgPool>,
}

impl AuthMiddleware {
    /// Create new auth middleware
    pub fn new(pg_pool: Arc<PgPool>) -> Self {
        Self { pg_pool }
    }

    /// Validate API key and get tenant context
    async fn validate_api_key(&self, api_key: &str) -> Result<TenantContext, RejectReason> {
        // Validate format
        if !api_key.starts_with("llm_") || api_key.len() < 40 {
            return Err(RejectReason::Unauthorized(
                "Invalid API key format".to_string(),
            ));
        }

        // Hash the key for lookup
        let key_hash = crate::auth::hash_api_key(api_key);

        // Query tenant from database
        let result = sqlx::query_as::<_, TenantRow>(
            r#"
            SELECT t.tenant_id, t.name, ak.key_id, ak.scopes
            FROM tenants t
            JOIN api_keys ak ON ak.tenant_id = t.tenant_id
            WHERE ak.key_hash = $1
              AND ak.is_active = TRUE
              AND (ak.expires_at IS NULL OR ak.expires_at > NOW())
              AND t.status = 'active'
            LIMIT 1
            "#,
        )
        .bind(&key_hash)
        .fetch_optional(&*self.pg_pool)
        .await
        .map_err(|e| RejectReason::InternalError(format!("Database error: {}", e)))?;

        match result {
            Some(row) => {
                // Fire-and-forget: Update last_used_at
                let pool = self.pg_pool.clone();
                let key_id = row.key_id;
                tokio::spawn(async move {
                    if let Err(e) =
                        sqlx::query("UPDATE api_keys SET last_used_at = NOW() WHERE key_id = $1")
                            .bind(key_id)
                            .execute(&*pool)
                            .await
                    {
                        tracing::warn!("Failed to update API key last_used_at: {}", e);
                    }
                });

                Ok(TenantContext {
                    tenant_id: row.tenant_id,
                    tenant_name: row.name,
                    api_key_id: row.key_id,
                    scopes: row.scopes,
                })
            }
            None => Err(RejectReason::Unauthorized(
                "Invalid or expired API key".to_string(),
            )),
        }
    }
}

/// Row type for tenant query
#[derive(sqlx::FromRow)]
struct TenantRow {
    tenant_id: Uuid,
    name: String,
    key_id: Uuid,
    #[sqlx(json)]
    scopes: Vec<String>,
}

#[async_trait]
impl CloudMiddleware for AuthMiddleware {
    async fn process(
        &self,
        message: &MessageWrapper,
        context: &mut CloudContext,
    ) -> Result<MiddlewareAction, Error> {
        // Extract API key from message
        let api_key = match message.extract_api_key() {
            Some(key) => key,
            None => {
                return Ok(MiddlewareAction::Reject(RejectReason::Unauthorized(
                    "Missing API key".to_string(),
                )));
            }
        };

        // Validate and get tenant context
        match self.validate_api_key(&api_key).await {
            Ok(tenant) => {
                context.api_key = Some(api_key);
                context.tenant = Some(tenant);
                Ok(MiddlewareAction::Continue)
            }
            Err(reason) => Ok(MiddlewareAction::Reject(reason)),
        }
    }

    fn name(&self) -> &'static str {
        "auth"
    }
}

/// Rate limiting middleware
pub struct RateLimitMiddleware {
    /// Rate limiter
    limiter: Arc<TenantRateLimiter>,
}

impl RateLimitMiddleware {
    /// Create new rate limit middleware
    pub fn new(limiter: Arc<TenantRateLimiter>) -> Self {
        Self { limiter }
    }
}

#[async_trait]
impl CloudMiddleware for RateLimitMiddleware {
    async fn process(
        &self,
        _message: &MessageWrapper,
        context: &mut CloudContext,
    ) -> Result<MiddlewareAction, Error> {
        let tenant_id = match context.tenant_id() {
            Ok(id) => id,
            Err(_) => {
                // No tenant context = skip rate limiting (auth middleware should have rejected)
                return Ok(MiddlewareAction::Continue);
            }
        };

        match self.limiter.check(tenant_id).await {
            Ok(()) => Ok(MiddlewareAction::Continue),
            Err(RateLimitError { retry_after, .. }) => Ok(MiddlewareAction::RateLimit {
                retry_after,
                tenant_id,
            }),
        }
    }

    fn name(&self) -> &'static str {
        "rate_limit"
    }
}

/// Quota checking middleware
pub struct QuotaMiddleware {
    /// Quota checker
    checker: Arc<QuotaChecker>,
}

impl QuotaMiddleware {
    /// Create new quota middleware
    pub fn new(checker: Arc<QuotaChecker>) -> Self {
        Self { checker }
    }
}

#[async_trait]
impl CloudMiddleware for QuotaMiddleware {
    async fn process(
        &self,
        message: &MessageWrapper,
        context: &mut CloudContext,
    ) -> Result<MiddlewareAction, Error> {
        let tenant_id = match context.tenant_id() {
            Ok(id) => id,
            Err(_) => return Ok(MiddlewareAction::Continue),
        };

        // Check appropriate quota based on message type
        let result = match &message.message {
            Message::CreateTrace { .. } => self.checker.check_traces_quota(&tenant_id).await,
            Message::CreateObservation { .. } => {
                self.checker.check_observations_quota(&tenant_id).await
            }
            _ => Ok(()), // Other message types don't have specific quotas
        };

        match result {
            Ok(()) => Ok(MiddlewareAction::Continue),
            Err(quota_error) => {
                if quota_error.error == "quota_exceeded" {
                    Ok(MiddlewareAction::Reject(RejectReason::QuotaExceeded(
                        format!(
                            "{} quota exceeded: {}/{} used",
                            quota_error.quota_type, quota_error.current, quota_error.limit
                        ),
                    )))
                } else {
                    // Log error but don't block request for other errors
                    tracing::warn!("Quota check failed: {}", quota_error);
                    Ok(MiddlewareAction::Continue)
                }
            }
        }
    }

    fn name(&self) -> &'static str {
        "quota"
    }
}

/// Middleware chain executor
pub struct MiddlewareChain {
    middlewares: Vec<Arc<dyn CloudMiddleware>>,
}

impl MiddlewareChain {
    /// Create a new middleware chain
    pub fn new() -> Self {
        Self {
            middlewares: Vec::new(),
        }
    }

    /// Add a middleware to the chain
    pub fn add<M: CloudMiddleware + 'static>(mut self, middleware: M) -> Self {
        self.middlewares.push(Arc::new(middleware));
        self
    }

    /// Add a middleware arc to the chain
    pub fn add_arc(mut self, middleware: Arc<dyn CloudMiddleware>) -> Self {
        self.middlewares.push(middleware);
        self
    }

    /// Process a message through all middlewares
    pub async fn process(
        &self,
        message: &MessageWrapper,
        context: &mut CloudContext,
    ) -> Result<MiddlewareAction, Error> {
        for middleware in &self.middlewares {
            let action = middleware.process(message, context).await?;
            match action {
                MiddlewareAction::Continue => continue,
                other => return Ok(other),
            }
        }
        Ok(MiddlewareAction::Continue)
    }

    /// Get middleware count
    pub fn len(&self) -> usize {
        self.middlewares.len()
    }

    /// Check if chain is empty
    pub fn is_empty(&self) -> bool {
        self.middlewares.is_empty()
    }
}

impl Default for MiddlewareChain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tenant_context_scopes() {
        let context = TenantContext {
            tenant_id: Uuid::new_v4(),
            tenant_name: "Test".to_string(),
            api_key_id: Uuid::new_v4(),
            scopes: vec!["read".to_string(), "write".to_string()],
        };

        assert!(context.has_scope("read"));
        assert!(context.has_scope("write"));
        assert!(!context.has_scope("admin"));
        assert!(context.require_scope("read").is_ok());
        assert!(context.require_scope("admin").is_err());
    }

    #[test]
    fn test_tenant_context_admin_scope() {
        let context = TenantContext {
            tenant_id: Uuid::new_v4(),
            tenant_name: "Admin".to_string(),
            api_key_id: Uuid::new_v4(),
            scopes: vec!["admin".to_string()],
        };

        // Admin scope grants everything
        assert!(context.has_scope("read"));
        assert!(context.has_scope("write"));
        assert!(context.has_scope("anything"));
    }

    #[test]
    fn test_cloud_context() {
        let context = CloudContext::new("req-123".to_string());
        assert!(context.tenant.is_none());
        assert!(context.tenant_id().is_err());
        assert!(context.require_tenant().is_err());
    }

    #[test]
    fn test_reject_reason_status_codes() {
        assert_eq!(
            RejectReason::Unauthorized("".to_string()).status_code(),
            401
        );
        assert_eq!(RejectReason::Forbidden("".to_string()).status_code(), 403);
        assert_eq!(
            RejectReason::QuotaExceeded("".to_string()).status_code(),
            429
        );
        assert_eq!(
            RejectReason::RateLimited {
                retry_after: std::time::Duration::from_secs(1)
            }
            .status_code(),
            429
        );
        assert_eq!(RejectReason::BadRequest("".to_string()).status_code(), 400);
        assert_eq!(
            RejectReason::InternalError("".to_string()).status_code(),
            500
        );
    }

    #[test]
    fn test_middleware_chain() {
        let chain = MiddlewareChain::new();
        assert!(chain.is_empty());
        assert_eq!(chain.len(), 0);
    }
}
