//! Hook system for plugins
//!
//! Defines hook points where plugins can be executed in the observation/trace lifecycle

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Hook points in the observation/trace lifecycle
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HookPoint {
    /// Before an observation is created
    BeforeObservationCreate,
    /// After an observation is created
    AfterObservationCreate,
    /// Before an observation is stored in the database
    BeforeObservationStore,
    /// After an observation is stored in the database
    AfterObservationStore,
    /// Before an observation is completed (end_time set)
    BeforeObservationComplete,
    /// After an observation is completed
    AfterObservationComplete,

    /// Before a trace is created
    BeforeTraceCreate,
    /// After a trace is created
    AfterTraceCreate,
    /// Before a trace is stored in the database
    BeforeTraceStore,
    /// After a trace is stored in the database
    AfterTraceStore,
    /// Before a trace is completed
    BeforeTraceComplete,
    /// After a trace is completed
    AfterTraceComplete,

    /// Custom hook point (for user-defined hooks)
    Custom(u32),
}

impl HookPoint {
    /// Get the name of the hook point as a string
    pub fn as_str(&self) -> &'static str {
        match self {
            HookPoint::BeforeObservationCreate => "before_observation_create",
            HookPoint::AfterObservationCreate => "after_observation_create",
            HookPoint::BeforeObservationStore => "before_observation_store",
            HookPoint::AfterObservationStore => "after_observation_store",
            HookPoint::BeforeObservationComplete => "before_observation_complete",
            HookPoint::AfterObservationComplete => "after_observation_complete",
            HookPoint::BeforeTraceCreate => "before_trace_create",
            HookPoint::AfterTraceCreate => "after_trace_create",
            HookPoint::BeforeTraceStore => "before_trace_store",
            HookPoint::AfterTraceStore => "after_trace_store",
            HookPoint::BeforeTraceComplete => "before_trace_complete",
            HookPoint::AfterTraceComplete => "after_trace_complete",
            HookPoint::Custom(_) => "custom",
        }
    }
}

/// Context provided to plugin hooks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookContext {
    /// The hook point being executed
    pub hook: HookPoint,
    /// Additional metadata that can be passed to the plugin
    pub metadata: HashMap<String, serde_json::Value>,
    /// Component name (e.g., "llm", "database", "api")
    pub component: Option<String>,
    /// Environment (e.g., "development", "production")
    pub environment: Option<String>,
}

impl HookContext {
    /// Create a new hook context
    pub fn new(hook: HookPoint) -> Self {
        Self {
            hook,
            metadata: HashMap::new(),
            component: None,
            environment: None,
        }
    }

    /// Set a metadata value
    pub fn set_metadata(&mut self, key: impl Into<String>, value: serde_json::Value) {
        self.metadata.insert(key.into(), value);
    }

    /// Get a metadata value
    pub fn get_metadata(&self, key: &str) -> Option<&serde_json::Value> {
        self.metadata.get(key)
    }

    /// Set the component name
    pub fn with_component(mut self, component: impl Into<String>) -> Self {
        self.component = Some(component.into());
        self
    }

    /// Set the environment
    pub fn with_environment(mut self, environment: impl Into<String>) -> Self {
        self.environment = Some(environment.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hook_point_as_str() {
        assert_eq!(
            HookPoint::BeforeObservationCreate.as_str(),
            "before_observation_create"
        );
        assert_eq!(HookPoint::AfterTraceStore.as_str(), "after_trace_store");
    }

    #[test]
    fn test_hook_context() {
        let mut ctx = HookContext::new(HookPoint::BeforeObservationCreate);
        ctx.set_metadata("test_key", serde_json::json!("test_value"));

        assert_eq!(
            ctx.get_metadata("test_key"),
            Some(&serde_json::json!("test_value"))
        );
        assert!(ctx.component.is_none());

        let ctx2 = ctx.with_component("llm");
        assert_eq!(ctx2.component, Some("llm".to_string()));
    }
}
