//! Data models for traces, spans, and observations based on Langfuse data structures

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use uuid::Uuid;

/// Default admin tenant ID for local mode and backward compatibility
/// This matches the admin tenant created in PostgreSQL migrations
pub const DEFAULT_ADMIN_TENANT_ID: Uuid = Uuid::from_u128(0x00000000_0000_0000_0000_000000000001);

/// W3C Trace Context for OpenTelemetry interoperability
/// See: https://www.w3.org/TR/trace-context/
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TraceContext {
    /// W3C traceparent header value
    /// Format: {version}-{trace-id}-{parent-id}-{trace-flags}
    /// Example: 00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traceparent: Option<String>,
    /// W3C tracestate header value (vendor-specific trace data)
    /// Example: congo=t61rcWkgMzE,rojo=00f067aa0ba902b7
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracestate: Option<String>,
}

impl TraceContext {
    /// Parse a W3C traceparent header and create a TraceContext
    pub fn from_traceparent(traceparent: &str) -> Option<Self> {
        // Validate traceparent format: version-trace_id-parent_id-trace_flags
        // Example: 00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01
        let parts: Vec<&str> = traceparent.split('-').collect();
        if parts.len() != 4 {
            return None;
        }

        // Validate version (2 hex chars)
        if parts[0].len() != 2 || !parts[0].chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }

        // Validate trace-id (32 hex chars, not all zeros)
        if parts[1].len() != 32 || !parts[1].chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        if parts[1].chars().all(|c| c == '0') {
            return None; // Invalid: all zeros
        }

        // Validate parent-id (16 hex chars, not all zeros)
        if parts[2].len() != 16 || !parts[2].chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        if parts[2].chars().all(|c| c == '0') {
            return None; // Invalid: all zeros
        }

        // Validate trace-flags (2 hex chars)
        if parts[3].len() != 2 || !parts[3].chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }

        Some(Self {
            traceparent: Some(traceparent.to_string()),
            tracestate: None,
        })
    }

    /// Extract the trace ID from the traceparent header
    pub fn trace_id(&self) -> Option<&str> {
        self.traceparent.as_ref().and_then(|tp| {
            let parts: Vec<&str> = tp.split('-').collect();
            if parts.len() >= 2 {
                Some(parts[1])
            } else {
                None
            }
        })
    }

    /// Extract the parent span ID from the traceparent header
    pub fn parent_span_id(&self) -> Option<&str> {
        self.traceparent.as_ref().and_then(|tp| {
            let parts: Vec<&str> = tp.split('-').collect();
            if parts.len() >= 3 {
                Some(parts[2])
            } else {
                None
            }
        })
    }

    /// Check if sampling is enabled (trace-flags bit 0)
    pub fn is_sampled(&self) -> bool {
        self.traceparent.as_ref().is_some_and(|tp| {
            let parts: Vec<&str> = tp.split('-').collect();
            if parts.len() >= 4 {
                u8::from_str_radix(parts[3], 16)
                    .map(|flags| flags & 0x01 != 0)
                    .unwrap_or(false)
            } else {
                false
            }
        })
    }
}

/// Trace represents a single trace in the system (based on Langfuse TraceDomain)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trace {
    /// Unique identifier for the trace
    pub id: String,
    /// Tenant ID (for multi-tenancy)
    pub tenant_id: Uuid,
    /// Name of the trace
    pub name: Option<String>,
    /// Timestamp when the trace was created
    pub timestamp: Option<DateTime<Utc>>,
    /// Environment name
    pub environment: Option<String>,
    /// Tags associated with the trace
    pub tags: Option<Vec<String>>,
    /// Whether the trace is bookmarked
    pub bookmarked: Option<bool>,
    /// Whether the trace is public
    pub public: Option<bool>,
    /// Release version
    pub release: Option<String>,
    /// Version of the application
    pub version: Option<String>,
    /// Input data for the trace
    pub input: Option<JsonValue>,
    /// Output data from the trace
    pub output: Option<JsonValue>,
    /// Metadata associated with the trace (key-value pairs)
    pub metadata: Option<HashMap<String, Option<JsonValue>>>,
    /// Timestamp when the trace was created in the database
    pub created_at: Option<DateTime<Utc>>,
    /// Timestamp when the trace was last updated
    pub updated_at: Option<DateTime<Utc>>,
    /// Session ID associated with the trace
    pub session_id: Option<String>,
    /// User ID associated with the trace
    pub user_id: Option<String>,
    /// Project ID this trace belongs to
    pub project_id: Option<String>,
    /// Soft delete timestamp (None = not deleted)
    pub deleted_at: Option<DateTime<Utc>>,
    /// Who deleted this trace (for audit)
    pub deleted_by: Option<String>,
    /// Reason for deletion (GDPR, retention policy, etc.)
    pub deletion_reason: Option<DeletionReason>,
}

impl Default for Trace {
    fn default() -> Self {
        Self {
            id: String::new(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: None,
            timestamp: None,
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
            project_id: None,
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        }
    }
}

/// Observation represents a single observation (span, generation, etc.) within a trace
/// Based on Langfuse ObservationSchema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    /// Unique identifier for the observation
    pub id: String,
    /// Tenant ID (for multi-tenancy)
    pub tenant_id: Uuid,
    /// Identifier of the trace this observation belongs to
    pub trace_id: Option<String>,
    /// Project ID this observation belongs to
    pub project_id: String,
    /// Environment name
    pub environment: String,
    /// Type of observation
    pub observation_type: ObservationType,
    /// Start time of the observation
    pub start_time: DateTime<Utc>,
    /// End time of the observation
    pub end_time: Option<DateTime<Utc>>,
    /// Name of the observation
    pub name: Option<String>,
    /// Metadata associated with the observation
    pub metadata: HashMap<String, Option<JsonValue>>,
    /// Identifier of the parent observation (if any)
    pub parent_observation_id: Option<String>,
    /// Identifier of the source observation if this is a replay
    pub replay_source_id: Option<String>,
    /// Level of the observation
    pub level: ObservationLevel,
    /// Status message
    pub status_message: Option<String>,
    /// Version of the component
    pub version: Option<String>,
    /// Timestamp when the observation was created in the database
    pub created_at: DateTime<Utc>,
    /// Timestamp when the observation was last updated
    pub updated_at: DateTime<Utc>,
    /// Model name (for generation-like observations)
    pub model: Option<String>,
    /// Internal model ID (for generation-like observations)
    pub internal_model_id: Option<String>,
    /// Model parameters (for generation-like observations)
    pub model_parameters: Option<JsonValue>,
    /// Input data for the observation
    pub input: Option<JsonValue>,
    /// Output data from the observation
    pub output: Option<JsonValue>,
    /// Completion start time (for generation-like observations)
    pub completion_start_time: Option<DateTime<Utc>>,
    /// Prompt ID (for generation-like observations)
    pub prompt_id: Option<String>,
    /// Prompt name (for generation-like observations)
    pub prompt_name: Option<String>,
    /// Prompt version (for generation-like observations)
    pub prompt_version: Option<i32>,
    /// Latency in seconds
    pub latency: Option<f64>,
    /// Time to first token in seconds
    pub time_to_first_token: Option<f64>,
    /// Usage details (aggregated from usage_details)
    pub usage_details: HashMap<String, i64>,
    /// Cost details (aggregated from cost_details)
    pub cost_details: HashMap<String, f64>,
    /// User-provided cost details
    pub provided_cost_details: HashMap<String, f64>,
    /// Calculated input cost
    pub input_cost: Option<f64>,
    /// Calculated output cost
    pub output_cost: Option<f64>,
    /// Calculated total cost
    pub total_cost: Option<f64>,
    /// Input usage count
    pub input_usage: i64,
    /// Output usage count
    pub output_usage: i64,
    /// Total usage count
    pub total_usage: i64,
    /// W3C Trace Context for OpenTelemetry interoperability
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_context: Option<TraceContext>,
    /// Soft delete timestamp (None = not deleted)
    pub deleted_at: Option<DateTime<Utc>>,
    /// Who deleted this observation (for audit)
    pub deleted_by: Option<String>,
    /// Reason for deletion (GDPR, retention policy, etc.)
    pub deletion_reason: Option<DeletionReason>,
}

impl Default for Observation {
    fn default() -> Self {
        let now = Utc::now();
        Self {
            id: String::new(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            trace_id: None,
            project_id: String::new(),
            environment: String::new(),
            observation_type: ObservationType::default(),
            start_time: now,
            end_time: None,
            name: None,
            metadata: HashMap::new(),
            parent_observation_id: None,
            replay_source_id: None,
            level: ObservationLevel::default(),
            status_message: None,
            version: None,
            created_at: now,
            updated_at: now,
            model: None,
            internal_model_id: None,
            model_parameters: None,
            input: None,
            output: None,
            completion_start_time: None,
            prompt_id: None,
            prompt_name: None,
            prompt_version: None,
            latency: None,
            time_to_first_token: None,
            usage_details: HashMap::new(),
            cost_details: HashMap::new(),
            provided_cost_details: HashMap::new(),
            input_cost: None,
            output_cost: None,
            total_cost: None,
            input_usage: 0,
            output_usage: 0,
            total_usage: 0,
            trace_context: None,
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        }
    }
}

/// Type of observation (based on Langfuse ObservationTypeDomain)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum ObservationType {
    #[default]
    #[serde(rename = "SPAN")]
    Span,
    #[serde(rename = "EVENT")]
    Event,
    #[serde(rename = "GENERATION")]
    Generation,
    #[serde(rename = "AGENT")]
    Agent,
    #[serde(rename = "TOOL")]
    Tool,
    #[serde(rename = "CHAIN")]
    Chain,
    #[serde(rename = "RETRIEVER")]
    Retriever,
    #[serde(rename = "EVALUATOR")]
    Evaluator,
    #[serde(rename = "EMBEDDING")]
    Embedding,
    #[serde(rename = "GUARDRAIL")]
    Guardrail,
}

impl ObservationType {
    /// Returns true if an observation type is generation-like, meaning it could include LLM calls
    pub fn is_generation_like(&self) -> bool {
        matches!(
            self,
            ObservationType::Generation
                | ObservationType::Agent
                | ObservationType::Tool
                | ObservationType::Chain
                | ObservationType::Retriever
                | ObservationType::Evaluator
                | ObservationType::Embedding
                | ObservationType::Guardrail
        )
    }

    /// Parse from string
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "SPAN" => Some(ObservationType::Span),
            "EVENT" => Some(ObservationType::Event),
            "GENERATION" => Some(ObservationType::Generation),
            "AGENT" => Some(ObservationType::Agent),
            "TOOL" => Some(ObservationType::Tool),
            "CHAIN" => Some(ObservationType::Chain),
            "RETRIEVER" => Some(ObservationType::Retriever),
            "EVALUATOR" => Some(ObservationType::Evaluator),
            "EMBEDDING" => Some(ObservationType::Embedding),
            "GUARDRAIL" => Some(ObservationType::Guardrail),
            _ => None,
        }
    }
}

impl std::fmt::Display for ObservationType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObservationType::Span => write!(f, "SPAN"),
            ObservationType::Event => write!(f, "EVENT"),
            ObservationType::Generation => write!(f, "GENERATION"),
            ObservationType::Agent => write!(f, "AGENT"),
            ObservationType::Tool => write!(f, "TOOL"),
            ObservationType::Chain => write!(f, "CHAIN"),
            ObservationType::Retriever => write!(f, "RETRIEVER"),
            ObservationType::Evaluator => write!(f, "EVALUATOR"),
            ObservationType::Embedding => write!(f, "EMBEDDING"),
            ObservationType::Guardrail => write!(f, "GUARDRAIL"),
        }
    }
}

impl std::str::FromStr for ObservationType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "SPAN" => Ok(ObservationType::Span),
            "EVENT" => Ok(ObservationType::Event),
            "GENERATION" => Ok(ObservationType::Generation),
            "AGENT" => Ok(ObservationType::Agent),
            "TOOL" => Ok(ObservationType::Tool),
            "CHAIN" => Ok(ObservationType::Chain),
            "RETRIEVER" => Ok(ObservationType::Retriever),
            "EVALUATOR" => Ok(ObservationType::Evaluator),
            "EMBEDDING" => Ok(ObservationType::Embedding),
            "GUARDRAIL" => Ok(ObservationType::Guardrail),
            _ => Err(format!("Unknown observation type: {}", s)),
        }
    }
}

/// Level of an observation (based on Langfuse ObservationLevelDomain)
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum ObservationLevel {
    #[serde(rename = "DEBUG")]
    Debug,
    #[default]
    #[serde(rename = "DEFAULT")]
    Default,
    #[serde(rename = "WARNING")]
    Warning,
    #[serde(rename = "ERROR")]
    Error,
}

impl ObservationLevel {
    /// Parse from string (legacy method, prefer FromStr trait)
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "DEBUG" => Some(ObservationLevel::Debug),
            "DEFAULT" => Some(ObservationLevel::Default),
            "WARNING" => Some(ObservationLevel::Warning),
            "ERROR" => Some(ObservationLevel::Error),
            _ => None,
        }
    }
}

impl std::str::FromStr for ObservationLevel {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "DEBUG" => Ok(ObservationLevel::Debug),
            "DEFAULT" => Ok(ObservationLevel::Default),
            "WARNING" => Ok(ObservationLevel::Warning),
            "ERROR" => Ok(ObservationLevel::Error),
            _ => Err(format!("Unknown observation level: {}", s)),
        }
    }
}

/// Score represents a score for a trace or observation (based on Langfuse ScoreSchema)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    /// Unique identifier for the score
    pub id: String,
    /// Tenant ID (for multi-tenancy)
    pub tenant_id: Uuid,
    /// Timestamp when the score was created
    pub timestamp: DateTime<Utc>,
    /// Project ID this score belongs to
    pub project_id: String,
    /// Environment name
    pub environment: String,
    /// Name of the score
    pub name: String,
    /// Numeric value of the score (null for categorical/boolean)
    pub value: Option<f64>,
    /// Source of the score
    pub source: ScoreSource,
    /// Author user ID
    pub author_user_id: Option<String>,
    /// Comment about the score
    pub comment: Option<String>,
    /// Identifier of the trace this score belongs to
    pub trace_id: Option<String>,
    /// Session ID
    pub session_id: Option<String>,
    /// Dataset run ID
    pub dataset_run_id: Option<String>,
    /// Metadata associated with the score
    pub metadata: HashMap<String, Option<JsonValue>>,
    /// Identifier of the observation this score belongs to (if any)
    pub observation_id: Option<String>,
    /// Configuration ID
    pub config_id: Option<String>,
    /// String value of the score (for categorical/boolean, null for numeric)
    pub string_value: Option<String>,
    /// Queue ID
    pub queue_id: Option<String>,
    /// Timestamp when the score was created in the database
    pub created_at: DateTime<Utc>,
    /// Timestamp when the score was last updated
    pub updated_at: DateTime<Utc>,
    /// Data type of the score
    pub data_type: ScoreDataType,
    /// Soft delete timestamp (None = not deleted)
    pub deleted_at: Option<DateTime<Utc>>,
    /// Who deleted this score (for audit)
    pub deleted_by: Option<String>,
    /// Reason for deletion (GDPR, retention policy, etc.)
    pub deletion_reason: Option<DeletionReason>,
}

/// Source of a score (based on Langfuse ScoreSourceDomain)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScoreSource {
    #[serde(rename = "ANNOTATION")]
    Annotation,
    #[serde(rename = "API")]
    Api,
    #[serde(rename = "EVAL")]
    Eval,
}

/// Data type of a score (based on Langfuse ScoreDataType)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScoreDataType {
    #[serde(rename = "CATEGORICAL")]
    Categorical,
    #[serde(rename = "NUMERIC")]
    Numeric,
    #[serde(rename = "BOOLEAN")]
    Boolean,
}

/// Reason for data deletion (soft delete)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DeletionReason {
    /// User explicitly requested deletion
    #[serde(rename = "USER_REQUESTED")]
    UserRequested,
    /// GDPR compliance / right to be forgotten
    #[serde(rename = "GDPR_COMPLIANCE")]
    GdprCompliance,
    /// Automatic deletion due to data retention policy
    #[serde(rename = "RETENTION_POLICY")]
    RetentionPolicy,
    /// Administrative action
    #[serde(rename = "ADMIN_ACTION")]
    AdminAction,
    /// Project deletion
    #[serde(rename = "PROJECT_DELETED")]
    ProjectDeleted,
    /// Other reason
    #[serde(rename = "OTHER")]
    Other(String),
}

impl DeletionReason {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "USER_REQUESTED" => Some(DeletionReason::UserRequested),
            "GDPR_COMPLIANCE" => Some(DeletionReason::GdprCompliance),
            "RETENTION_POLICY" => Some(DeletionReason::RetentionPolicy),
            "ADMIN_ACTION" => Some(DeletionReason::AdminAction),
            "PROJECT_DELETED" => Some(DeletionReason::ProjectDeleted),
            other if other.starts_with("OTHER:") => Some(DeletionReason::Other(
                other.strip_prefix("OTHER:").unwrap_or(other).to_string(),
            )),
            _ => None,
        }
    }
}

/// Session represents a trace session (based on Langfuse TraceSession)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Session ID
    pub id: String,
    /// Tenant ID (for multi-tenancy)
    pub tenant_id: Uuid,
    /// Timestamp when the session was created
    pub created_at: DateTime<Utc>,
    /// Timestamp when the session was last updated
    pub updated_at: DateTime<Utc>,
    /// Project ID this session belongs to
    pub project_id: String,
    /// Whether the session is bookmarked
    pub bookmarked: bool,
    /// Whether the session is public
    pub public: bool,
    /// Environment name
    pub environment: String,
    /// Soft delete timestamp (None = not deleted)
    pub deleted_at: Option<DateTime<Utc>>,
    /// Who deleted this session (for audit)
    pub deleted_by: Option<String>,
    /// Reason for deletion (GDPR, retention policy, etc.)
    pub deletion_reason: Option<DeletionReason>,
}

// ============================================================================
// Trace Comparison Models
// ============================================================================

/// Status of a comparison metric (better, worse, or neutral)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ComparisonStatus {
    Better,
    Worse,
    Neutral,
}

/// Difference in a numeric metric between two traces/observations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricDiff {
    /// Baseline value
    pub baseline: f64,
    /// Variant value
    pub variant: f64,
    /// Absolute difference (variant - baseline)
    pub diff: f64,
    /// Percentage change
    pub percent_change: f64,
    /// Whether the change is better, worse, or neutral
    pub status: ComparisonStatus,
}

impl MetricDiff {
    /// Create a new MetricDiff, automatically calculating diff and percent change
    /// For metrics where lower is better (like cost and latency)
    pub fn new_lower_is_better(baseline: f64, variant: f64) -> Self {
        let diff = variant - baseline;
        let percent_change = if baseline != 0.0 {
            (diff / baseline) * 100.0
        } else {
            0.0
        };

        let status = if diff < -0.01 {
            ComparisonStatus::Better
        } else if diff > 0.01 {
            ComparisonStatus::Worse
        } else {
            ComparisonStatus::Neutral
        };

        Self {
            baseline,
            variant,
            diff,
            percent_change,
            status,
        }
    }

    /// Create a new MetricDiff for metrics where higher is better
    pub fn new_higher_is_better(baseline: f64, variant: f64) -> Self {
        let diff = variant - baseline;
        let percent_change = if baseline != 0.0 {
            (diff / baseline) * 100.0
        } else {
            0.0
        };

        let status = if diff > 0.01 {
            ComparisonStatus::Better
        } else if diff < -0.01 {
            ComparisonStatus::Worse
        } else {
            ComparisonStatus::Neutral
        };

        Self {
            baseline,
            variant,
            diff,
            percent_change,
            status,
        }
    }
}

/// Result of comparing two or more traces
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceComparison {
    /// The baseline trace (first trace)
    pub baseline: Trace,
    /// The variant traces being compared against baseline
    pub variants: Vec<Trace>,
    /// Cost comparison (if available)
    pub cost_diff: Option<MetricDiff>,
    /// Latency comparison (if available)
    pub latency_diff: Option<MetricDiff>,
    /// Token usage comparison (if available)
    pub token_diff: Option<MetricDiff>,
    /// Observations from baseline trace
    pub baseline_observations: Vec<Observation>,
    /// Observations from variant traces (in same order as variants)
    pub variant_observations: Vec<Vec<Observation>>,
}

/// Result of comparing two observations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservationComparison {
    /// The baseline observation
    pub baseline: Observation,
    /// The variant observation
    pub variant: Observation,
    /// Cost comparison (if available)
    pub cost_diff: Option<MetricDiff>,
    /// Latency comparison (if available)
    pub latency_diff: Option<MetricDiff>,
    /// Token usage comparison (if available)
    pub token_diff: Option<MetricDiff>,
}

// ============================================================================
// Golden Test Models
// ============================================================================

/// Input configuration for a golden test
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenTestInput {
    /// The prompt or input text
    pub prompt: String,
    /// The model to use (e.g., "gpt-3.5-turbo")
    pub model: String,
    /// Optional temperature parameter
    pub temperature: Option<f64>,
    /// Optional max_tokens parameter
    pub max_tokens: Option<i64>,
    /// Additional model parameters
    #[serde(default)]
    pub parameters: HashMap<String, serde_json::Value>,
}

/// Assertions for a golden test
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GoldenTestAssertions {
    /// Strings that must appear in the output
    #[serde(default)]
    pub output_contains: Vec<String>,
    /// Strings that must NOT appear in the output
    #[serde(default)]
    pub output_not_contains: Vec<String>,
    /// Maximum latency in milliseconds
    pub max_latency_ms: Option<f64>,
    /// Maximum cost in USD
    pub max_cost_usd: Option<f64>,
    /// Minimum semantic similarity score (0.0 to 1.0)
    pub min_similarity: Option<f64>,
    /// Maximum number of tokens
    pub max_tokens: Option<i64>,
    /// Custom evaluation function names
    #[serde(default)]
    pub eval_functions: Vec<String>,
}

/// A golden test case
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenTest {
    /// Test name
    pub name: String,
    /// Test version
    pub version: String,
    /// Test description
    #[serde(default)]
    pub description: String,
    /// Input configuration
    pub input: GoldenTestInput,
    /// Assertions to check
    #[serde(default)]
    pub assertions: GoldenTestAssertions,
    /// Expected output (for comparison)
    pub expected_output: String,
    /// Tags for categorizing tests
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Result of running a single assertion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertionResult {
    /// Assertion type (e.g., "output_contains", "max_latency_ms")
    pub assertion_type: String,
    /// Whether the assertion passed
    pub passed: bool,
    /// Expected value
    pub expected: String,
    /// Actual value
    pub actual: String,
    /// Optional error message
    pub message: Option<String>,
}

/// Result of running a golden test
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenTestResult {
    /// Test name
    pub test_name: String,
    /// Whether all assertions passed
    pub passed: bool,
    /// Individual assertion results
    pub assertions: Vec<AssertionResult>,
    /// The actual output from the LLM
    pub actual_output: String,
    /// Actual latency in milliseconds
    pub actual_latency_ms: Option<f64>,
    /// Actual cost in USD
    pub actual_cost_usd: Option<f64>,
    /// Actual token count
    pub actual_tokens: Option<i64>,
    /// Trace ID for the test run
    pub trace_id: Option<String>,
    /// When the test was run
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Summary of multiple test results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenTestSummary {
    /// Total number of tests run
    pub total_tests: usize,
    /// Number of tests that passed
    pub passed_tests: usize,
    /// Number of tests that failed
    pub failed_tests: usize,
    /// Individual test results
    pub results: Vec<GoldenTestResult>,
    /// Total duration in milliseconds
    pub duration_ms: f64,
    /// When the test suite was run
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

// ============================================================================
// Share Link Models
// ============================================================================

/// A shareable link to a trace
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareLink {
    /// Unique identifier for the share link (URL-safe)
    pub id: String,
    /// The trace ID being shared
    pub trace_id: String,
    /// Tenant ID (for multi-tenancy)
    pub tenant_id: Uuid,
    /// User who created the link
    pub created_by: Option<String>,
    /// Optional title for the shared view
    pub title: Option<String>,
    /// Optional observation ID to highlight
    pub highlight_span_id: Option<String>,
    /// When the link expires (None = never)
    pub expires_at: Option<DateTime<Utc>>,
    /// Whether the link is active
    pub is_active: bool,
    /// Number of times the link has been accessed
    pub access_count: i32,
    /// Last time the link was accessed
    pub last_accessed_at: Option<DateTime<Utc>>,
    /// When the link was created
    pub created_at: DateTime<Utc>,
}

impl ShareLink {
    /// Create a new share link with default values
    pub fn new(id: String, trace_id: String, tenant_id: Uuid) -> Self {
        Self {
            id,
            trace_id,
            tenant_id,
            created_by: None,
            title: None,
            highlight_span_id: None,
            expires_at: None,
            is_active: true,
            access_count: 0,
            last_accessed_at: None,
            created_at: Utc::now(),
        }
    }

    /// Check if the link has expired
    pub fn is_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            expires_at < Utc::now()
        } else {
            false
        }
    }

    /// Check if the link is valid (active and not expired)
    pub fn is_valid(&self) -> bool {
        self.is_active && !self.is_expired()
    }
}

/// Request to create a share link
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateShareLinkRequest {
    /// Optional title for the shared view
    pub title: Option<String>,
    /// Optional observation ID to highlight
    pub highlight_span_id: Option<String>,
    /// Expiration duration in seconds (None = never)
    pub expires_in_seconds: Option<i64>,
}

/// Response when a share link is created
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareLinkResponse {
    /// The share link details
    pub share_link: ShareLink,
    /// Full URL to access the shared trace
    pub url: String,
}

/// Shared trace view (public, no auth required)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedTraceView {
    /// The trace data
    pub trace: Trace,
    /// Observations for the trace
    pub observations: Vec<Observation>,
    /// Optional observation ID to highlight
    pub highlight_span_id: Option<String>,
    /// Title for the shared view
    pub title: Option<String>,
    /// When the share link was created
    pub shared_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trace_context_from_traceparent_valid() {
        // Valid traceparent: version-trace_id-parent_id-flags
        let traceparent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        let ctx =
            TraceContext::from_traceparent(traceparent).expect("Should parse valid traceparent");

        assert_eq!(ctx.traceparent, Some(traceparent.to_string()));
        assert_eq!(ctx.trace_id(), Some("0af7651916cd43dd8448eb211c80319c"));
        assert_eq!(ctx.parent_span_id(), Some("b7ad6b7169203331"));
        assert!(ctx.is_sampled());
    }

    #[test]
    fn test_trace_context_from_traceparent_not_sampled() {
        let traceparent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-00";
        let ctx =
            TraceContext::from_traceparent(traceparent).expect("Should parse valid traceparent");

        assert!(!ctx.is_sampled());
    }

    #[test]
    fn test_trace_context_from_traceparent_invalid_version() {
        // Invalid version (not 2 hex chars)
        assert!(TraceContext::from_traceparent(
            "000-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"
        )
        .is_none());
        assert!(TraceContext::from_traceparent(
            "zz-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"
        )
        .is_none());
    }

    #[test]
    fn test_trace_context_from_traceparent_invalid_trace_id() {
        // Invalid trace_id (not 32 hex chars)
        assert!(
            TraceContext::from_traceparent("00-0af7651916cd43dd-b7ad6b7169203331-01").is_none()
        );
        // All zeros is invalid
        assert!(TraceContext::from_traceparent(
            "00-00000000000000000000000000000000-b7ad6b7169203331-01"
        )
        .is_none());
    }

    #[test]
    fn test_trace_context_from_traceparent_invalid_parent_id() {
        // Invalid parent_id (not 16 hex chars)
        assert!(
            TraceContext::from_traceparent("00-0af7651916cd43dd8448eb211c80319c-b7ad6b71-01")
                .is_none()
        );
        // All zeros is invalid
        assert!(TraceContext::from_traceparent(
            "00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01"
        )
        .is_none());
    }

    #[test]
    fn test_trace_context_from_traceparent_invalid_format() {
        // Missing parts
        assert!(TraceContext::from_traceparent(
            "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331"
        )
        .is_none());
        assert!(TraceContext::from_traceparent("invalid").is_none());
        assert!(TraceContext::from_traceparent("").is_none());
    }

    #[test]
    fn test_trace_context_with_tracestate() {
        let traceparent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        let mut ctx = TraceContext::from_traceparent(traceparent).expect("Should parse");
        ctx.tracestate = Some("congo=t61rcWkgMzE,rojo=00f067aa0ba902b7".to_string());

        assert!(ctx.tracestate.is_some());
        assert_eq!(
            ctx.tracestate.as_ref().unwrap(),
            "congo=t61rcWkgMzE,rojo=00f067aa0ba902b7"
        );
    }

    #[test]
    fn test_trace_context_default() {
        let ctx = TraceContext::default();
        assert!(ctx.traceparent.is_none());
        assert!(ctx.tracestate.is_none());
        assert!(ctx.trace_id().is_none());
        assert!(ctx.parent_span_id().is_none());
        assert!(!ctx.is_sampled());
    }
}
