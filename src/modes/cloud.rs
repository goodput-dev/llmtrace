//! Cloud Collector Mode Implementation
//!
//! Cloud mode runs a multi-tenant collector that receives traces from agents
//! or clients via TLS/TCP and stores them in an abstract storage backend.
//!
//! ## Architecture
//!
//! ```text
//! Client/Agent → TCP/TLS → Auth Middleware → Rate Limit → Quota Check → Storage
//! ```

use crate::error::Error;
use crate::modes::cloud_middleware::{
    AuthMiddleware, MiddlewareChain, QuotaMiddleware, RateLimitMiddleware,
};
use crate::quota::QuotaChecker;
use crate::rate_limit::{RateLimitConfig, TenantRateLimiter};
use crate::storage::Database;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

/// Configuration for cloud collector mode
#[derive(Debug, Clone)]
pub struct CloudModeConfig {
    /// TCP URL to listen on (e.g., tcp://0.0.0.0:9001)
    pub listen_url: String,
    /// Storage connection string (e.g., clickhouse://localhost:9000/llmtrace)
    pub storage_url: String,
    /// Storage type (clickhouse, postgres, s3, hybrid)
    pub storage_type: String,
    /// PostgreSQL connection string for tenant metadata
    pub postgres_url: String,
    /// HTTP port for UI
    pub ui_port: u16,
    /// Enable authentication
    pub auth_enabled: bool,
    /// Optional TLS configuration
    pub tls_config: Option<TlsConfig>,
    /// Optional plugins directory
    pub plugins_dir: Option<String>,
    /// Optional plugins manifest
    pub plugins_manifest: Option<String>,
    /// Rate limiting configuration
    pub rate_limit: RateLimitConfig,
    /// Graceful shutdown timeout in seconds
    pub shutdown_timeout_secs: u64,
    /// Maximum concurrent connections
    pub max_connections: usize,
}

#[derive(Debug, Clone)]
pub struct TlsConfig {
    pub cert_path: String,
    pub key_path: String,
    pub ca_path: Option<String>,
}

impl Default for CloudModeConfig {
    fn default() -> Self {
        Self {
            listen_url: "tcp://0.0.0.0:9001".to_string(),
            storage_url: "clickhouse://localhost:9000/llmtrace".to_string(),
            storage_type: "clickhouse".to_string(),
            postgres_url: "postgres://localhost/llmtrace_tenants".to_string(),
            ui_port: 8080,
            auth_enabled: true,
            tls_config: None,
            plugins_dir: None,
            plugins_manifest: None,
            rate_limit: RateLimitConfig::default(),
            shutdown_timeout_secs: 30,
            max_connections: 10000,
        }
    }
}

/// Cloud collector mode runner
pub struct CloudMode {
    config: CloudModeConfig,
    storage: Option<Arc<dyn Database>>,
    pg_pool: Option<Arc<sqlx::PgPool>>,
    usage_tracker_handle: Option<tokio::task::JoinHandle<Result<(), Error>>>,
    /// Rate limiter for tenant throttling
    rate_limiter: Option<Arc<TenantRateLimiter>>,
    /// Middleware chain for request processing
    middleware_chain: Option<MiddlewareChain>,
    /// Shutdown signal sender
    shutdown_tx: Option<broadcast::Sender<()>>,
}

impl CloudMode {
    /// Create a new cloud mode instance
    pub fn new(config: CloudModeConfig) -> Self {
        Self {
            config,
            storage: None,
            pg_pool: None,
            usage_tracker_handle: None,
            rate_limiter: None,
            middleware_chain: None,
            shutdown_tx: None,
        }
    }

    /// Start cloud mode
    pub async fn start(&mut self) -> Result<(), Error> {
        println!("🚀 Starting LLMTrace in Cloud Collector Mode");
        println!("   Listen:  {}", self.config.listen_url);
        println!(
            "   Storage: {} ({})",
            self.config.storage_url, self.config.storage_type
        );
        println!("   Postgres: {}", self.config.postgres_url);
        println!("   UI:      http://0.0.0.0:{}", self.config.ui_port);
        println!(
            "   Auth:    {}",
            if self.config.auth_enabled {
                "enabled"
            } else {
                "disabled"
            }
        );

        // Initialize PostgreSQL connection pool for tenant metadata
        if self.config.auth_enabled {
            println!("   Connecting to PostgreSQL for tenant authentication...");
            let pg_pool = sqlx::postgres::PgPoolOptions::new()
                .max_connections(20)
                .connect(&self.config.postgres_url)
                .await
                .map_err(|e| Error::General(format!("Failed to connect to PostgreSQL: {}", e)))?;

            self.pg_pool = Some(Arc::new(pg_pool));
            println!("   ✅ PostgreSQL connection established");
        }

        // Initialize storage backend based on storage_type
        use crate::storage::Db;
        let db = Arc::new(Db::open(&self.config.storage_type, &self.config.storage_url).await?);
        self.storage = Some(db.clone());

        // Start usage tracker if authentication is enabled
        if self.config.auth_enabled && self.pg_pool.is_some() {
            use crate::usage_tracker::spawn_usage_tracker;
            println!("   📊 Starting usage tracker background job");

            let handle = spawn_usage_tracker(
                self.pg_pool.clone().unwrap(),
                db.clone() as Arc<dyn crate::storage::Database>,
            );
            self.usage_tracker_handle = Some(handle);
        }

        // Initialize rate limiter
        println!(
            "   ⏱️  Initializing rate limiter ({} req/s, burst {})",
            self.config.rate_limit.requests_per_second, self.config.rate_limit.burst_size
        );
        let rate_limiter = Arc::new(TenantRateLimiter::new(self.config.rate_limit.clone()));
        self.rate_limiter = Some(rate_limiter.clone());

        // Initialize middleware chain if authentication is enabled
        if self.config.auth_enabled && self.pg_pool.is_some() {
            println!("   🔗 Building middleware chain (auth → rate_limit → quota)");
            let pg_pool = self.pg_pool.clone().unwrap();

            // Create quota checker
            let quota_checker = Arc::new(QuotaChecker::new(pg_pool.clone()));

            // Build middleware chain
            let middleware_chain = MiddlewareChain::new()
                .add(AuthMiddleware::new(pg_pool.clone()))
                .add(RateLimitMiddleware::new(rate_limiter.clone()))
                .add(QuotaMiddleware::new(quota_checker));

            self.middleware_chain = Some(middleware_chain);
            println!("   ✅ Middleware chain initialized");
        }

        // Initialize shutdown signal
        let (shutdown_tx, _) = broadcast::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx);

        // Start Production UI server
        if self.config.ui_port > 0 {
            use crate::production_ui::ProductionUI;

            let ui = if self.config.auth_enabled && self.pg_pool.is_some() {
                // Create UI with authentication
                println!("   🔐 Starting Production UI with multi-tenancy enabled");
                ProductionUI::new_with_auth(
                    self.config.ui_port,
                    db.clone(),
                    self.pg_pool.clone().unwrap(),
                )
                .await?
            } else {
                // Create UI without authentication (local mode)
                println!("   ⚠️  Starting Production UI without authentication");
                ProductionUI::new(self.config.ui_port, db.clone()).await?
            };

            println!("\n✨ Cloud collector is ready!");
            println!("   Agents can connect to: {}", self.config.listen_url);
            println!(
                "   Production UI available at: http://0.0.0.0:{}",
                self.config.ui_port
            );
            if self.config.auth_enabled {
                println!("   🔐 Authentication: ENABLED");
                println!(
                    "   📊 Admin API available at: http://0.0.0.0:{}/admin",
                    self.config.ui_port
                );
                println!("   🔑 API endpoints require Bearer token authentication");
            } else {
                println!("   ⚠️  Authentication: DISABLED (development mode)");
            }
            println!("\n   Press Ctrl+C to stop\n");

            // Run UI server (this blocks)
            ui.start().await?;
        } else {
            println!("\n✨ Cloud collector is ready (UI disabled)!");
            println!("   Agents can connect to: {}\n", self.config.listen_url);
            println!("   Press Ctrl+C to stop\n");

            // Keep running
            tokio::signal::ctrl_c()
                .await
                .map_err(|e| Error::General(format!("Signal error: {}", e)))?;
        }

        Ok(())
    }

    /// Stop cloud mode gracefully
    pub async fn stop(&mut self) -> Result<(), Error> {
        println!("⏳ Stopping cloud collector...");

        // Send shutdown signal
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(());
            println!("   📤 Shutdown signal sent");
        }

        // Wait for usage tracker to finish
        if let Some(handle) = self.usage_tracker_handle.take() {
            println!("   ⏳ Waiting for usage tracker to finish...");
            let timeout = Duration::from_secs(self.config.shutdown_timeout_secs);
            match tokio::time::timeout(timeout, handle).await {
                Ok(Ok(Ok(()))) => println!("   ✅ Usage tracker stopped"),
                Ok(Ok(Err(e))) => println!("   ⚠️  Usage tracker error: {}", e),
                Ok(Err(e)) => println!("   ⚠️  Usage tracker join error: {}", e),
                Err(_) => println!("   ⚠️  Usage tracker shutdown timeout"),
            }
        }

        // Flush storage
        if let Some(storage) = &self.storage {
            println!("   💾 Flushing storage...");
            if let Err(e) = storage.flush().await {
                println!("   ⚠️  Storage flush error: {}", e);
            } else {
                println!("   ✅ Storage flushed");
            }

            // Close storage
            println!("   🔌 Closing storage connection...");
            if let Err(e) = storage.close().await {
                println!("   ⚠️  Storage close error: {}", e);
            } else {
                println!("   ✅ Storage closed");
            }
        }

        // Clear state
        self.storage = None;
        self.pg_pool = None;
        self.rate_limiter = None;
        self.middleware_chain = None;
        self.shutdown_tx = None;

        println!("✅ Cloud collector stopped");
        Ok(())
    }

    /// Get the middleware chain for processing requests
    pub fn middleware_chain(&self) -> Option<&MiddlewareChain> {
        self.middleware_chain.as_ref()
    }

    /// Get the rate limiter
    pub fn rate_limiter(&self) -> Option<&Arc<TenantRateLimiter>> {
        self.rate_limiter.as_ref()
    }

    /// Subscribe to shutdown signal
    pub fn subscribe_shutdown(&self) -> Option<broadcast::Receiver<()>> {
        self.shutdown_tx.as_ref().map(|tx| tx.subscribe())
    }

    /// Authenticate a request
    #[allow(dead_code)] // Part of planned cloud mode implementation
    async fn authenticate(&self, _project_id: &str, _api_key: &str) -> Result<bool, Error> {
        if !self.config.auth_enabled {
            return Ok(true);
        }

        // TODO: Implement actual authentication
        // - Check API key against database
        // - Verify project access
        // - Check rate limits

        Ok(false)
    }

    /// Route request to correct project
    #[allow(dead_code)] // Part of planned cloud mode implementation
    async fn route_to_project(&self, _project_id: &str) -> Result<(), Error> {
        // TODO: Implement multi-tenant routing
        // - Isolate data by project_id
        // - Check project quotas
        // - Apply project-specific settings

        Ok(())
    }
}

impl Drop for CloudMode {
    fn drop(&mut self) {
        // Send shutdown signal if available
        if let Some(ref tx) = self.shutdown_tx {
            let _ = tx.send(());
        }

        // Abort any running background tasks
        if let Some(handle) = self.usage_tracker_handle.take() {
            if !handle.is_finished() {
                handle.abort();
                eprintln!("CloudMode dropped - usage tracker task aborted");
            }
        }
    }
}
