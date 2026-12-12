//! Storage layer for LLMTrace
//!
//! Provides database abstraction and implementations for different storage backends.
//!
//! ## Storage Backends
//!
//! - **DuckDB**: Embedded SQL database for local development
//! - **ClickHouse**: Distributed columnar database for production
//! - **S3 + Parquet**: Object storage for warm/cold data
//! - **Hybrid**: S3 as primary + DuckDB as query cache (recommended for cloud)
//!
//! ## Hybrid Storage Architecture
//!
//! The hybrid storage layer uses S3/Parquet as the primary durable storage and
//! DuckDB as a query cache for fast reads:
//!
//! ```text
//! Write Path: Client → S3/Parquet (primary) → async populate DuckDB cache
//! Read Path:  Query → DuckDB cache → fallback to S3 via httpfs extension
//! ```

pub mod clickhouse_impl;
pub mod db;
pub mod duckdb_impl;
pub mod mock_impl;
pub mod parquet;
pub mod retention;
pub mod s3_impl;
pub mod soft_delete;
pub mod tenant_wrapper;
pub mod traits;

// Hybrid storage modules
pub mod cache_manager;
pub mod cache_metadata;
pub mod duckdb_cache;
pub mod hybrid_config;
pub mod hybrid_impl;

pub use clickhouse_impl::ClickHouseDatabase;
pub use db::Db;
pub use duckdb_impl::DuckDBDatabase;
pub use mock_impl::MockDatabase;
pub use retention::{
    RetentionExecutor, RetentionExemption, RetentionPolicy, RetentionScheduler, RetentionStats,
};
pub use s3_impl::{S3Config, S3Storage};
pub use tenant_wrapper::TenantDatabase;
pub use traits::Database;

// Hybrid storage exports
pub use cache_manager::CacheManager;
pub use cache_metadata::{CacheEntityType, CacheEntry, CacheMetadata, CacheStats};
pub use duckdb_cache::DuckDBCacheManager;
pub use hybrid_config::{CacheEvictionStrategy, HybridStorageConfig};
pub use hybrid_impl::HybridStorage;
