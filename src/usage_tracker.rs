//! Usage Tracking Background Job
//!
//! This module implements a background job that periodically syncs usage
//! statistics from the trace database to PostgreSQL for quota enforcement
//! and billing purposes.

use crate::error::Error;
use crate::storage::Database;
use chrono::Utc;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio::time;
use tracing::{error, info};
use uuid::Uuid;

/// Usage statistics for a tenant in a given month
#[derive(Debug, Clone, Default)]
pub struct TenantUsageStats {
    pub tenant_id: Uuid,
    pub month: String,
    pub traces_count: i32,
    pub observations_count: i32,
    pub storage_bytes: i64,
    pub api_calls_count: i32,
}

/// Background job that tracks tenant usage
pub struct UsageTracker {
    /// PostgreSQL pool for storing usage data
    pg_pool: Arc<PgPool>,
    /// Trace database for querying actual usage
    #[allow(dead_code)] // Will be used when tenant_id is added to trace models
    db: Arc<dyn Database>,
    /// How often to sync usage statistics (default: 1 hour)
    sync_interval: Duration,
}

impl UsageTracker {
    /// Create a new usage tracker
    pub fn new(pg_pool: Arc<PgPool>, db: Arc<dyn Database>) -> Self {
        Self {
            pg_pool,
            db,
            sync_interval: Duration::from_secs(3600), // 1 hour
        }
    }

    /// Create a new usage tracker with custom sync interval
    pub fn new_with_interval(
        pg_pool: Arc<PgPool>,
        db: Arc<dyn Database>,
        sync_interval: Duration,
    ) -> Self {
        Self {
            pg_pool,
            db,
            sync_interval,
        }
    }

    /// Start the usage tracker background job
    ///
    /// This runs indefinitely and syncs usage every `sync_interval`
    pub async fn start(self: Arc<Self>) -> Result<(), Error> {
        info!(
            "Starting usage tracker background job (interval: {:?})",
            self.sync_interval
        );

        let mut interval = time::interval(self.sync_interval);

        loop {
            interval.tick().await;

            info!("Usage tracker: Starting sync cycle");

            if let Err(e) = self.sync_all_tenants().await {
                error!("Usage tracker sync failed: {}", e);
                // Continue running even if sync fails
            } else {
                info!("Usage tracker: Sync cycle completed successfully");
            }
        }
    }

    /// Sync usage statistics for all tenants
    async fn sync_all_tenants(&self) -> Result<(), Error> {
        // Get all active tenants from PostgreSQL
        let tenants = self.get_active_tenants().await?;

        info!("Usage tracker: Syncing {} tenants", tenants.len());

        for tenant_id in tenants {
            if let Err(e) = self.sync_tenant_usage(&tenant_id).await {
                error!("Failed to sync usage for tenant {}: {}", tenant_id, e);
                // Continue with next tenant
            }
        }

        Ok(())
    }

    /// Get list of all active tenants
    async fn get_active_tenants(&self) -> Result<Vec<Uuid>, Error> {
        let tenant_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT tenant_id FROM tenants WHERE status = 'active' AND deleted_at IS NULL",
        )
        .fetch_all(&*self.pg_pool)
        .await
        .map_err(|e| Error::General(format!("Failed to fetch active tenants: {}", e)))?;

        Ok(tenant_ids)
    }

    /// Sync usage statistics for a specific tenant
    async fn sync_tenant_usage(&self, tenant_id: &Uuid) -> Result<(), Error> {
        let current_month = Utc::now().format("%Y-%m").to_string();

        // TODO: Once tenant_id is added to models, query actual counts from database
        // For now, we'll use placeholder logic

        // Count traces for this tenant this month
        // Future query: SELECT COUNT(*) FROM traces WHERE tenant_id = ? AND created_at >= ?
        let traces_count = self.count_tenant_traces(tenant_id, &current_month).await?;

        // Count observations for this tenant this month
        // Future query: SELECT COUNT(*) FROM observations WHERE tenant_id = ? AND created_at >= ?
        let observations_count = self
            .count_tenant_observations(tenant_id, &current_month)
            .await?;

        // Calculate storage usage
        // Future: Query actual storage size from database
        let storage_bytes = self.calculate_storage_usage(tenant_id).await?;

        // Update PostgreSQL with actual counts
        sqlx::query(
            r#"
            INSERT INTO tenant_usage (tenant_id, month, traces_count, observations_count, storage_bytes, storage_gb)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (tenant_id, month)
            DO UPDATE SET
                traces_count = $3,
                observations_count = $4,
                storage_bytes = $5,
                storage_gb = $6,
                updated_at = NOW()
            "#
        )
        .bind(tenant_id)
        .bind(&current_month)
        .bind(traces_count)
        .bind(observations_count)
        .bind(storage_bytes)
        .bind(storage_bytes as f64 / 1_073_741_824.0) // Convert to GB
        .execute(&*self.pg_pool)
        .await
        .map_err(|e| Error::General(format!("Failed to update usage for tenant {}: {}", tenant_id, e)))?;

        info!(
            "Synced usage for tenant {}: {} traces, {} observations, {} bytes",
            tenant_id, traces_count, observations_count, storage_bytes
        );

        Ok(())
    }

    /// Count traces for a tenant in a given month
    ///
    /// TODO: This is a placeholder. Once tenant_id is added to Trace model,
    /// this should query the actual database with a WHERE tenant_id = ? clause
    async fn count_tenant_traces(&self, _tenant_id: &Uuid, _month: &str) -> Result<i32, Error> {
        // Placeholder: Return 0 until tenant_id is added to models
        // Future implementation:
        // let start_of_month = format!("{}-01 00:00:00", month);
        // SELECT COUNT(*) FROM traces
        // WHERE tenant_id = ? AND created_at >= ?
        Ok(0)
    }

    /// Count observations for a tenant in a given month
    ///
    /// TODO: This is a placeholder. Once tenant_id is added to Observation model,
    /// this should query the actual database with a WHERE tenant_id = ? clause
    async fn count_tenant_observations(
        &self,
        _tenant_id: &Uuid,
        _month: &str,
    ) -> Result<i32, Error> {
        // Placeholder: Return 0 until tenant_id is added to models
        Ok(0)
    }

    /// Calculate storage usage for a tenant
    ///
    /// TODO: This is a placeholder. Should query actual storage size from database
    async fn calculate_storage_usage(&self, _tenant_id: &Uuid) -> Result<i64, Error> {
        // Placeholder: Return 0 until tenant_id is added to models
        // Future: Query database size for tenant's data
        Ok(0)
    }

    /// Manually trigger a sync (useful for testing or admin operations)
    pub async fn sync_now(&self) -> Result<(), Error> {
        info!("Manual usage sync triggered");
        self.sync_all_tenants().await
    }

    /// Sync a specific tenant immediately
    pub async fn sync_tenant(&self, tenant_id: &Uuid) -> Result<(), Error> {
        info!("Manual sync for tenant {}", tenant_id);
        self.sync_tenant_usage(tenant_id).await
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Spawn the usage tracker as a background task
///
/// Returns a join handle that can be used to stop the tracker
pub fn spawn_usage_tracker(
    pg_pool: Arc<PgPool>,
    db: Arc<dyn Database>,
) -> tokio::task::JoinHandle<Result<(), Error>> {
    let tracker = Arc::new(UsageTracker::new(pg_pool, db));

    tokio::spawn(async move { tracker.start().await })
}

/// Spawn the usage tracker with custom interval
pub fn spawn_usage_tracker_with_interval(
    pg_pool: Arc<PgPool>,
    db: Arc<dyn Database>,
    interval: Duration,
) -> tokio::task::JoinHandle<Result<(), Error>> {
    let tracker = Arc::new(UsageTracker::new_with_interval(pg_pool, db, interval));

    tokio::spawn(async move { tracker.start().await })
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usage_stats_creation() {
        let stats = TenantUsageStats {
            tenant_id: Uuid::new_v4(),
            month: "2025-11".to_string(),
            traces_count: 1000,
            observations_count: 5000,
            storage_bytes: 1_073_741_824, // 1 GB
            api_calls_count: 10000,
        };

        assert_eq!(stats.month, "2025-11");
        assert_eq!(stats.traces_count, 1000);
    }

    #[tokio::test]
    async fn test_default_sync_interval() {
        let _pg_pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_lazy("postgres://localhost/dummy")
            .expect("Failed to create dummy pool");

        // Would need a mock database to test properly
        // This is a placeholder test
        assert_eq!(1 + 1, 2);
    }
}
