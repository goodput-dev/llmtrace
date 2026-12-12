//! Core tracing functionality

use crate::error::Error;
use crate::models::{
    Observation, ObservationLevel, ObservationType, Trace, DEFAULT_ADMIN_TENANT_ID,
};
use chrono::{DateTime, Utc};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Tracer is responsible for creating and managing traces and observations
pub struct Tracer {
    /// Active traces
    traces: Arc<Mutex<HashMap<String, Trace>>>,
    /// Active observations
    observations: Arc<Mutex<HashMap<String, Observation>>>,
}

impl Default for Tracer {
    fn default() -> Self {
        Self::new()
    }
}

impl Tracer {
    /// Create a new tracer
    pub fn new() -> Self {
        Self {
            traces: Arc::new(Mutex::new(HashMap::new())),
            observations: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Create a new trace
    pub fn start_trace(
        &self,
        project_id: String,
        name: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        environment: Option<String>,
        release: Option<String>,
        version: Option<String>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        tags: Option<Vec<String>>,
    ) -> Result<String, Error> {
        let trace_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        let trace = Trace {
            id: trace_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name,
            timestamp: Some(now),
            environment: Some(environment.unwrap_or_else(|| "default".to_string())),
            tags: Some(tags.unwrap_or_default()),
            bookmarked: Some(false),
            public: Some(false),
            release,
            version,
            input: None,
            output: None,
            metadata: Some(metadata.unwrap_or_default()),
            created_at: Some(now),
            updated_at: Some(now),
            session_id,
            user_id,
            project_id: Some(project_id),
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };

        self.traces
            .lock()
            .map_err(|_| Error::General("Failed to acquire trace lock".to_string()))?
            .insert(trace_id.clone(), trace);
        Ok(trace_id)
    }

    /// Update an existing trace
    pub fn update_trace(
        &self,
        trace_id: String,
        name: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        version: Option<String>,
        input: Option<JsonValue>,
        output: Option<JsonValue>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error> {
        let mut traces = self
            .traces
            .lock()
            .map_err(|_| Error::General("Failed to acquire trace lock".to_string()))?;
        if let Some(trace) = traces.get_mut(&trace_id) {
            if let Some(name) = name {
                trace.name = Some(name);
            }
            if let Some(user_id) = user_id {
                trace.user_id = Some(user_id);
            }
            if let Some(session_id) = session_id {
                trace.session_id = Some(session_id);
            }
            if let Some(version) = version {
                trace.version = Some(version);
            }
            if let Some(input) = input {
                trace.input = Some(input);
            }
            if let Some(output) = output {
                trace.output = Some(output);
            }
            if let Some(metadata) = metadata {
                trace.metadata = Some(metadata);
            }
            if let Some(tags) = tags {
                trace.tags = Some(tags);
            }
            if let Some(public) = public {
                trace.public = Some(public);
            }
            trace.updated_at = Some(Utc::now());
            Ok(())
        } else {
            Err(Error::General("Trace not found".to_string()))
        }
    }

    /// Create a new observation
    pub fn start_observation(
        &self,
        project_id: String,
        trace_id: Option<String>,
        parent_observation_id: Option<String>,
        name: Option<String>,
        observation_type: ObservationType,
        environment: Option<String>,
        version: Option<String>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        model: Option<String>,
        model_parameters: Option<JsonValue>,
        input: Option<JsonValue>,
        prompt_id: Option<String>,
        prompt_name: Option<String>,
        prompt_version: Option<i32>,
    ) -> Result<String, Error> {
        let observation_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        let observation = Observation {
            id: observation_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            trace_id,
            project_id,
            environment: environment.unwrap_or_else(|| "default".to_string()),
            observation_type,
            start_time: now,
            end_time: None,
            name,
            metadata: metadata.unwrap_or_default(),
            parent_observation_id,
            replay_source_id: None,
            level: ObservationLevel::Default,
            status_message: None,
            version,
            created_at: now,
            updated_at: now,
            model,
            internal_model_id: None,
            model_parameters,
            input,
            output: None,
            completion_start_time: None,
            prompt_id,
            prompt_name,
            prompt_version,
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
        };

        self.observations
            .lock()
            .map_err(|_| Error::General("Failed to acquire observation lock".to_string()))?
            .insert(observation_id.clone(), observation);
        Ok(observation_id)
    }

    /// End an observation
    pub fn end_observation(&self, observation_id: String) -> Result<(), Error> {
        let mut observations = self
            .observations
            .lock()
            .map_err(|_| Error::General("Failed to acquire observation lock".to_string()))?;
        if let Some(observation) = observations.get_mut(&observation_id) {
            observation.end_time = Some(Utc::now());
            observation.updated_at = Utc::now();

            // Calculate latency if we have start and end times
            if let Some(end_time) = observation.end_time {
                let latency = end_time
                    .signed_duration_since(observation.start_time)
                    .num_milliseconds() as f64
                    / 1000.0;
                observation.latency = Some(latency);
            }

            Ok(())
        } else {
            Err(Error::General("Observation not found".to_string()))
        }
    }

    /// Update an observation with new information
    pub fn update_observation(
        &self,
        observation_id: String,
        name: Option<String>,
        input: Option<JsonValue>,
        output: Option<JsonValue>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        version: Option<String>,
        level: Option<ObservationLevel>,
        status_message: Option<String>,
        completion_start_time: Option<DateTime<Utc>>,
        model: Option<String>,
        model_parameters: Option<JsonValue>,
        usage_details: Option<HashMap<String, i64>>,
        cost_details: Option<HashMap<String, f64>>,
        prompt_id: Option<String>,
        prompt_name: Option<String>,
        prompt_version: Option<i32>,
    ) -> Result<(), Error> {
        let mut observations = self
            .observations
            .lock()
            .map_err(|_| Error::General("Failed to acquire observation lock".to_string()))?;
        if let Some(observation) = observations.get_mut(&observation_id) {
            if let Some(name) = name {
                observation.name = Some(name);
            }
            if let Some(input) = input {
                observation.input = Some(input);
            }
            if let Some(output) = output {
                observation.output = Some(output);
            }
            if let Some(metadata) = metadata {
                observation.metadata = metadata;
            }
            if let Some(version) = version {
                observation.version = Some(version);
            }
            if let Some(level) = level {
                observation.level = level;
            }
            if let Some(status_message) = status_message {
                observation.status_message = Some(status_message);
            }
            if let Some(completion_start_time) = completion_start_time {
                observation.completion_start_time = Some(completion_start_time);

                // Calculate time to first token if we have start and completion start times
                if let Some(completion_start_time) = observation.completion_start_time {
                    let time_to_first_token = completion_start_time
                        .signed_duration_since(observation.start_time)
                        .num_milliseconds() as f64
                        / 1000.0;
                    observation.time_to_first_token = Some(time_to_first_token);
                }
            }
            if let Some(model) = model {
                observation.model = Some(model);
            }
            if let Some(model_parameters) = model_parameters {
                observation.model_parameters = Some(model_parameters);
            }
            if let Some(usage_details) = usage_details {
                observation.usage_details = usage_details;

                // Update aggregated usage counts
                observation.input_usage = *observation.usage_details.get("input").unwrap_or(&0);
                observation.output_usage = *observation.usage_details.get("output").unwrap_or(&0);
                observation.total_usage = *observation.usage_details.get("total").unwrap_or(&0);
            }
            if let Some(cost_details) = cost_details {
                observation.provided_cost_details = cost_details.clone();
                observation.cost_details = cost_details;

                // Update aggregated cost values
                observation.input_cost = observation.cost_details.get("input").copied();
                observation.output_cost = observation.cost_details.get("output").copied();
                observation.total_cost = observation.cost_details.get("total").copied();
            }
            if let Some(prompt_id) = prompt_id {
                observation.prompt_id = Some(prompt_id);
            }
            if let Some(prompt_name) = prompt_name {
                observation.prompt_name = Some(prompt_name);
            }
            if let Some(prompt_version) = prompt_version {
                observation.prompt_version = Some(prompt_version);
            }

            observation.updated_at = Utc::now();
            Ok(())
        } else {
            Err(Error::General("Observation not found".to_string()))
        }
    }

    /// Create a score for a trace or observation
    pub fn create_score(
        &self,
        _project_id: String,
        _trace_id: Option<String>,
        _observation_id: Option<String>,
        _name: String,
        _value: Option<f64>,
        _string_value: Option<String>,
        _data_type: crate::models::ScoreDataType,
        _source: crate::models::ScoreSource,
        _comment: Option<String>,
        _author_user_id: Option<String>,
        _session_id: Option<String>,
        _dataset_run_id: Option<String>,
        _metadata: Option<HashMap<String, Option<JsonValue>>>,
        _config_id: Option<String>,
        _queue_id: Option<String>,
    ) -> Result<String, Error> {
        // In a real implementation, this would create a score and store it
        // For now, we'll just return a placeholder ID
        let score_id = Uuid::new_v4().to_string();
        Ok(score_id)
    }
}
