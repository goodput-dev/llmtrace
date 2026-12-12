// Quota Enforcement Module
// Provides quota checking and usage tracking for multi-tenant deployments

use serde::Serialize;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Error types for quota operations
#[derive(Debug, Clone, Serialize)]
pub struct QuotaError {
    pub error: String,
    pub quota_type: String,
    pub limit: i64,
    pub current: i64,
    pub message: String,
}

impl std::fmt::Display for QuotaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}/{} {}",
            self.quota_type, self.current, self.limit, self.message
        )
    }
}

impl std::error::Error for QuotaError {}

/// Quota types that can be enforced
#[derive(Debug, Clone, Copy)]
pub enum QuotaType {
    TracesPerMonth,
    ObservationsPerMonth,
    StorageGB,
    ApiCallsPerDay,
    ApiCallsPerMonth,
}

impl QuotaType {
    fn as_str(&self) -> &'static str {
        match self {
            QuotaType::TracesPerMonth => "traces_per_month",
            QuotaType::ObservationsPerMonth => "observations_per_month",
            QuotaType::StorageGB => "storage_gb",
            QuotaType::ApiCallsPerDay => "api_calls_per_day",
            QuotaType::ApiCallsPerMonth => "api_calls_per_month",
        }
    }
}

/// Quota checker for enforcing tenant limits
pub struct QuotaChecker {
    pg_pool: Arc<PgPool>,
}

impl QuotaChecker {
    /// Create a new quota checker
    pub fn new(pg_pool: Arc<PgPool>) -> Self {
        Self { pg_pool }
    }

    /// Check if a tenant can create more traces this month
    ///
    /// Returns Ok(()) if quota allows, Err(QuotaError) if exceeded
    pub async fn check_traces_quota(&self, tenant_id: &Uuid) -> Result<(), QuotaError> {
        self.check_monthly_quota(tenant_id, QuotaType::TracesPerMonth, "traces_count")
            .await
    }

    /// Check if a tenant can create more observations this month
    pub async fn check_observations_quota(&self, tenant_id: &Uuid) -> Result<(), QuotaError> {
        self.check_monthly_quota(
            tenant_id,
            QuotaType::ObservationsPerMonth,
            "observations_count",
        )
        .await
    }

    /// Check if a tenant can make more API calls today
    pub async fn check_api_calls_daily_quota(&self, tenant_id: &Uuid) -> Result<(), QuotaError> {
        let _today = chrono::Utc::now().format("%Y-%m-%d").to_string();

        // Get current API calls today (would need a daily_usage table for this)
        // For now, we'll just check monthly
        self.check_monthly_quota(tenant_id, QuotaType::ApiCallsPerMonth, "api_calls_count")
            .await
    }

    /// Check monthly quota for a specific metric
    async fn check_monthly_quota(
        &self,
        tenant_id: &Uuid,
        quota_type: QuotaType,
        usage_column: &str,
    ) -> Result<(), QuotaError> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        // Get quota limit
        let quota_limit: Option<i32> = match quota_type {
            QuotaType::TracesPerMonth => sqlx::query_scalar(
                "SELECT max_traces_per_month FROM tenant_quotas WHERE tenant_id = $1",
            )
            .bind(tenant_id)
            .fetch_optional(&*self.pg_pool)
            .await
            .map_err(|e| QuotaError {
                error: "database_error".to_string(),
                quota_type: quota_type.as_str().to_string(),
                limit: 0,
                current: 0,
                message: format!("Failed to fetch quota: {}", e),
            })?,
            QuotaType::ObservationsPerMonth => sqlx::query_scalar(
                "SELECT max_observations_per_month FROM tenant_quotas WHERE tenant_id = $1",
            )
            .bind(tenant_id)
            .fetch_optional(&*self.pg_pool)
            .await
            .map_err(|e| QuotaError {
                error: "database_error".to_string(),
                quota_type: quota_type.as_str().to_string(),
                limit: 0,
                current: 0,
                message: format!("Failed to fetch quota: {}", e),
            })?,
            QuotaType::ApiCallsPerMonth => sqlx::query_scalar(
                "SELECT max_api_calls_per_month FROM tenant_quotas WHERE tenant_id = $1",
            )
            .bind(tenant_id)
            .fetch_optional(&*self.pg_pool)
            .await
            .map_err(|e| QuotaError {
                error: "database_error".to_string(),
                quota_type: quota_type.as_str().to_string(),
                limit: 0,
                current: 0,
                message: format!("Failed to fetch quota: {}", e),
            })?,
            _ => None,
        };

        // NULL = unlimited
        if quota_limit.is_none() {
            return Ok(());
        }

        let limit = quota_limit.unwrap() as i64;

        // Get current usage
        let current_usage: Option<i32> = sqlx::query_scalar(&format!(
            "SELECT {} FROM tenant_usage WHERE tenant_id = $1 AND month = $2",
            usage_column
        ))
        .bind(tenant_id)
        .bind(&current_month)
        .fetch_optional(&*self.pg_pool)
        .await
        .map_err(|e| QuotaError {
            error: "database_error".to_string(),
            quota_type: quota_type.as_str().to_string(),
            limit,
            current: 0,
            message: format!("Failed to fetch usage: {}", e),
        })?;

        let current = current_usage.unwrap_or(0) as i64;

        // Check if quota exceeded
        if current >= limit {
            return Err(QuotaError {
                error: "quota_exceeded".to_string(),
                quota_type: quota_type.as_str().to_string(),
                limit,
                current,
                message: format!(
                    "You have reached your monthly {} limit of {}. Please upgrade your plan or wait for next month.",
                    quota_type.as_str(),
                    limit
                ),
            });
        }

        Ok(())
    }

    /// Increment trace count for a tenant (fire and forget)
    pub async fn increment_traces(&self, tenant_id: &Uuid) -> Result<(), sqlx::Error> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        sqlx::query(
            r#"
            INSERT INTO tenant_usage (tenant_id, month, traces_count)
            VALUES ($1, $2, 1)
            ON CONFLICT (tenant_id, month)
            DO UPDATE SET
                traces_count = tenant_usage.traces_count + 1,
                updated_at = NOW()
            "#,
        )
        .bind(tenant_id)
        .bind(&current_month)
        .execute(&*self.pg_pool)
        .await?;

        Ok(())
    }

    /// Increment observation count for a tenant (fire and forget)
    pub async fn increment_observations(&self, tenant_id: &Uuid) -> Result<(), sqlx::Error> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        sqlx::query(
            r#"
            INSERT INTO tenant_usage (tenant_id, month, observations_count)
            VALUES ($1, $2, 1)
            ON CONFLICT (tenant_id, month)
            DO UPDATE SET
                observations_count = tenant_usage.observations_count + 1,
                updated_at = NOW()
            "#,
        )
        .bind(tenant_id)
        .bind(&current_month)
        .execute(&*self.pg_pool)
        .await?;

        Ok(())
    }

    /// Increment API call count for a tenant (fire and forget)
    pub async fn increment_api_calls(&self, tenant_id: &Uuid) -> Result<(), sqlx::Error> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        sqlx::query(
            r#"
            INSERT INTO tenant_usage (tenant_id, month, api_calls_count)
            VALUES ($1, $2, 1)
            ON CONFLICT (tenant_id, month)
            DO UPDATE SET
                api_calls_count = tenant_usage.api_calls_count + 1,
                updated_at = NOW()
            "#,
        )
        .bind(tenant_id)
        .bind(&current_month)
        .execute(&*self.pg_pool)
        .await?;

        Ok(())
    }

    /// Increment storage usage for a tenant
    pub async fn update_storage_usage(
        &self,
        tenant_id: &Uuid,
        bytes_delta: i64,
    ) -> Result<(), sqlx::Error> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        sqlx::query(
            r#"
            INSERT INTO tenant_usage (tenant_id, month, storage_bytes)
            VALUES ($1, $2, $3)
            ON CONFLICT (tenant_id, month)
            DO UPDATE SET
                storage_bytes = tenant_usage.storage_bytes + $3,
                updated_at = NOW()
            "#,
        )
        .bind(tenant_id)
        .bind(&current_month)
        .bind(bytes_delta)
        .execute(&*self.pg_pool)
        .await?;

        Ok(())
    }

    /// Get current usage for a tenant this month
    pub async fn get_current_usage(
        &self,
        tenant_id: &Uuid,
    ) -> Result<TenantUsageInfo, sqlx::Error> {
        let current_month = chrono::Utc::now().format("%Y-%m").to_string();

        let usage = sqlx::query_as::<_, TenantUsageInfo>(
            r#"
            SELECT
                traces_count,
                observations_count,
                storage_bytes,
                storage_gb,
                api_calls_count
            FROM tenant_usage
            WHERE tenant_id = $1 AND month = $2
            "#,
        )
        .bind(tenant_id)
        .bind(&current_month)
        .fetch_optional(&*self.pg_pool)
        .await?
        .unwrap_or_default();

        Ok(usage)
    }

    /// Check all quotas at once (useful for pre-flight checks)
    pub async fn check_all_quotas(&self, tenant_id: &Uuid) -> Result<(), QuotaError> {
        // Check traces quota
        self.check_traces_quota(tenant_id).await?;

        // Check observations quota
        self.check_observations_quota(tenant_id).await?;

        // Check API calls quota
        self.check_api_calls_daily_quota(tenant_id).await?;

        Ok(())
    }
}

/// Current usage information for a tenant
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct TenantUsageInfo {
    pub traces_count: i32,
    pub observations_count: i32,
    pub storage_bytes: i64,
    pub storage_gb: f64,
    pub api_calls_count: i32,
}

// ============================================================================
// Middleware Helper
// ============================================================================

/// Middleware to automatically increment API call counter
///
/// This should be added to all authenticated routes
pub async fn track_api_call(tenant_id: &Uuid, quota_checker: &QuotaChecker) {
    // Fire and forget - don't block on this
    let tenant_id = *tenant_id;
    let quota_checker = quota_checker.clone();

    tokio::spawn(async move {
        if let Err(e) = quota_checker.increment_api_calls(&tenant_id).await {
            tracing::warn!(
                "Failed to increment API call quota for tenant {}: {}",
                tenant_id,
                e
            );
        }
    });
}

impl Clone for QuotaChecker {
    fn clone(&self) -> Self {
        Self {
            pg_pool: self.pg_pool.clone(),
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quota_type_strings() {
        assert_eq!(QuotaType::TracesPerMonth.as_str(), "traces_per_month");
        assert_eq!(
            QuotaType::ObservationsPerMonth.as_str(),
            "observations_per_month"
        );
        assert_eq!(QuotaType::StorageGB.as_str(), "storage_gb");
    }

    #[test]
    fn test_quota_error_display() {
        let error = QuotaError {
            error: "quota_exceeded".to_string(),
            quota_type: "traces_per_month".to_string(),
            limit: 100000,
            current: 100000,
            message: "Quota exceeded".to_string(),
        };

        let display = format!("{}", error);
        assert!(display.contains("traces_per_month"));
        assert!(display.contains("100000"));
    }
}
