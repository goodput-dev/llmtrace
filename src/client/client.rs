//! Client implementation for interacting with the tracing system

use crate::config::Config;
use crate::error::Error;
use crate::messaging::{ConnectionConfig, Message, MessagingLayer};
use crate::models::ObservationType;
use crate::tracer::Tracer;
use chrono::Utc;
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// LLMTraceClient is the main client for interacting with the LLMTrace system
pub struct LLMTraceClient {
    /// Configuration for the client
    config: Config,
    /// Tracer for creating and managing traces and observations
    #[allow(dead_code)] // Used in future implementation
    tracer: Arc<Tracer>,
    /// Messaging layer for communication with the collector
    messaging: Option<Arc<Mutex<MessagingLayer>>>,
}

impl LLMTraceClient {
    /// Create a new LLMTraceClient with the given configuration
    pub async fn new(config: Config) -> Result<Self, Error> {
        let tracer = Arc::new(Tracer::new());

        // Initialize the messaging layer based on configuration
        let messaging = Self::initialize_messaging(&config).await?;

        Ok(Self {
            config,
            tracer,
            messaging,
        })
    }

    /// Initialize the messaging layer based on configuration
    async fn initialize_messaging(
        config: &Config,
    ) -> Result<Option<Arc<Mutex<MessagingLayer>>>, Error> {
        if !config.tracing_enabled {
            return Ok(None);
        }

        // Create connection configuration
        let connection_config = ConnectionConfig {
            url: config.get_nng_url().to_string(),
            connect_timeout: std::time::Duration::from_secs(5),
            send_timeout: std::time::Duration::from_secs(1),
            recv_timeout: std::time::Duration::from_secs(5),
            max_retries: 3,
            retry_delay: std::time::Duration::from_millis(100),
            tls_config: None, // TODO: Add TLS configuration support
        };

        // Create messaging layer (client side - connects to URL)
        let messaging = MessagingLayer::new_client(connection_config).await?;

        Ok(Some(Arc::new(Mutex::new(messaging))))
    }

    /// Send a message to the collector
    async fn send_message(&self, message: Message) -> Result<Option<serde_json::Value>, Error> {
        if let Some(messaging) = &self.messaging {
            let mut messaging_guard = messaging.lock().await;
            messaging_guard.send_message(message).await
        } else {
            Ok(None)
        }
    }

    /// Start a new observation (replay of another observation)
    ///
    /// This helper method creates a new observation as a replay of a source observation.
    /// The source observation's configuration can be retrieved from the API endpoint:
    /// GET /api/observations/:id/replay-config
    ///
    /// The new observation will have `replay_source_id` set to link it to the original.
    pub async fn start_observation_replay(
        &self,
        project_id: String,
        trace_id: Option<String>,
        parent_observation_id: Option<String>,
        replay_source_id: String, // ID of the observation being replayed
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
        // Add replay_source_id to metadata
        let mut meta = metadata.unwrap_or_default();
        meta.insert(
            "replay_source_id".to_string(),
            Some(serde_json::json!(replay_source_id)),
        );

        // Call the regular start_observation method
        self.start_observation(
            project_id,
            trace_id,
            parent_observation_id,
            name,
            observation_type,
            environment,
            version,
            Some(meta),
            model,
            model_parameters,
            input,
            prompt_id,
            prompt_name,
            prompt_version,
        )
        .await
    }

    /// Start a new observation
    pub async fn start_observation(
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
        if !self.config.tracing_enabled {
            // Return a placeholder ID when tracing is disabled
            return Ok("noop-observation-id".to_string());
        }

        let observation_id = uuid::Uuid::new_v4().to_string();

        // Create the observation message
        let message = Message::CreateObservation {
            observation_type: observation_type.to_string(),
            id: observation_id.clone(),
            trace_id,
            project_id: Some(project_id),
            environment,
            start_time: Some(Utc::now().to_rfc3339()),
            end_time: None,
            name,
            metadata: metadata.map(|m| {
                let mut clean_metadata = HashMap::new();
                for (k, v) in m {
                    if let Some(val) = v {
                        clean_metadata.insert(k, val);
                    }
                }
                serde_json::to_value(clean_metadata).unwrap_or_default()
            }),
            parent_observation_id,
            level: Some("DEFAULT".to_string()),
            status_message: None,
            version,
            model,
            internal_model_id: None,
            model_parameters,
            input,
            output: None,
            completion_start_time: None,
            prompt_id,
            prompt_name,
            prompt_version: prompt_version.map(|v| v.to_string()),
            latency: None,
            time_to_first_token: None,
            usage_details: None,
            cost_details: None,
            provided_cost_details: None,
            input_cost: None,
            output_cost: None,
            total_cost: None,
            input_usage: None,
            output_usage: None,
            total_usage: None,
            traceparent: None,
            tracestate: None,
        };

        self.send_message(message).await?;

        Ok(observation_id)
    }

    /// End an observation
    pub async fn end_observation(
        &self,
        observation_id: String,
        output: Option<JsonValue>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        status_message: Option<String>,
        usage_details: Option<JsonValue>,
        cost_details: Option<JsonValue>,
        latency: Option<f64>,
        time_to_first_token: Option<f64>,
    ) -> Result<(), Error> {
        if !self.config.tracing_enabled {
            return Ok(());
        }

        // Create the update observation message
        let message = Message::UpdateObservation {
            id: observation_id,
            end_time: Some(Utc::now().to_rfc3339()),
            output,
            metadata: metadata.map(|m| {
                let mut clean_metadata = HashMap::new();
                for (k, v) in m {
                    if let Some(val) = v {
                        clean_metadata.insert(k, val);
                    }
                }
                serde_json::to_value(clean_metadata).unwrap_or_default()
            }),
            status_message,
            usage_details,
            cost_details,
            latency,
            time_to_first_token,
        };

        self.send_message(message).await?;

        Ok(())
    }

    /// Create a new trace
    pub async fn create_trace(
        &self,
        project_id: String,
        name: Option<String>,
        environment: Option<String>,
        tags: Option<Vec<String>>,
        bookmarked: Option<bool>,
        public: Option<bool>,
        release: Option<String>,
        version: Option<String>,
        input: Option<JsonValue>,
        output: Option<JsonValue>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        session_id: Option<String>,
        user_id: Option<String>,
    ) -> Result<String, Error> {
        if !self.config.tracing_enabled {
            return Ok("noop-trace-id".to_string());
        }

        let trace_id = uuid::Uuid::new_v4().to_string();

        // Create the trace message
        let message = Message::CreateTrace {
            id: trace_id.clone(),
            name,
            timestamp: Some(Utc::now().to_rfc3339()),
            environment,
            tags,
            bookmarked,
            public,
            release,
            version,
            input,
            output,
            metadata: metadata.map(|m| {
                let mut clean_metadata = HashMap::new();
                for (k, v) in m {
                    if let Some(val) = v {
                        clean_metadata.insert(k, val);
                    }
                }
                serde_json::to_value(clean_metadata).unwrap_or_default()
            }),
            session_id,
            user_id,
            project_id: Some(project_id),
        };

        self.send_message(message).await?;

        Ok(trace_id)
    }

    /// Update a trace
    pub async fn update_trace(
        &self,
        trace_id: String,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<HashMap<String, Option<JsonValue>>>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error> {
        if !self.config.tracing_enabled {
            return Ok(());
        }

        // Create the update trace message
        let message = Message::UpdateTrace {
            id: trace_id,
            name,
            user_id,
            metadata: metadata.map(|m| {
                let mut clean_metadata = HashMap::new();
                for (k, v) in m {
                    if let Some(val) = v {
                        clean_metadata.insert(k, val);
                    }
                }
                serde_json::to_value(clean_metadata).unwrap_or_default()
            }),
            tags,
            public,
        };

        self.send_message(message).await?;

        Ok(())
    }

    /// Create a score
    pub async fn create_score(
        &self,
        trace_id: Option<String>,
        observation_id: Option<String>,
        name: String,
        value: f64,
        comment: Option<String>,
    ) -> Result<String, Error> {
        if !self.config.tracing_enabled {
            return Ok("noop-score-id".to_string());
        }

        let score_id = uuid::Uuid::new_v4().to_string();

        // Create the score message
        let message = Message::CreateScore {
            id: score_id.clone(),
            trace_id,
            observation_id,
            name,
            value,
            comment,
            timestamp: Some(Utc::now().to_rfc3339()),
        };

        self.send_message(message).await?;

        Ok(score_id)
    }

    /// Flush pending data
    pub async fn flush(&self) -> Result<(), Error> {
        if !self.config.tracing_enabled {
            return Ok(());
        }

        let message = Message::Flush;
        self.send_message(message).await?;

        Ok(())
    }

    /// Shutdown the client
    pub async fn shutdown(&self) -> Result<(), Error> {
        if let Some(messaging) = &self.messaging {
            let messaging_guard = messaging.lock().await;
            messaging_guard.close().await?;
        }
        Ok(())
    }

    /// Health check
    pub async fn health_check(&self) -> Result<serde_json::Value, Error> {
        if !self.config.tracing_enabled {
            return Ok(serde_json::json!({
                "status": "disabled",
                "timestamp": Utc::now().to_rfc3339()
            }));
        }

        let message = Message::HealthCheck;
        match self.send_message(message).await? {
            Some(response) => Ok(response),
            None => Ok(serde_json::json!({
                "status": "no_response",
                "timestamp": Utc::now().to_rfc3339()
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_client_creation() {
        // Disable tracing for unit tests
        let config = Config {
            tracing_enabled: false,
            ..Default::default()
        };
        let client = LLMTraceClient::new(config).await;
        assert!(
            client.is_ok(),
            "Client creation should succeed with tracing disabled"
        );
    }

    #[tokio::test]
    async fn test_health_check_disabled() {
        let config = Config {
            tracing_enabled: false,
            ..Default::default()
        };
        let client = LLMTraceClient::new(config).await.unwrap();

        let health = client.health_check().await.unwrap();
        assert_eq!(health["status"], "disabled");
    }
}
