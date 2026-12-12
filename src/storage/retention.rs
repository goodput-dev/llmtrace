//! Data retention policy implementation
//!
//! Provides automatic data lifecycle management with soft delete and hard delete policies.

use crate::error::Error;
use crate::models::DeletionReason;
use crate::storage::Database;
use chrono::{Duration, Utc};
use std::sync::Arc;

/// Retention policy configuration
#[derive(Debug, Clone)]
pub struct RetentionPolicy {
    /// How many days to keep data before soft delete (None = never soft delete)
    pub soft_delete_after_days: Option<u32>,

    /// How many days to keep soft-deleted data before hard delete
    pub hard_delete_after_days: u32,

    /// Exemptions from retention policy
    pub exemptions: Vec<RetentionExemption>,

    /// Whether retention is enabled
    pub enabled: bool,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            soft_delete_after_days: Some(90), // 90 days
            hard_delete_after_days: 30,       // 30 days after soft delete
            exemptions: vec![RetentionExemption::Bookmarked],
            enabled: true,
        }
    }
}

/// Exemptions from retention policy
#[derive(Debug, Clone)]
pub enum RetentionExemption {
    /// Never delete bookmarked traces
    Bookmarked,

    /// Keep traces with errors longer
    HasErrors { keep_days: u32 },

    /// Keep high-cost traces for cost analysis
    HighCost { threshold: f64, keep_days: u32 },

    /// Keep traces from specific environment longer
    Environment { name: String, keep_days: u32 },

    /// Keep traces for specific user longer
    User { user_id: String, keep_days: u32 },
}

/// Statistics from retention policy application
#[derive(Debug, Default)]
pub struct RetentionStats {
    /// Number of traces soft-deleted
    pub traces_soft_deleted: u64,

    /// Number of observations soft-deleted
    pub observations_soft_deleted: u64,

    /// Number of traces hard-deleted
    pub traces_hard_deleted: u64,

    /// Number of observations hard-deleted
    pub observations_hard_deleted: u64,

    /// Number of traces exempted from deletion
    pub traces_exempted: u64,

    /// Bytes freed (estimated)
    pub bytes_freed: u64,

    /// Execution time in milliseconds
    pub execution_time_ms: u64,

    /// Timestamp when retention job ran
    pub executed_at: chrono::DateTime<Utc>,

    /// Any errors encountered (non-fatal)
    pub errors: Vec<String>,
}

impl RetentionStats {
    /// Create new empty stats
    pub fn new() -> Self {
        Self {
            traces_soft_deleted: 0,
            observations_soft_deleted: 0,
            traces_hard_deleted: 0,
            observations_hard_deleted: 0,
            traces_exempted: 0,
            bytes_freed: 0,
            execution_time_ms: 0,
            executed_at: Utc::now(),
            errors: Vec::new(),
        }
    }

    /// Get total deletions (soft + hard)
    pub fn total_deletions(&self) -> u64 {
        self.traces_soft_deleted
            + self.traces_hard_deleted
            + self.observations_soft_deleted
            + self.observations_hard_deleted
    }

    /// Check if retention job was successful
    pub fn is_successful(&self) -> bool {
        self.errors.is_empty()
    }

    /// Get summary string for logging
    pub fn summary(&self) -> String {
        format!(
            "Retention: {} traces soft-deleted, {} hard-deleted, {} exempted, {} observations soft-deleted, {} hard-deleted ({} total ops) in {}ms",
            self.traces_soft_deleted,
            self.traces_hard_deleted,
            self.traces_exempted,
            self.observations_soft_deleted,
            self.observations_hard_deleted,
            self.total_deletions(),
            self.execution_time_ms
        )
    }
}

/// Retention policy executor
pub struct RetentionExecutor {
    database: Arc<dyn Database>,
    policy: RetentionPolicy,
}

impl RetentionExecutor {
    /// Create a new retention executor
    pub fn new(database: Arc<dyn Database>, policy: RetentionPolicy) -> Self {
        Self { database, policy }
    }

    /// Apply retention policy
    pub async fn apply(&self) -> Result<RetentionStats, Error> {
        use std::time::Instant;

        let start_time = Instant::now();

        if !self.policy.enabled {
            return Ok(RetentionStats::default());
        }

        let mut stats = RetentionStats::new();
        stats.executed_at = Utc::now();

        // Step 1: Soft delete old traces
        if let Some(days) = self.policy.soft_delete_after_days {
            stats.traces_soft_deleted = self.soft_delete_old_traces(days).await?;
        }

        // Step 2: Hard delete soft-deleted traces
        stats.traces_hard_deleted = self.hard_delete_old_traces().await?;

        // Record execution time
        stats.execution_time_ms = start_time.elapsed().as_millis() as u64;

        Ok(stats)
    }

    /// Soft delete traces older than threshold
    async fn soft_delete_old_traces(&self, days: u32) -> Result<u64, Error> {
        let cutoff = Utc::now() - Duration::days(days as i64);

        // Get traces older than cutoff
        let traces = self
            .database
            .search_traces(
                None,         // error
                None,         // min_cost
                None,         // max_cost
                None,         // tags
                None,         // environment
                None,         // user_id
                None,         // session_id
                None,         // start_time
                Some(cutoff), // end_time
                Some(10000),  // limit - process in batches
            )
            .await?;

        let mut count = 0;

        for trace in traces {
            // Check if already deleted
            if trace.deleted_at.is_some() {
                continue;
            }

            // Check exemptions
            if self.is_exempt(&trace).await {
                continue;
            }

            // Soft delete
            self.database
                .soft_delete_trace(&trace.id, "system", DeletionReason::RetentionPolicy)
                .await?;

            count += 1;
        }

        Ok(count)
    }

    /// Hard delete soft-deleted traces older than threshold
    async fn hard_delete_old_traces(&self) -> Result<u64, Error> {
        let cutoff = Utc::now() - Duration::days(self.policy.hard_delete_after_days as i64);

        // Get soft-deleted traces older than cutoff
        let traces = self
            .database
            .get_deleted_traces(cutoff, Some(10000))
            .await?;

        let mut count = 0;

        for trace in traces {
            // Hard delete
            self.database.hard_delete_trace(&trace.id).await?;
            count += 1;
        }

        Ok(count)
    }

    /// Check if a trace is exempt from retention policy
    async fn is_exempt(&self, trace: &crate::models::Trace) -> bool {
        for exemption in &self.policy.exemptions {
            match exemption {
                RetentionExemption::Bookmarked => {
                    if trace.bookmarked.unwrap_or(false) {
                        return true;
                    }
                }
                RetentionExemption::Environment { name, .. } => {
                    if trace.environment.as_ref() == Some(name) {
                        return true;
                    }
                }
                RetentionExemption::User { user_id, .. } => {
                    if trace.user_id.as_ref() == Some(user_id) {
                        return true;
                    }
                }
                RetentionExemption::HasErrors { keep_days } => {
                    // Simple check: if trace has "error" tag, it's considered an error
                    // TODO: Improve by querying observations for error status
                    if let Some(tags) = &trace.tags {
                        if tags.iter().any(|t| t.to_lowercase().contains("error")) {
                            // Check if trace is older than keep_days
                            if let Some(ts) = trace.timestamp {
                                let age_days = (Utc::now() - ts).num_days();
                                if age_days < *keep_days as i64 {
                                    return true;
                                }
                            }
                        }
                    }
                }
                RetentionExemption::HighCost {
                    threshold,
                    keep_days,
                } => {
                    // Calculate total cost from observations
                    if let Ok(observations) =
                        self.database.get_observations_by_trace_id(&trace.id).await
                    {
                        let total_cost: f64 =
                            observations.iter().filter_map(|obs| obs.total_cost).sum();

                        // If cost exceeds threshold, check if within keep_days
                        if total_cost >= *threshold {
                            if let Some(ts) = trace.timestamp {
                                let age_days = (Utc::now() - ts).num_days();
                                if age_days < *keep_days as i64 {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
        }

        false
    }
}

/// Retention policy scheduler
pub struct RetentionScheduler {
    executor: Arc<RetentionExecutor>,
    interval: Duration,
}

impl RetentionScheduler {
    /// Create a new retention scheduler
    pub fn new(executor: Arc<RetentionExecutor>, interval_hours: u32) -> Self {
        Self {
            executor,
            interval: Duration::hours(interval_hours as i64),
        }
    }

    /// Run the scheduler (blocks until stopped)
    pub async fn run(&self) -> Result<(), Error> {
        loop {
            // Sleep for interval (default to 1 hour if conversion fails)
            let sleep_duration = self
                .interval
                .to_std()
                .unwrap_or(std::time::Duration::from_secs(3600));
            tokio::time::sleep(sleep_duration).await;

            // Apply retention policy
            match self.executor.apply().await {
                Ok(stats) => {
                    println!(
                        "Retention policy applied: soft_deleted={}, hard_deleted={}",
                        stats.traces_soft_deleted, stats.traces_hard_deleted
                    );
                }
                Err(e) => {
                    eprintln!("Retention policy error: {}", e);
                }
            }
        }
    }

    /// Run once (for testing or manual execution)
    pub async fn run_once(&self) -> Result<RetentionStats, Error> {
        self.executor.apply().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retention_policy_default() {
        let policy = RetentionPolicy::default();
        assert_eq!(policy.soft_delete_after_days, Some(90));
        assert_eq!(policy.hard_delete_after_days, 30);
        assert!(policy.enabled);
    }

    #[test]
    fn test_exemption_types() {
        let exemptions = [
            RetentionExemption::Bookmarked,
            RetentionExemption::HasErrors { keep_days: 180 },
            RetentionExemption::HighCost {
                threshold: 10.0,
                keep_days: 365,
            },
        ];

        assert_eq!(exemptions.len(), 3);
    }
}
