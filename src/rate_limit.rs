//! Rate limiting for cloud mode
//!
//! This module provides token bucket rate limiting for per-tenant request throttling.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tracing::info;
use uuid::Uuid;

/// Default maximum number of tenant buckets to prevent unbounded memory growth
const DEFAULT_MAX_BUCKETS: usize = 100_000;

/// Token bucket rate limiter
///
/// Implements the token bucket algorithm for rate limiting.
/// Tokens are added at a constant rate up to a maximum burst size.
#[derive(Debug)]
pub struct TokenBucket {
    /// Tokens per second (refill rate)
    rate: f64,
    /// Maximum burst size (bucket capacity)
    burst: u32,
    /// Current token count
    tokens: f64,
    /// Last refill time
    last_refill: Instant,
}

impl TokenBucket {
    /// Create a new token bucket
    ///
    /// # Arguments
    /// * `rate` - Tokens per second (refill rate)
    /// * `burst` - Maximum burst size (bucket capacity)
    pub fn new(rate: f64, burst: u32) -> Self {
        Self {
            rate,
            burst,
            tokens: burst as f64, // Start with full bucket
            last_refill: Instant::now(),
        }
    }

    /// Refill tokens based on elapsed time
    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.rate).min(self.burst as f64);
        self.last_refill = now;
    }

    /// Try to consume one token
    ///
    /// Returns true if successful, false if no tokens available
    pub fn try_consume(&mut self) -> bool {
        self.try_consume_n(1)
    }

    /// Try to consume N tokens
    ///
    /// Returns true if successful, false if not enough tokens
    pub fn try_consume_n(&mut self, n: u32) -> bool {
        self.refill();
        let n = n as f64;
        if self.tokens >= n {
            self.tokens -= n;
            true
        } else {
            false
        }
    }

    /// Get time until next token is available
    pub fn wait_time(&self) -> Duration {
        if self.tokens >= 1.0 {
            Duration::ZERO
        } else {
            let needed = 1.0 - self.tokens;
            Duration::from_secs_f64(needed / self.rate)
        }
    }

    /// Get time until N tokens are available
    pub fn wait_time_for_n(&self, n: u32) -> Duration {
        let n = n as f64;
        if self.tokens >= n {
            Duration::ZERO
        } else {
            let needed = n - self.tokens;
            Duration::from_secs_f64(needed / self.rate)
        }
    }

    /// Get current token count
    pub fn available_tokens(&mut self) -> f64 {
        self.refill();
        self.tokens
    }

    /// Check if bucket is full
    pub fn is_full(&mut self) -> bool {
        self.refill();
        self.tokens >= self.burst as f64
    }

    /// Get last activity time
    pub fn last_activity(&self) -> Instant {
        self.last_refill
    }
}

/// Rate limit configuration
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// Requests per second per tenant
    pub requests_per_second: f64,
    /// Maximum burst size per tenant
    pub burst_size: u32,
    /// How long to keep idle buckets before cleanup
    pub cleanup_after: Duration,
    /// How often to run the cleanup task
    pub cleanup_interval: Duration,
    /// Maximum number of tenant buckets (prevents unbounded memory growth)
    pub max_buckets: usize,
    /// Whether rate limiting is enabled
    pub enabled: bool,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_second: 100.0,
            burst_size: 200,
            cleanup_after: Duration::from_secs(3600), // 1 hour
            cleanup_interval: Duration::from_secs(300), // 5 minutes
            max_buckets: DEFAULT_MAX_BUCKETS,
            enabled: true,
        }
    }
}

impl RateLimitConfig {
    /// Create a new rate limit config
    pub fn new(requests_per_second: f64, burst_size: u32) -> Self {
        Self {
            requests_per_second,
            burst_size,
            ..Default::default()
        }
    }

    /// Create a permissive config (high limits)
    pub fn permissive() -> Self {
        Self {
            requests_per_second: 1000.0,
            burst_size: 2000,
            ..Default::default()
        }
    }

    /// Create a strict config (low limits)
    pub fn strict() -> Self {
        Self {
            requests_per_second: 10.0,
            burst_size: 20,
            ..Default::default()
        }
    }

    /// Disable rate limiting
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }
}

/// Rate limit error
#[derive(Debug, Clone)]
pub struct RateLimitError {
    /// Time to wait before retrying
    pub retry_after: Duration,
    /// Tenant ID that was rate limited
    pub tenant_id: Uuid,
    /// Tokens requested
    pub tokens_requested: u32,
    /// Tokens available
    pub tokens_available: f64,
}

impl std::fmt::Display for RateLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Rate limit exceeded for tenant {}. Retry after {:?}",
            self.tenant_id, self.retry_after
        )
    }
}

impl std::error::Error for RateLimitError {}

/// Per-tenant rate limiter manager
///
/// Manages rate limiting across multiple tenants, each with their own token bucket.
pub struct TenantRateLimiter {
    /// Token buckets per tenant
    buckets: Arc<RwLock<HashMap<Uuid, TokenBucket>>>,
    /// Configuration
    config: RateLimitConfig,
    /// Cleanup task handle
    cleanup_handle: Arc<RwLock<Option<JoinHandle<()>>>>,
}

impl TenantRateLimiter {
    /// Create a new tenant rate limiter
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            buckets: Arc::new(RwLock::new(HashMap::new())),
            config,
            cleanup_handle: Arc::new(RwLock::new(None)),
        }
    }

    /// Start the background cleanup task
    ///
    /// This task periodically removes stale buckets to prevent memory growth.
    /// Call this once when the rate limiter is created.
    pub async fn start_cleanup_task(&self) {
        let buckets = Arc::clone(&self.buckets);
        let cleanup_after = self.config.cleanup_after;
        let cleanup_interval = self.config.cleanup_interval;
        let max_buckets = self.config.max_buckets;

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(cleanup_interval);
            loop {
                interval.tick().await;

                let mut buckets = buckets.write().await;
                let before_count = buckets.len();

                // Remove stale buckets (no activity for cleanup_after duration)
                let now = Instant::now();
                buckets
                    .retain(|_, bucket| now.duration_since(bucket.last_activity()) < cleanup_after);

                // If still over max_buckets, remove oldest entries (LRU eviction)
                if buckets.len() > max_buckets {
                    // Collect entries with their last activity time
                    let mut entries: Vec<(Uuid, Instant)> = buckets
                        .iter()
                        .map(|(id, bucket)| (*id, bucket.last_activity()))
                        .collect();

                    // Sort by activity time (oldest first)
                    entries.sort_by_key(|(_, time)| *time);

                    // Remove oldest entries until we're under the limit
                    let to_remove = buckets.len() - max_buckets;
                    for (id, _) in entries.into_iter().take(to_remove) {
                        buckets.remove(&id);
                    }
                }

                let after_count = buckets.len();
                if before_count != after_count {
                    info!(
                        "Rate limiter cleanup: removed {} stale buckets ({} -> {} active)",
                        before_count - after_count,
                        before_count,
                        after_count
                    );
                }
            }
        });

        *self.cleanup_handle.write().await = Some(handle);
    }

    /// Stop the background cleanup task
    pub async fn stop_cleanup_task(&self) {
        if let Some(handle) = self.cleanup_handle.write().await.take() {
            handle.abort();
        }
    }

    /// Check if a request is allowed for a tenant
    ///
    /// Returns Ok(()) if allowed, Err(RateLimitError) if rate limited
    pub async fn check(&self, tenant_id: Uuid) -> Result<(), RateLimitError> {
        self.check_n(tenant_id, 1).await
    }

    /// Check if N requests are allowed for a tenant
    ///
    /// Returns Ok(()) if allowed, Err(RateLimitError) if rate limited
    pub async fn check_n(&self, tenant_id: Uuid, n: u32) -> Result<(), RateLimitError> {
        if !self.config.enabled {
            return Ok(());
        }

        let mut buckets = self.buckets.write().await;

        // Check if bucket exists or if we can create a new one
        let bucket = if buckets.contains_key(&tenant_id) {
            buckets.get_mut(&tenant_id).unwrap()
        } else if buckets.len() < self.config.max_buckets {
            // Create new bucket if under limit
            buckets.entry(tenant_id).or_insert_with(|| {
                TokenBucket::new(self.config.requests_per_second, self.config.burst_size)
            })
        } else {
            // At max capacity - rate limit new tenants until cleanup runs
            return Err(RateLimitError {
                retry_after: Duration::from_secs(60),
                tenant_id,
                tokens_requested: n,
                tokens_available: 0.0,
            });
        };

        let available = bucket.available_tokens();
        if bucket.try_consume_n(n) {
            Ok(())
        } else {
            Err(RateLimitError {
                retry_after: bucket.wait_time_for_n(n),
                tenant_id,
                tokens_requested: n,
                tokens_available: available,
            })
        }
    }

    /// Get remaining tokens for a tenant
    pub async fn remaining(&self, tenant_id: Uuid) -> f64 {
        let mut buckets = self.buckets.write().await;
        if let Some(bucket) = buckets.get_mut(&tenant_id) {
            bucket.available_tokens()
        } else {
            self.config.burst_size as f64
        }
    }

    /// Reset rate limit for a tenant
    pub async fn reset(&self, tenant_id: Uuid) {
        let mut buckets = self.buckets.write().await;
        buckets.remove(&tenant_id);
    }

    /// Cleanup stale buckets (idle for too long)
    pub async fn cleanup(&self) {
        let mut buckets = self.buckets.write().await;
        let now = Instant::now();
        buckets.retain(|_, bucket| {
            now.duration_since(bucket.last_activity()) < self.config.cleanup_after
        });
    }

    /// Get the number of active tenant buckets
    pub async fn active_tenants(&self) -> usize {
        self.buckets.read().await.len()
    }

    /// Get statistics for a tenant
    pub async fn stats(&self, tenant_id: Uuid) -> Option<TenantRateLimitStats> {
        let mut buckets = self.buckets.write().await;
        buckets
            .get_mut(&tenant_id)
            .map(|bucket| TenantRateLimitStats {
                tenant_id,
                available_tokens: bucket.available_tokens(),
                max_tokens: self.config.burst_size as f64,
                refill_rate: self.config.requests_per_second,
                last_activity: bucket.last_activity(),
            })
    }

    /// Get configuration
    pub fn config(&self) -> &RateLimitConfig {
        &self.config
    }
}

/// Statistics for a tenant's rate limit
#[derive(Debug, Clone)]
pub struct TenantRateLimitStats {
    /// Tenant ID
    pub tenant_id: Uuid,
    /// Currently available tokens
    pub available_tokens: f64,
    /// Maximum tokens (burst size)
    pub max_tokens: f64,
    /// Token refill rate per second
    pub refill_rate: f64,
    /// Last activity time
    pub last_activity: Instant,
}

/// Global rate limiter for the entire service
///
/// Provides an additional layer of protection against abuse.
pub struct GlobalRateLimiter {
    /// Global token bucket
    bucket: Arc<RwLock<TokenBucket>>,
    /// Configuration
    config: RateLimitConfig,
}

impl GlobalRateLimiter {
    /// Create a new global rate limiter
    pub fn new(config: RateLimitConfig) -> Self {
        let bucket = TokenBucket::new(config.requests_per_second, config.burst_size);
        Self {
            bucket: Arc::new(RwLock::new(bucket)),
            config,
        }
    }

    /// Check if a request is allowed globally
    pub async fn check(&self) -> bool {
        if !self.config.enabled {
            return true;
        }
        self.bucket.write().await.try_consume()
    }

    /// Get remaining global tokens
    pub async fn remaining(&self) -> f64 {
        self.bucket.write().await.available_tokens()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_bucket_consume() {
        let mut bucket = TokenBucket::new(10.0, 10);

        // Should be able to consume burst size
        for _ in 0..10 {
            assert!(bucket.try_consume());
        }

        // Should fail after burst exhausted
        assert!(!bucket.try_consume());
    }

    #[test]
    fn test_token_bucket_consume_n() {
        let mut bucket = TokenBucket::new(10.0, 10);

        // Consume 5 at once
        assert!(bucket.try_consume_n(5));
        assert_eq!(bucket.available_tokens() as u32, 5);

        // Can't consume 6 more
        assert!(!bucket.try_consume_n(6));

        // But can consume 5
        assert!(bucket.try_consume_n(5));
    }

    #[test]
    fn test_token_bucket_refill() {
        let mut bucket = TokenBucket::new(10.0, 10);

        // Exhaust bucket
        for _ in 0..10 {
            bucket.try_consume();
        }
        assert!(bucket.available_tokens() < 1.0);

        // Wait a bit and check refill
        std::thread::sleep(Duration::from_millis(150));
        let tokens = bucket.available_tokens();
        assert!(tokens >= 1.0, "Expected >= 1.0 tokens, got {}", tokens);
    }

    #[test]
    fn test_token_bucket_wait_time() {
        let mut bucket = TokenBucket::new(10.0, 10);

        // Full bucket should have zero wait time
        assert_eq!(bucket.wait_time(), Duration::ZERO);

        // Exhaust bucket
        for _ in 0..10 {
            bucket.try_consume();
        }

        // Should have non-zero wait time
        let wait = bucket.wait_time();
        assert!(wait > Duration::ZERO);
        assert!(wait <= Duration::from_millis(100));
    }

    #[tokio::test]
    async fn test_tenant_rate_limiter() {
        let config = RateLimitConfig::new(5.0, 5);
        let limiter = TenantRateLimiter::new(config);

        let tenant_id = Uuid::new_v4();

        // First 5 requests should succeed
        for _ in 0..5 {
            assert!(limiter.check(tenant_id).await.is_ok());
        }

        // 6th request should be rate limited
        let result = limiter.check(tenant_id).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.tenant_id, tenant_id);
        assert!(err.retry_after > Duration::ZERO);
    }

    #[tokio::test]
    async fn test_tenant_rate_limiter_disabled() {
        let config = RateLimitConfig::disabled();
        let limiter = TenantRateLimiter::new(config);

        let tenant_id = Uuid::new_v4();

        // Should never be rate limited when disabled
        for _ in 0..100 {
            assert!(limiter.check(tenant_id).await.is_ok());
        }
    }

    #[tokio::test]
    async fn test_tenant_rate_limiter_reset() {
        let config = RateLimitConfig::new(5.0, 5);
        let limiter = TenantRateLimiter::new(config);

        let tenant_id = Uuid::new_v4();

        // Exhaust the bucket
        for _ in 0..5 {
            limiter.check(tenant_id).await.unwrap();
        }
        assert!(limiter.check(tenant_id).await.is_err());

        // Reset and try again
        limiter.reset(tenant_id).await;
        assert!(limiter.check(tenant_id).await.is_ok());
    }

    #[tokio::test]
    async fn test_tenant_rate_limiter_cleanup() {
        let mut config = RateLimitConfig::new(5.0, 5);
        config.cleanup_after = Duration::from_millis(50);
        let limiter = TenantRateLimiter::new(config);

        let tenant_id = Uuid::new_v4();
        limiter.check(tenant_id).await.unwrap();

        assert_eq!(limiter.active_tenants().await, 1);

        // Wait for cleanup threshold
        tokio::time::sleep(Duration::from_millis(100)).await;
        limiter.cleanup().await;

        assert_eq!(limiter.active_tenants().await, 0);
    }

    #[tokio::test]
    async fn test_tenant_rate_limiter_stats() {
        let config = RateLimitConfig::new(10.0, 10);
        let limiter = TenantRateLimiter::new(config);

        let tenant_id = Uuid::new_v4();

        // No stats before any activity
        assert!(limiter.stats(tenant_id).await.is_none());

        // Check once to create bucket
        limiter.check(tenant_id).await.unwrap();

        // Now we should have stats
        let stats = limiter.stats(tenant_id).await.unwrap();
        assert_eq!(stats.tenant_id, tenant_id);
        assert!(stats.available_tokens < 10.0);
        assert_eq!(stats.max_tokens, 10.0);
        assert_eq!(stats.refill_rate, 10.0);
    }

    #[tokio::test]
    async fn test_global_rate_limiter() {
        let config = RateLimitConfig::new(5.0, 5);
        let limiter = GlobalRateLimiter::new(config);

        // First 5 should pass
        for _ in 0..5 {
            assert!(limiter.check().await);
        }

        // 6th should fail
        assert!(!limiter.check().await);
    }

    #[test]
    fn test_rate_limit_config_presets() {
        let default = RateLimitConfig::default();
        assert!(default.enabled);
        assert_eq!(default.requests_per_second, 100.0);

        let permissive = RateLimitConfig::permissive();
        assert_eq!(permissive.requests_per_second, 1000.0);

        let strict = RateLimitConfig::strict();
        assert_eq!(strict.requests_per_second, 10.0);

        let disabled = RateLimitConfig::disabled();
        assert!(!disabled.enabled);
    }
}
