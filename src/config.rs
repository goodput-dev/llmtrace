//! Configuration management for LLMTrace

/// Configuration for LLMTrace
#[derive(Debug, Clone)]
pub struct Config {
    /// Host for the LLMTrace backend
    pub host: String,
    /// Public key for authentication
    pub public_key: Option<String>,
    /// Secret key for authentication
    pub secret_key: Option<String>,
    /// Timeout for API requests
    pub timeout: u64,
    /// Enable or disable tracing
    pub tracing_enabled: bool,
    /// Environment name
    pub environment: Option<String>,
    /// Sample rate for traces (0.0 to 1.0)
    pub sample_rate: f64,
    /// Storage type (local or remote)
    pub storage_type: StorageType,
    /// IPC URL for local communication (nng)
    pub ipc_url: String,
    /// Remote URL for remote communication (nng over TCP/TLS)
    pub remote_url: Option<String>,
}

/// Storage type for traces
#[derive(Debug, Clone)]
pub enum StorageType {
    /// Local storage using DuckDB
    Local,
    /// Remote storage using ClickHouse
    Remote,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "https://cloud.llmtrace.com".to_string(),
            public_key: None,
            secret_key: None,
            timeout: 5,
            tracing_enabled: true,
            environment: None,
            sample_rate: 1.0,
            storage_type: StorageType::Local,
            ipc_url: "ipc:///tmp/llmtrace.ipc".to_string(),
            remote_url: None,
        }
    }
}

impl Config {
    /// Create a new configuration with default values
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the host
    pub fn with_host(mut self, host: String) -> Self {
        self.host = host;
        self
    }

    /// Set the public key
    pub fn with_public_key(mut self, public_key: String) -> Self {
        self.public_key = Some(public_key);
        self
    }

    /// Set the secret key
    pub fn with_secret_key(mut self, secret_key: String) -> Self {
        self.secret_key = Some(secret_key);
        self
    }

    /// Set the timeout
    pub fn with_timeout(mut self, timeout: u64) -> Self {
        self.timeout = timeout;
        self
    }

    /// Enable or disable tracing
    pub fn with_tracing_enabled(mut self, tracing_enabled: bool) -> Self {
        self.tracing_enabled = tracing_enabled;
        self
    }

    /// Set the environment
    pub fn with_environment(mut self, environment: String) -> Self {
        self.environment = Some(environment);
        self
    }

    /// Set the sample rate
    pub fn with_sample_rate(mut self, sample_rate: f64) -> Self {
        self.sample_rate = sample_rate;
        self
    }

    /// Set the storage type
    pub fn with_storage_type(mut self, storage_type: StorageType) -> Self {
        self.storage_type = storage_type;
        self
    }

    /// Set the IPC URL for local communication
    pub fn with_ipc_url(mut self, ipc_url: String) -> Self {
        self.ipc_url = ipc_url;
        self
    }

    /// Set the remote URL for remote communication
    pub fn with_remote_url(mut self, remote_url: String) -> Self {
        self.remote_url = Some(remote_url);
        self
    }

    /// Get the appropriate nng URL based on configuration
    pub fn get_nng_url(&self) -> &str {
        match &self.remote_url {
            Some(url) => url,
            None => &self.ipc_url,
        }
    }
}
