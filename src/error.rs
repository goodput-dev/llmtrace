//! Error types for LLMTrace

use thiserror::Error;

/// Main error type for LLMTrace
#[derive(Debug, Error)]
pub enum Error {
    /// IO error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization/deserialization error
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Network error
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    /// Database error with source
    #[error("Database error: {0}")]
    Database(#[source] DatabaseError),

    /// Configuration error
    #[error("Configuration error: {0}")]
    Config(String),

    /// Messaging error
    #[error("Messaging error: {0}")]
    Messaging(String),

    /// General error
    #[error("{0}")]
    General(String),

    /// Task join error
    #[error("Task join error: {0}")]
    TaskJoin(#[from] tokio::task::JoinError),

    /// Plugin panicked during execution
    #[error("Plugin '{0}' panicked during execution")]
    PluginPanic(String),

    /// Plugin execution timed out
    #[error("Plugin '{0}' execution timed out")]
    PluginTimeout(String),

    /// Operation not supported
    #[error("Operation not supported: {0}")]
    NotSupported(String),
}

/// Database-specific error wrapper that preserves the source error
#[derive(Debug, Error)]
pub enum DatabaseError {
    /// DuckDB error
    #[error("DuckDB: {0}")]
    DuckDb(#[from] duckdb::Error),

    /// ClickHouse error
    #[error("ClickHouse: {0}")]
    ClickHouse(#[from] clickhouse::error::Error),

    /// Generic database error (for string messages)
    #[error("{0}")]
    Other(String),
}

// Convenience constructors for Error variants
impl Error {
    /// Create a database error from a string message
    pub fn database(msg: impl Into<String>) -> Self {
        Error::Database(DatabaseError::Other(msg.into()))
    }

    /// Create a general error from a string message
    pub fn general(msg: impl Into<String>) -> Self {
        Error::General(msg.into())
    }

    /// Create a plugin panic error
    pub fn plugin_panic(plugin_name: impl Into<String>) -> Self {
        Error::PluginPanic(plugin_name.into())
    }

    /// Create a plugin timeout error
    pub fn plugin_timeout(plugin_name: impl Into<String>) -> Self {
        Error::PluginTimeout(plugin_name.into())
    }
}

// From implementations for NNG errors (no thiserror support)
impl From<nng::Error> for Error {
    fn from(error: nng::Error) -> Self {
        Error::Messaging(format!("NNG error: {:?}", error))
    }
}

impl From<(nng::Message, nng::Error)> for Error {
    fn from(error: (nng::Message, nng::Error)) -> Self {
        Error::Messaging(format!("NNG message error: {:?}", error.1))
    }
}

// From implementations for database errors
impl From<duckdb::Error> for Error {
    fn from(error: duckdb::Error) -> Self {
        Error::Database(DatabaseError::DuckDb(error))
    }
}

impl From<clickhouse::error::Error> for Error {
    fn from(error: clickhouse::error::Error) -> Self {
        Error::Database(DatabaseError::ClickHouse(error))
    }
}
