//! Prometheus metrics for LLMTrace observability
//!
//! Provides comprehensive metrics for monitoring the LLMTrace system:
//! - Queue metrics (depth, items processed, batch processing time)
//! - Storage metrics (operations, latency, errors)
//! - HTTP/API metrics (requests, latency by method/path)
//! - Connection pool metrics (connections, checkout time)
//! - Rate limiting metrics (checks, exceeded)

use lazy_static::lazy_static;
use prometheus::{
    opts, register_counter, register_counter_vec, register_gauge, register_gauge_vec,
    register_histogram, register_histogram_vec, Counter, CounterVec, Encoder, Gauge, GaugeVec,
    Histogram, HistogramVec, TextEncoder,
};

lazy_static! {
    // ============================================================================
    // Queue Metrics
    // ============================================================================

    /// Current depth of the processing queue
    pub static ref QUEUE_DEPTH: Gauge = register_gauge!(
        opts!("llmtrace_queue_depth", "Current number of items in the processing queue")
    ).expect("Failed to register queue_depth metric");

    /// Total items added to the queue
    pub static ref QUEUE_ITEMS_TOTAL: Counter = register_counter!(
        opts!("llmtrace_queue_items_total", "Total number of items added to the queue")
    ).expect("Failed to register queue_items_total metric");

    /// Time spent processing batches (seconds)
    pub static ref BATCH_PROCESS_SECONDS: Histogram = register_histogram!(
        "llmtrace_batch_process_seconds",
        "Time spent processing a batch of items",
        vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0]
    ).expect("Failed to register batch_process_seconds metric");

    /// Number of items processed per batch
    pub static ref BATCH_SIZE: Histogram = register_histogram!(
        "llmtrace_batch_size",
        "Number of items in each processed batch",
        vec![1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0]
    ).expect("Failed to register batch_size metric");

    // ============================================================================
    // Storage Metrics
    // ============================================================================

    /// Total storage operations by operation type and status
    pub static ref STORAGE_OPS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_storage_ops_total", "Total storage operations"),
        &["operation", "status"]
    ).expect("Failed to register storage_ops_total metric");

    /// Storage operation latency in seconds by operation type
    pub static ref STORAGE_OP_SECONDS: HistogramVec = register_histogram_vec!(
        "llmtrace_storage_op_seconds",
        "Storage operation latency in seconds",
        &["operation"],
        vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0]
    ).expect("Failed to register storage_op_seconds metric");

    /// Storage errors by error type
    pub static ref STORAGE_ERRORS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_storage_errors_total", "Total storage errors by type"),
        &["error_type"]
    ).expect("Failed to register storage_errors_total metric");

    // ============================================================================
    // HTTP/API Metrics
    // ============================================================================

    /// Total HTTP requests by method, path, and status code
    pub static ref HTTP_REQUESTS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_http_requests_total", "Total HTTP requests"),
        &["method", "path", "status"]
    ).expect("Failed to register http_requests_total metric");

    /// HTTP request latency in seconds by method and path
    pub static ref HTTP_REQUEST_SECONDS: HistogramVec = register_histogram_vec!(
        "llmtrace_http_request_seconds",
        "HTTP request latency in seconds",
        &["method", "path"],
        vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0]
    ).expect("Failed to register http_request_seconds metric");

    /// Current number of active HTTP connections
    pub static ref HTTP_ACTIVE_CONNECTIONS: Gauge = register_gauge!(
        opts!("llmtrace_http_active_connections", "Current number of active HTTP connections")
    ).expect("Failed to register http_active_connections metric");

    // ============================================================================
    // Connection Pool Metrics
    // ============================================================================

    /// Total connections in the pool
    pub static ref POOL_CONNECTIONS: Gauge = register_gauge!(
        opts!("llmtrace_pool_connections_total", "Total connections in the connection pool")
    ).expect("Failed to register pool_connections metric");

    /// Connections currently in use
    pub static ref POOL_IN_USE: Gauge = register_gauge!(
        opts!("llmtrace_pool_connections_in_use", "Connections currently in use")
    ).expect("Failed to register pool_in_use metric");

    /// Time to checkout a connection from the pool
    pub static ref POOL_CHECKOUT_SECONDS: Histogram = register_histogram!(
        "llmtrace_pool_checkout_seconds",
        "Time to checkout a connection from the pool",
        vec![0.0001, 0.0005, 0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5]
    ).expect("Failed to register pool_checkout_seconds metric");

    /// Pool checkout failures
    pub static ref POOL_CHECKOUT_FAILURES: Counter = register_counter!(
        opts!("llmtrace_pool_checkout_failures_total", "Total pool checkout failures")
    ).expect("Failed to register pool_checkout_failures metric");

    // ============================================================================
    // Rate Limiting Metrics
    // ============================================================================

    /// Total rate limit checks
    pub static ref RATE_LIMIT_CHECKS: Counter = register_counter!(
        opts!("llmtrace_rate_limit_checks_total", "Total rate limit checks")
    ).expect("Failed to register rate_limit_checks metric");

    /// Total rate limit exceeded events
    pub static ref RATE_LIMIT_EXCEEDED: Counter = register_counter!(
        opts!("llmtrace_rate_limit_exceeded_total", "Total rate limit exceeded events")
    ).expect("Failed to register rate_limit_exceeded metric");

    /// Rate limit tokens remaining by tenant
    pub static ref RATE_LIMIT_TOKENS: GaugeVec = register_gauge_vec!(
        opts!("llmtrace_rate_limit_tokens", "Rate limit tokens remaining"),
        &["tenant_id"]
    ).expect("Failed to register rate_limit_tokens metric");

    // ============================================================================
    // Plugin Metrics
    // ============================================================================

    /// Total plugin executions by plugin name and hook
    pub static ref PLUGIN_EXECUTIONS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_plugin_executions_total", "Total plugin executions"),
        &["plugin", "hook", "status"]
    ).expect("Failed to register plugin_executions_total metric");

    /// Plugin execution time in seconds
    pub static ref PLUGIN_EXECUTION_SECONDS: HistogramVec = register_histogram_vec!(
        "llmtrace_plugin_execution_seconds",
        "Plugin execution time in seconds",
        &["plugin", "hook"],
        vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0]
    ).expect("Failed to register plugin_execution_seconds metric");

    /// Plugin panics by plugin name
    pub static ref PLUGIN_PANICS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_plugin_panics_total", "Total plugin panics"),
        &["plugin"]
    ).expect("Failed to register plugin_panics_total metric");

    /// Plugin timeouts by plugin name
    pub static ref PLUGIN_TIMEOUTS_TOTAL: CounterVec = register_counter_vec!(
        opts!("llmtrace_plugin_timeouts_total", "Total plugin timeouts"),
        &["plugin"]
    ).expect("Failed to register plugin_timeouts_total metric");

    // ============================================================================
    // Trace/Observation Metrics
    // ============================================================================

    /// Total traces received
    pub static ref TRACES_RECEIVED_TOTAL: Counter = register_counter!(
        opts!("llmtrace_traces_received_total", "Total traces received")
    ).expect("Failed to register traces_received_total metric");

    /// Total observations received
    pub static ref OBSERVATIONS_RECEIVED_TOTAL: Counter = register_counter!(
        opts!("llmtrace_observations_received_total", "Total observations received")
    ).expect("Failed to register observations_received_total metric");

    /// Total traces by environment
    pub static ref TRACES_BY_ENVIRONMENT: CounterVec = register_counter_vec!(
        opts!("llmtrace_traces_by_environment_total", "Total traces by environment"),
        &["environment"]
    ).expect("Failed to register traces_by_environment metric");

    /// Observation latency (from LLM calls) in seconds
    pub static ref OBSERVATION_LATENCY_SECONDS: Histogram = register_histogram!(
        "llmtrace_observation_latency_seconds",
        "Observation latency (LLM call duration) in seconds",
        vec![0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 25.0, 50.0, 100.0]
    ).expect("Failed to register observation_latency_seconds metric");

    /// Total cost tracked
    pub static ref TOTAL_COST: Counter = register_counter!(
        opts!("llmtrace_total_cost_dollars", "Total cost tracked in dollars")
    ).expect("Failed to register total_cost metric");

    /// Total tokens tracked
    pub static ref TOTAL_TOKENS: CounterVec = register_counter_vec!(
        opts!("llmtrace_total_tokens", "Total tokens tracked"),
        &["type"]  // "input" or "output"
    ).expect("Failed to register total_tokens metric");
}

/// Encode all metrics in Prometheus text format
pub fn encode_metrics() -> String {
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buffer = Vec::new();
    encoder
        .encode(&metric_families, &mut buffer)
        .unwrap_or_default();
    String::from_utf8(buffer).unwrap_or_default()
}

/// Helper to record storage operation with timing
pub fn record_storage_op(operation: &str, start: std::time::Instant, success: bool) {
    let duration = start.elapsed().as_secs_f64();
    STORAGE_OP_SECONDS
        .with_label_values(&[operation])
        .observe(duration);
    STORAGE_OPS_TOTAL
        .with_label_values(&[operation, if success { "success" } else { "error" }])
        .inc();
}

/// Helper to record HTTP request with timing
pub fn record_http_request(method: &str, path: &str, status: u16, start: std::time::Instant) {
    let duration = start.elapsed().as_secs_f64();
    HTTP_REQUEST_SECONDS
        .with_label_values(&[method, path])
        .observe(duration);
    HTTP_REQUESTS_TOTAL
        .with_label_values(&[method, path, &status.to_string()])
        .inc();
}

/// Helper to record plugin execution with timing
pub fn record_plugin_execution(plugin: &str, hook: &str, start: std::time::Instant, success: bool) {
    let duration = start.elapsed().as_secs_f64();
    PLUGIN_EXECUTION_SECONDS
        .with_label_values(&[plugin, hook])
        .observe(duration);
    PLUGIN_EXECUTIONS_TOTAL
        .with_label_values(&[plugin, hook, if success { "success" } else { "error" }])
        .inc();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_registration() {
        // Metrics should already be registered via lazy_static
        // Just verify they can be accessed
        QUEUE_DEPTH.set(5.0);
        assert_eq!(QUEUE_DEPTH.get(), 5.0);

        QUEUE_ITEMS_TOTAL.inc();
        STORAGE_OPS_TOTAL
            .with_label_values(&["store_trace", "success"])
            .inc();
        HTTP_REQUESTS_TOTAL
            .with_label_values(&["GET", "/api/traces", "200"])
            .inc();
    }

    #[test]
    fn test_encode_metrics() {
        // Should produce Prometheus text format (touch a metric so it is registered)
        QUEUE_ITEMS_TOTAL.inc();
        let output = encode_metrics();
        assert!(output.contains("llmtrace_"));
    }
}
