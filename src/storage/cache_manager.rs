//! Cache manager trait for hybrid storage
//!
//! This module defines the interface for managing the DuckDB query cache
//! in the hybrid S3 + DuckDB storage architecture.

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::cache_metadata::CacheStats;

/// Manages the DuckDB cache layer for hybrid storage
#[async_trait]
pub trait CacheManager: Send + Sync {
    // ============================================================================
    // Cache Population
    // ============================================================================

    /// Cache a single trace
    async fn cache_trace(&self, trace: &Trace) -> Result<(), Error>;

    /// Cache multiple traces (batch operation)
    async fn cache_traces(&self, traces: &[Trace]) -> Result<(), Error>;

    /// Cache a single observation
    async fn cache_observation(&self, observation: &Observation) -> Result<(), Error>;

    /// Cache multiple observations (batch operation)
    async fn cache_observations(&self, observations: &[Observation]) -> Result<(), Error>;

    /// Cache a single score
    async fn cache_score(&self, score: &Score) -> Result<(), Error>;

    /// Cache multiple scores (batch operation)
    async fn cache_scores(&self, scores: &[Score]) -> Result<(), Error>;

    /// Cache a single session
    async fn cache_session(&self, session: &Session) -> Result<(), Error>;

    /// Cache multiple sessions (batch operation)
    async fn cache_sessions(&self, sessions: &[Session]) -> Result<(), Error>;

    // ============================================================================
    // Cache Queries
    // ============================================================================

    /// Check if a trace is in the cache
    async fn is_trace_cached(&self, trace_id: &str) -> bool;

    /// Check if an observation is in the cache
    async fn is_observation_cached(&self, observation_id: &str) -> bool;

    /// Check if a time range is fully cached for traces
    async fn is_trace_time_range_cached(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> bool;

    /// Check if a time range is fully cached for observations
    async fn is_observation_time_range_cached(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> bool;

    /// Get a trace from cache (returns None if not cached)
    async fn get_cached_trace(&self, trace_id: &str) -> Result<Option<Trace>, Error>;

    /// Get an observation from cache (returns None if not cached)
    async fn get_cached_observation(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error>;

    /// Get observations by trace ID from cache
    async fn get_cached_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error>;

    /// Search traces in cache with filters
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
    ) -> Result<Vec<Trace>, Error>;

    /// Search observations in cache with filters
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
    ) -> Result<Vec<Observation>, Error>;

    // ============================================================================
    // Cache Eviction
    // ============================================================================

    /// Evict entries based on configured policy
    /// Returns the number of entries evicted
    async fn evict(&self) -> Result<u64, Error>;

    /// Evict entries to reach target size
    /// Returns the number of entries evicted
    async fn evict_to_size(&self, target_bytes: u64) -> Result<u64, Error>;

    /// Evict entries older than the specified age
    /// Returns the number of entries evicted
    async fn evict_older_than(&self, age_hours: u32) -> Result<u64, Error>;

    // ============================================================================
    // Cache Invalidation
    // ============================================================================

    /// Invalidate a specific trace
    async fn invalidate_trace(&self, trace_id: &str) -> Result<(), Error>;

    /// Invalidate a specific observation
    async fn invalidate_observation(&self, observation_id: &str) -> Result<(), Error>;

    /// Invalidate all observations for a trace
    async fn invalidate_observations_for_trace(&self, trace_id: &str) -> Result<(), Error>;

    /// Invalidate all entries
    async fn invalidate_all(&self) -> Result<(), Error>;

    // ============================================================================
    // Statistics
    // ============================================================================

    /// Get cache statistics
    async fn stats(&self) -> CacheStats;

    /// Check if the cache needs eviction (exceeds configured limits)
    async fn needs_eviction(&self) -> bool;

    /// Get current cache size in bytes
    async fn current_size_bytes(&self) -> u64;

    /// Get current entry count
    async fn entry_count(&self) -> u64;
}

/// Configuration for cache query behavior
#[derive(Debug, Clone)]
pub struct CacheQueryConfig {
    /// Maximum number of results to return from cache
    pub max_results: usize,
    /// Whether to update access time on cache hits
    pub update_access_time: bool,
    /// Whether to return partial results if some data is not cached
    pub allow_partial: bool,
}

impl Default for CacheQueryConfig {
    fn default() -> Self {
        Self {
            max_results: 1000,
            update_access_time: true,
            allow_partial: true,
        }
    }
}

/// Result of a cache lookup
#[derive(Debug, Clone)]
pub enum CacheLookupResult<T> {
    /// Data found in cache
    Hit(T),
    /// Data not in cache
    Miss,
    /// Data partially in cache (some entries found)
    Partial {
        cached: Vec<T>,
        missing_ids: Vec<String>,
    },
    /// Cache is unavailable (error)
    Unavailable(String),
}

impl<T> CacheLookupResult<T> {
    /// Check if this is a hit
    pub fn is_hit(&self) -> bool {
        matches!(self, CacheLookupResult::Hit(_))
    }

    /// Check if this is a miss
    pub fn is_miss(&self) -> bool {
        matches!(self, CacheLookupResult::Miss)
    }

    /// Check if this is a partial hit
    pub fn is_partial(&self) -> bool {
        matches!(self, CacheLookupResult::Partial { .. })
    }

    /// Get the cached value if it's a hit
    pub fn into_hit(self) -> Option<T> {
        match self {
            CacheLookupResult::Hit(value) => Some(value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_query_config_default() {
        let config = CacheQueryConfig::default();
        assert_eq!(config.max_results, 1000);
        assert!(config.update_access_time);
        assert!(config.allow_partial);
    }

    #[test]
    fn test_cache_lookup_result() {
        let hit: CacheLookupResult<String> = CacheLookupResult::Hit("value".to_string());
        assert!(hit.is_hit());
        assert!(!hit.is_miss());
        assert_eq!(hit.into_hit(), Some("value".to_string()));

        let miss: CacheLookupResult<String> = CacheLookupResult::Miss;
        assert!(miss.is_miss());
        assert!(!miss.is_hit());
        assert!(miss.into_hit().is_none());

        let partial: CacheLookupResult<String> = CacheLookupResult::Partial {
            cached: vec!["a".to_string()],
            missing_ids: vec!["b".to_string()],
        };
        assert!(partial.is_partial());
        assert!(!partial.is_hit());
    }
}
