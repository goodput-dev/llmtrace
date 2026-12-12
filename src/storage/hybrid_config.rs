//! Configuration for hybrid S3 + DuckDB storage
//!
//! This module provides configuration for the hybrid storage layer that uses
//! S3/Parquet as primary durable storage and DuckDB as a query cache.

use super::s3_impl::S3Config;
use serde::{Deserialize, Serialize};

/// Cache eviction strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CacheEvictionStrategy {
    /// Time-based: evict entries older than TTL
    TimeToLive {
        /// TTL in hours
        ttl_hours: u32,
    },
    /// Size-based: evict when cache exceeds max size (LRU)
    MaxSize {
        /// Maximum cache size in bytes
        max_size_bytes: u64,
    },
    /// Combined: both TTL and size limits (recommended)
    Combined {
        /// TTL in hours
        ttl_hours: u32,
        /// Maximum cache size in bytes
        max_size_bytes: u64,
    },
}

impl Default for CacheEvictionStrategy {
    fn default() -> Self {
        Self::Combined {
            ttl_hours: 24,
            max_size_bytes: 1024 * 1024 * 1024, // 1GB
        }
    }
}

/// Configuration for the hybrid storage layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HybridStorageConfig {
    /// S3 configuration (primary storage)
    pub s3: S3Config,

    /// DuckDB cache path
    /// Use ":memory:" for in-memory cache (serverless/edge)
    /// Use file path for persistent cache (self-hosted)
    pub cache_path: String,

    /// Cache eviction strategy
    pub eviction_strategy: CacheEvictionStrategy,

    /// Whether to populate cache on read misses
    pub cache_on_read: bool,

    /// Whether to populate cache on writes (async)
    pub cache_on_write: bool,

    /// S3 access key ID for DuckDB httpfs extension
    pub s3_access_key_id: Option<String>,

    /// S3 secret access key for DuckDB httpfs extension
    pub s3_secret_access_key: Option<String>,

    /// S3 region
    pub s3_region: String,

    /// S3 endpoint override (for MinIO/LocalStack)
    pub s3_endpoint: Option<String>,

    /// Batch size for cache population
    pub cache_batch_size: usize,

    /// Enable DuckDB S3 extension for direct Parquet queries
    pub enable_s3_extension: bool,

    /// Maximum concurrent S3 queries
    pub max_concurrent_s3_queries: usize,

    /// Query timeout in seconds
    pub query_timeout_secs: u64,
}

impl Default for HybridStorageConfig {
    fn default() -> Self {
        Self {
            s3: S3Config::default(),
            cache_path: ":memory:".to_string(),
            eviction_strategy: CacheEvictionStrategy::default(),
            cache_on_read: true,
            cache_on_write: true,
            s3_access_key_id: None,
            s3_secret_access_key: None,
            s3_region: "us-east-1".to_string(),
            s3_endpoint: None,
            cache_batch_size: 1000,
            enable_s3_extension: true,
            max_concurrent_s3_queries: 4,
            query_timeout_secs: 30,
        }
    }
}

impl HybridStorageConfig {
    /// Create a new builder
    pub fn builder() -> HybridStorageConfigBuilder {
        HybridStorageConfigBuilder::default()
    }

    /// Create config for serverless/edge deployment (in-memory cache)
    pub fn serverless() -> Self {
        Self {
            cache_path: ":memory:".to_string(),
            eviction_strategy: CacheEvictionStrategy::Combined {
                ttl_hours: 1,
                max_size_bytes: 256 * 1024 * 1024, // 256MB
            },
            cache_on_read: true,
            cache_on_write: false, // Save memory in serverless
            ..Default::default()
        }
    }

    /// Create config for small team self-hosted deployment
    pub fn small_team() -> Self {
        Self {
            cache_path: "/tmp/llmtrace_cache.db".to_string(),
            eviction_strategy: CacheEvictionStrategy::Combined {
                ttl_hours: 24,
                max_size_bytes: 1024 * 1024 * 1024, // 1GB
            },
            cache_on_read: true,
            cache_on_write: true,
            ..Default::default()
        }
    }

    /// Create config for production deployment
    pub fn production() -> Self {
        Self {
            cache_path: "/var/lib/llmtrace/cache.db".to_string(),
            eviction_strategy: CacheEvictionStrategy::Combined {
                ttl_hours: 72,
                max_size_bytes: 10 * 1024 * 1024 * 1024, // 10GB
            },
            cache_on_read: true,
            cache_on_write: true,
            max_concurrent_s3_queries: 8,
            ..Default::default()
        }
    }

    /// Get TTL hours from eviction strategy
    pub fn ttl_hours(&self) -> Option<u32> {
        match &self.eviction_strategy {
            CacheEvictionStrategy::TimeToLive { ttl_hours } => Some(*ttl_hours),
            CacheEvictionStrategy::MaxSize { .. } => None,
            CacheEvictionStrategy::Combined { ttl_hours, .. } => Some(*ttl_hours),
        }
    }

    /// Get max size bytes from eviction strategy
    pub fn max_size_bytes(&self) -> Option<u64> {
        match &self.eviction_strategy {
            CacheEvictionStrategy::TimeToLive { .. } => None,
            CacheEvictionStrategy::MaxSize { max_size_bytes } => Some(*max_size_bytes),
            CacheEvictionStrategy::Combined { max_size_bytes, .. } => Some(*max_size_bytes),
        }
    }
}

/// Builder for HybridStorageConfig
#[derive(Default)]
pub struct HybridStorageConfigBuilder {
    config: HybridStorageConfig,
}

impl HybridStorageConfigBuilder {
    /// Set S3 configuration
    pub fn s3(mut self, s3: S3Config) -> Self {
        self.config.s3 = s3;
        self
    }

    /// Set S3 bucket
    pub fn bucket(mut self, bucket: impl Into<String>) -> Self {
        self.config.s3.bucket = bucket.into();
        self
    }

    /// Set S3 region
    pub fn region(mut self, region: impl Into<String>) -> Self {
        let region = region.into();
        self.config.s3.region = region.clone();
        self.config.s3_region = region;
        self
    }

    /// Set S3 endpoint (for MinIO/LocalStack)
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        let endpoint = endpoint.into();
        self.config.s3.endpoint = Some(endpoint.clone());
        self.config.s3_endpoint = Some(endpoint);
        self
    }

    /// Set cache path
    pub fn cache_path(mut self, path: impl Into<String>) -> Self {
        self.config.cache_path = path.into();
        self
    }

    /// Set eviction strategy
    pub fn eviction_strategy(mut self, strategy: CacheEvictionStrategy) -> Self {
        self.config.eviction_strategy = strategy;
        self
    }

    /// Set TTL (creates Combined strategy with default max size)
    pub fn ttl_hours(mut self, hours: u32) -> Self {
        self.config.eviction_strategy = match self.config.eviction_strategy {
            CacheEvictionStrategy::MaxSize { max_size_bytes } => CacheEvictionStrategy::Combined {
                ttl_hours: hours,
                max_size_bytes,
            },
            CacheEvictionStrategy::Combined { max_size_bytes, .. } => {
                CacheEvictionStrategy::Combined {
                    ttl_hours: hours,
                    max_size_bytes,
                }
            }
            _ => CacheEvictionStrategy::Combined {
                ttl_hours: hours,
                max_size_bytes: 1024 * 1024 * 1024,
            },
        };
        self
    }

    /// Set max cache size (creates Combined strategy with default TTL)
    pub fn max_cache_size(mut self, bytes: u64) -> Self {
        self.config.eviction_strategy = match self.config.eviction_strategy {
            CacheEvictionStrategy::TimeToLive { ttl_hours } => CacheEvictionStrategy::Combined {
                ttl_hours,
                max_size_bytes: bytes,
            },
            CacheEvictionStrategy::Combined { ttl_hours, .. } => CacheEvictionStrategy::Combined {
                ttl_hours,
                max_size_bytes: bytes,
            },
            _ => CacheEvictionStrategy::Combined {
                ttl_hours: 24,
                max_size_bytes: bytes,
            },
        };
        self
    }

    /// Enable/disable cache on read
    pub fn cache_on_read(mut self, enabled: bool) -> Self {
        self.config.cache_on_read = enabled;
        self
    }

    /// Enable/disable cache on write
    pub fn cache_on_write(mut self, enabled: bool) -> Self {
        self.config.cache_on_write = enabled;
        self
    }

    /// Set S3 credentials for DuckDB httpfs
    pub fn s3_credentials(
        mut self,
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
    ) -> Self {
        self.config.s3_access_key_id = Some(access_key_id.into());
        self.config.s3_secret_access_key = Some(secret_access_key.into());
        self
    }

    /// Enable/disable S3 extension
    pub fn enable_s3_extension(mut self, enabled: bool) -> Self {
        self.config.enable_s3_extension = enabled;
        self
    }

    /// Build the configuration
    pub fn build(self) -> HybridStorageConfig {
        self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = HybridStorageConfig::default();
        assert_eq!(config.cache_path, ":memory:");
        assert!(config.cache_on_read);
        assert!(config.cache_on_write);
        assert!(config.enable_s3_extension);
    }

    #[test]
    fn test_serverless_config() {
        let config = HybridStorageConfig::serverless();
        assert_eq!(config.cache_path, ":memory:");
        assert!(!config.cache_on_write);
        assert_eq!(config.max_size_bytes(), Some(256 * 1024 * 1024));
    }

    #[test]
    fn test_small_team_config() {
        let config = HybridStorageConfig::small_team();
        assert_eq!(config.cache_path, "/tmp/llmtrace_cache.db");
        assert!(config.cache_on_write);
    }

    #[test]
    fn test_production_config() {
        let config = HybridStorageConfig::production();
        assert_eq!(config.cache_path, "/var/lib/llmtrace/cache.db");
        assert_eq!(config.ttl_hours(), Some(72));
        assert_eq!(config.max_size_bytes(), Some(10 * 1024 * 1024 * 1024));
    }

    #[test]
    fn test_builder() {
        let config = HybridStorageConfig::builder()
            .bucket("my-bucket")
            .region("eu-west-1")
            .cache_path("/data/cache.db")
            .ttl_hours(48)
            .max_cache_size(5 * 1024 * 1024 * 1024)
            .build();

        assert_eq!(config.s3.bucket, "my-bucket");
        assert_eq!(config.s3.region, "eu-west-1");
        assert_eq!(config.cache_path, "/data/cache.db");
        assert_eq!(config.ttl_hours(), Some(48));
        assert_eq!(config.max_size_bytes(), Some(5 * 1024 * 1024 * 1024));
    }

    #[test]
    fn test_eviction_strategy_default() {
        let strategy = CacheEvictionStrategy::default();
        match strategy {
            CacheEvictionStrategy::Combined {
                ttl_hours,
                max_size_bytes,
            } => {
                assert_eq!(ttl_hours, 24);
                assert_eq!(max_size_bytes, 1024 * 1024 * 1024);
            }
            _ => panic!("Expected Combined strategy"),
        }
    }
}
