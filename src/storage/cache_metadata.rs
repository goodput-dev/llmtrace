//! Cache metadata tracking for hybrid storage
//!
//! This module provides structures for tracking what data is in the DuckDB cache,
//! supporting cache eviction decisions and query routing.

use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// Entity type stored in cache
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CacheEntityType {
    Trace,
    Observation,
    Score,
    Session,
}

impl CacheEntityType {
    /// Get table name for this entity type
    pub fn table_name(&self) -> &'static str {
        match self {
            CacheEntityType::Trace => "traces",
            CacheEntityType::Observation => "observations",
            CacheEntityType::Score => "scores",
            CacheEntityType::Session => "sessions",
        }
    }
}

/// Metadata about a cached entity
#[derive(Debug, Clone)]
pub struct CacheEntry {
    /// Entity ID (trace_id, observation_id, etc.)
    pub id: String,

    /// Entity type
    pub entity_type: CacheEntityType,

    /// When this entry was cached
    pub cached_at: DateTime<Utc>,

    /// Last access time (for LRU eviction)
    pub last_accessed: DateTime<Utc>,

    /// Access count (for frequency-based decisions)
    pub access_count: u64,

    /// Approximate size in bytes
    pub size_bytes: u64,

    /// Original entity timestamp (for time-range queries)
    pub entity_timestamp: DateTime<Utc>,

    /// Project ID (for multi-tenant filtering)
    pub project_id: Option<String>,
}

impl CacheEntry {
    /// Create a new cache entry
    pub fn new(
        id: String,
        entity_type: CacheEntityType,
        entity_timestamp: DateTime<Utc>,
        size_bytes: u64,
        project_id: Option<String>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id,
            entity_type,
            cached_at: now,
            last_accessed: now,
            access_count: 1,
            size_bytes,
            entity_timestamp,
            project_id,
        }
    }

    /// Record an access to this entry
    pub fn record_access(&mut self) {
        self.last_accessed = Utc::now();
        self.access_count += 1;
    }

    /// Check if entry is expired based on TTL
    pub fn is_expired(&self, ttl_hours: u32) -> bool {
        let expiry = self.cached_at + chrono::Duration::hours(ttl_hours as i64);
        Utc::now() > expiry
    }
}

/// Time range coverage for cache queries
#[derive(Debug, Clone)]
pub struct TimeRangeCoverage {
    /// Start of the range
    pub start: DateTime<Utc>,
    /// End of the range
    pub end: DateTime<Utc>,
    /// Whether this range is fully cached
    pub fully_cached: bool,
    /// Cached entity count in this range
    pub cached_count: usize,
}

/// Tracks what data is in the cache
pub struct CacheMetadata {
    /// Map of entity_id -> CacheEntry
    entries: HashMap<String, CacheEntry>,

    /// Per-type statistics
    type_stats: HashMap<CacheEntityType, CacheTypeStats>,

    /// Time range covered by cache (per entity type)
    time_ranges: HashMap<CacheEntityType, (DateTime<Utc>, DateTime<Utc>)>,

    /// Total cache size in bytes
    total_size_bytes: u64,

    /// Maximum cache size in bytes
    max_size_bytes: u64,

    /// TTL in hours (None = no TTL)
    ttl_hours: Option<u32>,

    /// Cache hit/miss statistics
    hits: u64,
    misses: u64,
}

/// Statistics per entity type
#[derive(Debug, Clone, Default)]
pub struct CacheTypeStats {
    pub count: usize,
    pub size_bytes: u64,
    pub oldest_timestamp: Option<DateTime<Utc>>,
    pub newest_timestamp: Option<DateTime<Utc>>,
}

impl CacheMetadata {
    /// Create new cache metadata tracker
    pub fn new(max_size_bytes: u64, ttl_hours: Option<u32>) -> Self {
        Self {
            entries: HashMap::new(),
            type_stats: HashMap::new(),
            time_ranges: HashMap::new(),
            total_size_bytes: 0,
            max_size_bytes,
            ttl_hours,
            hits: 0,
            misses: 0,
        }
    }

    /// Add an entry to the cache metadata
    pub fn add_entry(&mut self, entry: CacheEntry) {
        // Update type stats
        let stats = self.type_stats.entry(entry.entity_type).or_default();
        stats.count += 1;
        stats.size_bytes += entry.size_bytes;

        // Update time range
        if stats.oldest_timestamp.is_none()
            || entry.entity_timestamp < stats.oldest_timestamp.unwrap()
        {
            stats.oldest_timestamp = Some(entry.entity_timestamp);
        }
        if stats.newest_timestamp.is_none()
            || entry.entity_timestamp > stats.newest_timestamp.unwrap()
        {
            stats.newest_timestamp = Some(entry.entity_timestamp);
        }

        // Update overall time ranges
        self.time_ranges
            .entry(entry.entity_type)
            .and_modify(|(start, end)| {
                if entry.entity_timestamp < *start {
                    *start = entry.entity_timestamp;
                }
                if entry.entity_timestamp > *end {
                    *end = entry.entity_timestamp;
                }
            })
            .or_insert((entry.entity_timestamp, entry.entity_timestamp));

        // Update total size
        self.total_size_bytes += entry.size_bytes;

        // Store entry
        self.entries.insert(entry.id.clone(), entry);
    }

    /// Remove an entry from the cache metadata
    pub fn remove_entry(&mut self, id: &str) -> Option<CacheEntry> {
        if let Some(entry) = self.entries.remove(id) {
            // Update type stats
            if let Some(stats) = self.type_stats.get_mut(&entry.entity_type) {
                stats.count = stats.count.saturating_sub(1);
                stats.size_bytes = stats.size_bytes.saturating_sub(entry.size_bytes);
            }

            // Update total size
            self.total_size_bytes = self.total_size_bytes.saturating_sub(entry.size_bytes);

            Some(entry)
        } else {
            None
        }
    }

    /// Check if an entity is in the cache
    pub fn is_cached(&self, id: &str) -> bool {
        if let Some(entry) = self.entries.get(id) {
            // Check TTL if configured
            if let Some(ttl) = self.ttl_hours {
                !entry.is_expired(ttl)
            } else {
                true
            }
        } else {
            false
        }
    }

    /// Get a cache entry (updates access time)
    pub fn get_entry(&mut self, id: &str) -> Option<&CacheEntry> {
        if let Some(entry) = self.entries.get_mut(id) {
            // Check TTL
            if let Some(ttl) = self.ttl_hours {
                if entry.is_expired(ttl) {
                    return None;
                }
            }
            entry.record_access();
            self.hits += 1;
            Some(entry)
        } else {
            self.misses += 1;
            None
        }
    }

    /// Record a cache miss
    pub fn record_miss(&mut self) {
        self.misses += 1;
    }

    /// Record a cache hit
    pub fn record_hit(&mut self) {
        self.hits += 1;
    }

    /// Check if a time range is fully cached for a given entity type
    pub fn is_time_range_cached(
        &self,
        entity_type: CacheEntityType,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> bool {
        if let Some((cache_start, cache_end)) = self.time_ranges.get(&entity_type) {
            // Range is cached if it falls entirely within cached range
            start >= *cache_start && end <= *cache_end
        } else {
            false
        }
    }

    /// Get the cached time range for an entity type
    pub fn get_cached_time_range(
        &self,
        entity_type: CacheEntityType,
    ) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
        self.time_ranges.get(&entity_type).copied()
    }

    /// Get candidates for eviction (oldest/least recently used)
    pub fn get_eviction_candidates(&self, count: usize) -> Vec<String> {
        let mut entries: Vec<_> = self.entries.values().collect();

        // First, get expired entries
        let mut candidates: Vec<String> = if let Some(ttl) = self.ttl_hours {
            entries
                .iter()
                .filter(|e| e.is_expired(ttl))
                .map(|e| e.id.clone())
                .collect()
        } else {
            Vec::new()
        };

        // If we need more, sort by LRU and add oldest accessed
        if candidates.len() < count {
            entries.sort_by_key(|a| a.last_accessed);
            for entry in entries {
                if candidates.len() >= count {
                    break;
                }
                if !candidates.contains(&entry.id) {
                    candidates.push(entry.id.clone());
                }
            }
        }

        candidates.truncate(count);
        candidates
    }

    /// Get entries to evict to reach target size
    pub fn get_eviction_candidates_for_size(&self, target_bytes: u64) -> Vec<String> {
        if self.total_size_bytes <= target_bytes {
            return Vec::new();
        }

        let mut bytes_to_free = self.total_size_bytes - target_bytes;
        let mut entries: Vec<_> = self.entries.values().collect();

        // Sort by LRU
        entries.sort_by_key(|a| a.last_accessed);

        let mut candidates = Vec::new();
        for entry in entries {
            if bytes_to_free == 0 {
                break;
            }
            candidates.push(entry.id.clone());
            bytes_to_free = bytes_to_free.saturating_sub(entry.size_bytes);
        }

        candidates
    }

    /// Check if cache needs eviction (exceeds max size)
    pub fn needs_eviction(&self) -> bool {
        self.total_size_bytes > self.max_size_bytes
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        let hit_rate = if self.hits + self.misses > 0 {
            self.hits as f64 / (self.hits + self.misses) as f64
        } else {
            0.0
        };

        CacheStats {
            total_entries: self.entries.len() as u64,
            traces_cached: self
                .type_stats
                .get(&CacheEntityType::Trace)
                .map(|s| s.count as u64)
                .unwrap_or(0),
            observations_cached: self
                .type_stats
                .get(&CacheEntityType::Observation)
                .map(|s| s.count as u64)
                .unwrap_or(0),
            size_bytes: self.total_size_bytes,
            max_size_bytes: self.max_size_bytes,
            hit_count: self.hits,
            miss_count: self.misses,
            hit_rate,
            oldest_entry: self.entries.values().map(|e| e.cached_at).min(),
            newest_entry: self.entries.values().map(|e| e.cached_at).max(),
        }
    }

    /// Clear all entries
    pub fn clear(&mut self) {
        self.entries.clear();
        self.type_stats.clear();
        self.time_ranges.clear();
        self.total_size_bytes = 0;
    }

    /// Get entry count
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get total size in bytes
    pub fn total_size(&self) -> u64 {
        self.total_size_bytes
    }
}

/// Cache statistics
#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub total_entries: u64,
    pub traces_cached: u64,
    pub observations_cached: u64,
    pub size_bytes: u64,
    pub max_size_bytes: u64,
    pub hit_count: u64,
    pub miss_count: u64,
    pub hit_rate: f64,
    pub oldest_entry: Option<DateTime<Utc>>,
    pub newest_entry: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_entry_new() {
        let entry = CacheEntry::new(
            "trace-1".to_string(),
            CacheEntityType::Trace,
            Utc::now(),
            1024,
            Some("project-1".to_string()),
        );

        assert_eq!(entry.id, "trace-1");
        assert_eq!(entry.entity_type, CacheEntityType::Trace);
        assert_eq!(entry.access_count, 1);
        assert_eq!(entry.size_bytes, 1024);
    }

    #[test]
    fn test_cache_entry_access() {
        let mut entry = CacheEntry::new(
            "trace-1".to_string(),
            CacheEntityType::Trace,
            Utc::now(),
            1024,
            None,
        );

        let initial_access = entry.last_accessed;
        std::thread::sleep(std::time::Duration::from_millis(10));
        entry.record_access();

        assert_eq!(entry.access_count, 2);
        assert!(entry.last_accessed > initial_access);
    }

    #[test]
    fn test_cache_metadata_add_remove() {
        let mut metadata = CacheMetadata::new(1024 * 1024, Some(24));

        let entry = CacheEntry::new(
            "trace-1".to_string(),
            CacheEntityType::Trace,
            Utc::now(),
            1024,
            None,
        );
        metadata.add_entry(entry);

        assert!(metadata.is_cached("trace-1"));
        assert_eq!(metadata.len(), 1);
        assert_eq!(metadata.total_size(), 1024);

        metadata.remove_entry("trace-1");
        assert!(!metadata.is_cached("trace-1"));
        assert_eq!(metadata.len(), 0);
        assert_eq!(metadata.total_size(), 0);
    }

    #[test]
    fn test_cache_metadata_eviction() {
        let mut metadata = CacheMetadata::new(2048, Some(24));

        // Add multiple entries
        for i in 0..5 {
            let entry = CacheEntry::new(
                format!("trace-{}", i),
                CacheEntityType::Trace,
                Utc::now(),
                512,
                None,
            );
            metadata.add_entry(entry);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert!(metadata.needs_eviction());

        let candidates = metadata.get_eviction_candidates_for_size(2048);
        assert!(!candidates.is_empty());
        assert!(candidates.contains(&"trace-0".to_string())); // Oldest should be evicted first
    }

    #[test]
    fn test_cache_stats() {
        let mut metadata = CacheMetadata::new(1024 * 1024, Some(24));

        let entry = CacheEntry::new(
            "trace-1".to_string(),
            CacheEntityType::Trace,
            Utc::now(),
            1024,
            None,
        );
        metadata.add_entry(entry);

        // Record some hits and misses
        metadata.get_entry("trace-1");
        metadata.record_miss();
        metadata.record_miss();

        let stats = metadata.stats();
        assert_eq!(stats.total_entries, 1);
        assert_eq!(stats.traces_cached, 1);
        assert_eq!(stats.hit_count, 1);
        assert_eq!(stats.miss_count, 2);
        assert!((stats.hit_rate - 0.333).abs() < 0.01);
    }

    #[test]
    fn test_entity_type_table_name() {
        assert_eq!(CacheEntityType::Trace.table_name(), "traces");
        assert_eq!(CacheEntityType::Observation.table_name(), "observations");
        assert_eq!(CacheEntityType::Score.table_name(), "scores");
        assert_eq!(CacheEntityType::Session.table_name(), "sessions");
    }
}
