//! DuckDB cache manager implementation
//!
//! This module provides a DuckDB-based cache for the hybrid storage architecture.
//! It implements the CacheManager trait and provides fast local queries.

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};
use crate::storage::cache_manager::CacheManager;
use crate::storage::cache_metadata::{CacheEntityType, CacheEntry, CacheMetadata, CacheStats};
use crate::storage::duckdb_impl::DuckDBDatabase;
use crate::storage::hybrid_config::{CacheEvictionStrategy, HybridStorageConfig};
use crate::storage::traits::Database;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::RwLock;

/// DuckDB-based cache manager
pub struct DuckDBCacheManager {
    /// Underlying DuckDB database
    db: Arc<DuckDBDatabase>,
    /// Cache metadata tracker
    metadata: Arc<RwLock<CacheMetadata>>,
    /// Configuration
    config: HybridStorageConfig,
    /// S3 extension initialized flag
    s3_extension_initialized: Arc<RwLock<bool>>,
}

impl DuckDBCacheManager {
    /// Create a new DuckDB cache manager
    pub fn new(config: HybridStorageConfig) -> Result<Self, Error> {
        let db = DuckDBDatabase::new(&config.cache_path)?;

        let (max_size, ttl) = match &config.eviction_strategy {
            CacheEvictionStrategy::TimeToLive { ttl_hours } => (u64::MAX, Some(*ttl_hours)),
            CacheEvictionStrategy::MaxSize { max_size_bytes } => (*max_size_bytes, None),
            CacheEvictionStrategy::Combined {
                ttl_hours,
                max_size_bytes,
            } => (*max_size_bytes, Some(*ttl_hours)),
        };

        let metadata = CacheMetadata::new(max_size, ttl);

        Ok(Self {
            db: Arc::new(db),
            metadata: Arc::new(RwLock::new(metadata)),
            config,
            s3_extension_initialized: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize DuckDB S3 extension for federated queries
    pub async fn init_s3_extension(&self) -> Result<(), Error> {
        let mut initialized = self.s3_extension_initialized.write().await;
        if *initialized {
            return Ok(());
        }

        if !self.config.enable_s3_extension {
            return Ok(());
        }

        // Install and load httpfs extension
        self.db.execute("INSTALL httpfs").await?;
        self.db.execute("LOAD httpfs").await?;

        // Configure S3 credentials if provided
        if let Some(access_key) = &self.config.s3_access_key_id {
            self.db
                .execute(&format!("SET s3_access_key_id='{}'", access_key))
                .await?;
        }
        if let Some(secret_key) = &self.config.s3_secret_access_key {
            self.db
                .execute(&format!("SET s3_secret_access_key='{}'", secret_key))
                .await?;
        }
        self.db
            .execute(&format!("SET s3_region='{}'", self.config.s3_region))
            .await?;

        if let Some(endpoint) = &self.config.s3_endpoint {
            self.db
                .execute(&format!("SET s3_endpoint='{}'", endpoint))
                .await?;
            self.db.execute("SET s3_url_style='path'").await?;
        }

        *initialized = true;
        Ok(())
    }

    /// Get the underlying DuckDB database
    pub fn database(&self) -> &Arc<DuckDBDatabase> {
        &self.db
    }

    /// Estimate size of a trace in bytes
    fn estimate_trace_size(trace: &Trace) -> u64 {
        let mut size = 200u64; // Base overhead

        if let Some(name) = &trace.name {
            size += name.len() as u64;
        }
        if let Some(input) = &trace.input {
            size += input.to_string().len() as u64;
        }
        if let Some(output) = &trace.output {
            size += output.to_string().len() as u64;
        }
        if let Some(metadata) = &trace.metadata {
            size += serde_json::to_string(metadata)
                .map(|s| s.len())
                .unwrap_or(0) as u64;
        }
        if let Some(tags) = &trace.tags {
            size += tags.iter().map(|t| t.len() as u64).sum::<u64>();
        }

        size
    }

    /// Estimate size of an observation in bytes
    fn estimate_observation_size(observation: &Observation) -> u64 {
        let mut size = 400u64; // Base overhead (observations have more fields)

        if let Some(name) = &observation.name {
            size += name.len() as u64;
        }
        if let Some(input) = &observation.input {
            size += input.to_string().len() as u64;
        }
        if let Some(output) = &observation.output {
            size += output.to_string().len() as u64;
        }
        // metadata is HashMap, not Option
        if !observation.metadata.is_empty() {
            size += serde_json::to_string(&observation.metadata)
                .map(|s| s.len())
                .unwrap_or(0) as u64;
        }
        if let Some(model) = &observation.model {
            size += model.len() as u64;
        }

        size
    }

    /// Add entry to metadata tracking
    async fn track_entry(&self, entry: CacheEntry) {
        let mut metadata = self.metadata.write().await;
        metadata.add_entry(entry);
    }

    /// Remove entry from metadata tracking
    async fn untrack_entry(&self, id: &str) {
        let mut metadata = self.metadata.write().await;
        metadata.remove_entry(id);
    }
}

#[async_trait]
impl CacheManager for DuckDBCacheManager {
    // ============================================================================
    // Cache Population
    // ============================================================================

    async fn cache_trace(&self, trace: &Trace) -> Result<(), Error> {
        // Store in DuckDB
        self.db.store_trace(trace).await?;

        // Track in metadata
        let size = Self::estimate_trace_size(trace);
        let entry = CacheEntry::new(
            trace.id.clone(),
            CacheEntityType::Trace,
            trace.timestamp.unwrap_or_else(Utc::now),
            size,
            trace.project_id.clone(),
        );
        self.track_entry(entry).await;

        // Check if eviction needed
        if self.needs_eviction().await {
            self.evict().await?;
        }

        Ok(())
    }

    async fn cache_traces(&self, traces: &[Trace]) -> Result<(), Error> {
        for trace in traces {
            self.cache_trace(trace).await?;
        }
        Ok(())
    }

    async fn cache_observation(&self, observation: &Observation) -> Result<(), Error> {
        // Store in DuckDB
        self.db.store_observation(observation).await?;

        // Track in metadata
        let size = Self::estimate_observation_size(observation);
        let entry = CacheEntry::new(
            observation.id.clone(),
            CacheEntityType::Observation,
            observation.start_time,
            size,
            Some(observation.project_id.clone()),
        );
        self.track_entry(entry).await;

        // Check if eviction needed
        if self.needs_eviction().await {
            self.evict().await?;
        }

        Ok(())
    }

    async fn cache_observations(&self, observations: &[Observation]) -> Result<(), Error> {
        for observation in observations {
            self.cache_observation(observation).await?;
        }
        Ok(())
    }

    async fn cache_score(&self, score: &Score) -> Result<(), Error> {
        self.db.store_score(score).await?;
        // Scores are small, minimal tracking needed
        Ok(())
    }

    async fn cache_scores(&self, scores: &[Score]) -> Result<(), Error> {
        for score in scores {
            self.cache_score(score).await?;
        }
        Ok(())
    }

    async fn cache_session(&self, session: &Session) -> Result<(), Error> {
        self.db.store_session(session).await?;
        // Sessions are small, minimal tracking needed
        Ok(())
    }

    async fn cache_sessions(&self, sessions: &[Session]) -> Result<(), Error> {
        for session in sessions {
            self.cache_session(session).await?;
        }
        Ok(())
    }

    // ============================================================================
    // Cache Queries
    // ============================================================================

    async fn is_trace_cached(&self, trace_id: &str) -> bool {
        let metadata = self.metadata.read().await;
        metadata.is_cached(trace_id)
    }

    async fn is_observation_cached(&self, observation_id: &str) -> bool {
        let metadata = self.metadata.read().await;
        metadata.is_cached(observation_id)
    }

    async fn is_trace_time_range_cached(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> bool {
        let metadata = self.metadata.read().await;
        metadata.is_time_range_cached(CacheEntityType::Trace, start, end)
    }

    async fn is_observation_time_range_cached(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> bool {
        let metadata = self.metadata.read().await;
        metadata.is_time_range_cached(CacheEntityType::Observation, start, end)
    }

    async fn get_cached_trace(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        if !self.is_trace_cached(trace_id).await {
            let mut metadata = self.metadata.write().await;
            metadata.record_miss();
            return Ok(None);
        }

        let mut metadata = self.metadata.write().await;
        metadata.get_entry(trace_id); // Records hit
        drop(metadata);

        self.db.get_trace_by_id(trace_id).await
    }

    async fn get_cached_observation(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        if !self.is_observation_cached(observation_id).await {
            let mut metadata = self.metadata.write().await;
            metadata.record_miss();
            return Ok(None);
        }

        let mut metadata = self.metadata.write().await;
        metadata.get_entry(observation_id); // Records hit
        drop(metadata);

        self.db.get_observation_by_id(observation_id).await
    }

    async fn get_cached_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        self.db.get_observations_by_trace_id(trace_id).await
    }

    async fn search_cached_traces(
        &self,
        error: Option<bool>,
        min_cost: Option<f64>,
        max_cost: Option<f64>,
        tags: Option<Vec<String>>,
        environment: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        self.db
            .search_traces(
                error,
                min_cost,
                max_cost,
                tags,
                environment,
                user_id,
                session_id,
                start_time,
                end_time,
                limit,
            )
            .await
    }

    async fn search_cached_observations(
        &self,
        trace_id: Option<String>,
        error: Option<bool>,
        min_cost: Option<f64>,
        max_cost: Option<f64>,
        min_latency: Option<f64>,
        max_latency: Option<f64>,
        model: Option<String>,
        observation_type: Option<String>,
        environment: Option<String>,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        self.db
            .search_observations(
                trace_id,
                error,
                min_cost,
                max_cost,
                min_latency,
                max_latency,
                model,
                observation_type,
                environment,
                start_time,
                end_time,
                limit,
            )
            .await
    }

    // ============================================================================
    // Cache Eviction
    // ============================================================================

    async fn evict(&self) -> Result<u64, Error> {
        let mut metadata = self.metadata.write().await;

        if !metadata.needs_eviction() {
            return Ok(0);
        }

        // Get eviction candidates
        let target_size = match &self.config.eviction_strategy {
            CacheEvictionStrategy::MaxSize { max_size_bytes }
            | CacheEvictionStrategy::Combined { max_size_bytes, .. } => {
                // Target 80% of max to avoid frequent evictions
                *max_size_bytes * 80 / 100
            }
            _ => return Ok(0),
        };

        let candidates = metadata.get_eviction_candidates_for_size(target_size);
        let mut evicted = 0u64;

        for id in candidates {
            // Remove from DuckDB
            // Note: This is a simplification - in production, you'd want batch deletes
            let entry = metadata.remove_entry(&id);
            if let Some(entry) = entry {
                match entry.entity_type {
                    CacheEntityType::Trace => {
                        let _ = self.db.hard_delete_trace(&id).await;
                    }
                    CacheEntityType::Observation => {
                        let _ = self.db.hard_delete_observation(&id).await;
                    }
                    CacheEntityType::Score => {
                        let _ = self.db.hard_delete_score(&id).await;
                    }
                    CacheEntityType::Session => {
                        let _ = self.db.hard_delete_session(&id).await;
                    }
                }
                evicted += 1;
            }
        }

        Ok(evicted)
    }

    async fn evict_to_size(&self, target_bytes: u64) -> Result<u64, Error> {
        let mut metadata = self.metadata.write().await;

        if metadata.total_size() <= target_bytes {
            return Ok(0);
        }

        let candidates = metadata.get_eviction_candidates_for_size(target_bytes);
        let mut evicted = 0u64;

        for id in candidates {
            let entry = metadata.remove_entry(&id);
            if let Some(entry) = entry {
                match entry.entity_type {
                    CacheEntityType::Trace => {
                        let _ = self.db.hard_delete_trace(&id).await;
                    }
                    CacheEntityType::Observation => {
                        let _ = self.db.hard_delete_observation(&id).await;
                    }
                    _ => {}
                }
                evicted += 1;
            }
        }

        Ok(evicted)
    }

    async fn evict_older_than(&self, age_hours: u32) -> Result<u64, Error> {
        let mut metadata = self.metadata.write().await;
        let cutoff = Utc::now() - chrono::Duration::hours(age_hours as i64);
        let mut evicted = 0u64;

        // Get all entries older than cutoff
        let candidates: Vec<String> = metadata
            .stats()
            .oldest_entry
            .map(|_| {
                // This is simplified - in production you'd iterate and check each entry
                let count = 100; // Evict up to 100 at a time
                metadata.get_eviction_candidates(count)
            })
            .unwrap_or_default();

        for id in candidates {
            if let Some(entry) = metadata.remove_entry(&id) {
                if entry.cached_at < cutoff {
                    match entry.entity_type {
                        CacheEntityType::Trace => {
                            let _ = self.db.hard_delete_trace(&id).await;
                        }
                        CacheEntityType::Observation => {
                            let _ = self.db.hard_delete_observation(&id).await;
                        }
                        _ => {}
                    }
                    evicted += 1;
                }
            }
        }

        Ok(evicted)
    }

    // ============================================================================
    // Cache Invalidation
    // ============================================================================

    async fn invalidate_trace(&self, trace_id: &str) -> Result<(), Error> {
        self.untrack_entry(trace_id).await;
        self.db.hard_delete_trace(trace_id).await
    }

    async fn invalidate_observation(&self, observation_id: &str) -> Result<(), Error> {
        self.untrack_entry(observation_id).await;
        self.db.hard_delete_observation(observation_id).await
    }

    async fn invalidate_observations_for_trace(&self, trace_id: &str) -> Result<(), Error> {
        // Get all observations for this trace
        let observations = self.db.get_observations_by_trace_id(trace_id).await?;
        for obs in observations {
            self.invalidate_observation(&obs.id).await?;
        }
        Ok(())
    }

    async fn invalidate_all(&self) -> Result<(), Error> {
        // Clear metadata
        let mut metadata = self.metadata.write().await;
        metadata.clear();
        drop(metadata);

        // Truncate DuckDB tables (simplified - in production use TRUNCATE)
        self.db.execute("DELETE FROM traces").await?;
        self.db.execute("DELETE FROM observations").await?;
        self.db.execute("DELETE FROM scores").await?;
        self.db.execute("DELETE FROM sessions").await?;

        Ok(())
    }

    // ============================================================================
    // Statistics
    // ============================================================================

    async fn stats(&self) -> CacheStats {
        let metadata = self.metadata.read().await;
        metadata.stats()
    }

    async fn needs_eviction(&self) -> bool {
        let metadata = self.metadata.read().await;
        metadata.needs_eviction()
    }

    async fn current_size_bytes(&self) -> u64 {
        let metadata = self.metadata.read().await;
        metadata.total_size()
    }

    async fn entry_count(&self) -> u64 {
        let metadata = self.metadata.read().await;
        metadata.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_trace(id: &str) -> Trace {
        Trace {
            id: id.to_string(),
            tenant_id: uuid::Uuid::new_v4(),
            name: Some("Test Trace".to_string()),
            timestamp: Some(Utc::now()),
            environment: None,
            tags: None,
            bookmarked: None,
            public: None,
            release: None,
            version: None,
            input: None,
            output: None,
            metadata: None,
            created_at: None,
            updated_at: None,
            session_id: None,
            user_id: None,
            project_id: Some("test-project".to_string()),
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        }
    }

    #[tokio::test]
    async fn test_cache_manager_creation() {
        let config = HybridStorageConfig {
            cache_path: ":memory:".to_string(),
            ..Default::default()
        };
        let manager = DuckDBCacheManager::new(config);
        assert!(manager.is_ok());
    }

    #[tokio::test]
    async fn test_cache_trace() {
        let config = HybridStorageConfig {
            cache_path: ":memory:".to_string(),
            ..Default::default()
        };
        let manager = DuckDBCacheManager::new(config).unwrap();

        let trace = create_test_trace("trace-1");
        manager.cache_trace(&trace).await.unwrap();

        assert!(manager.is_trace_cached("trace-1").await);
        assert!(!manager.is_trace_cached("trace-2").await);
    }

    #[tokio::test]
    async fn test_cache_stats() {
        let config = HybridStorageConfig {
            cache_path: ":memory:".to_string(),
            ..Default::default()
        };
        let manager = DuckDBCacheManager::new(config).unwrap();

        let trace = create_test_trace("trace-1");
        manager.cache_trace(&trace).await.unwrap();

        let stats = manager.stats().await;
        assert_eq!(stats.total_entries, 1);
        assert_eq!(stats.traces_cached, 1);
        assert!(stats.size_bytes > 0);
    }

    #[tokio::test]
    async fn test_cache_invalidation() {
        let config = HybridStorageConfig {
            cache_path: ":memory:".to_string(),
            ..Default::default()
        };
        let manager = DuckDBCacheManager::new(config).unwrap();

        let trace = create_test_trace("trace-1");
        manager.cache_trace(&trace).await.unwrap();
        assert!(manager.is_trace_cached("trace-1").await);

        manager.invalidate_trace("trace-1").await.unwrap();
        assert!(!manager.is_trace_cached("trace-1").await);
    }
}
