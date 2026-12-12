//! Plugin API exposed to Rhai scripts
//!
//! This module provides safe APIs that Rhai scripts can use to interact with
//! observations, traces, and add metadata.

use rhai::{Dynamic, Engine, Map};
use serde_json::Value as JsonValue;

/// Plugin API providing helper functions for Rhai scripts
pub struct PluginApi;

impl PluginApi {
    /// Register all API functions with the Rhai engine
    pub fn register(engine: &mut Engine) {
        // Metadata manipulation functions
        engine.register_fn("set_metadata", Self::set_metadata);
        engine.register_fn("get_metadata", Self::get_metadata);
        engine.register_fn("has_metadata", Self::has_metadata);
        engine.register_fn("remove_metadata", Self::remove_metadata);

        // Helper functions
        engine.register_fn("log", Self::log);
        engine.register_fn("warn", Self::warn);
        engine.register_fn("error", Self::error);

        // JSON parsing
        engine.register_fn("parse_json", Self::parse_json);
        engine.register_fn("to_json", Self::to_json);

        // String manipulation
        engine.register_fn("count_tokens", Self::count_tokens_simple);
        engine.register_fn("extract_pattern", Self::extract_pattern);

        // Timing helpers
        engine.register_fn("duration_ms", Self::duration_ms);
    }

    /// Set metadata on an observation/trace
    pub fn set_metadata(
        data: &mut Map,
        key: String,
        value: Dynamic,
    ) -> Result<(), Box<rhai::EvalAltResult>> {
        data.insert(key.into(), value);
        Ok(())
    }

    /// Get metadata from an observation/trace
    pub fn get_metadata(data: &Map, key: String) -> Dynamic {
        data.get(key.as_str()).cloned().unwrap_or(Dynamic::UNIT)
    }

    /// Check if metadata exists
    pub fn has_metadata(data: &Map, key: String) -> bool {
        data.contains_key(key.as_str())
    }

    /// Remove metadata
    pub fn remove_metadata(data: &mut Map, key: String) -> Dynamic {
        data.remove(key.as_str()).unwrap_or(Dynamic::UNIT)
    }

    /// Log a message (info level)
    pub fn log(message: String) {
        tracing::info!("[Plugin] {}", message);
    }

    /// Log a warning message
    pub fn warn(message: String) {
        tracing::warn!("[Plugin] {}", message);
    }

    /// Log an error message
    pub fn error(message: String) {
        tracing::error!("[Plugin] {}", message);
    }

    /// Parse JSON string to Dynamic
    pub fn parse_json(json_str: String) -> Result<Dynamic, Box<rhai::EvalAltResult>> {
        serde_json::from_str::<JsonValue>(&json_str)
            .map(|v| Self::json_to_dynamic(&v))
            .map_err(|e| format!("JSON parse error: {}", e).into())
    }

    /// Convert Dynamic to JSON string
    pub fn to_json(value: Dynamic) -> Result<String, Box<rhai::EvalAltResult>> {
        // Convert Dynamic back to serde_json::Value for serialization
        // This is a simplified version - you'd need more comprehensive conversion
        Ok(format!("{:?}", value))
    }

    /// Simple token counter (counts words, can be enhanced with proper tokenizer)
    pub fn count_tokens_simple(text: String) -> i64 {
        text.split_whitespace().count() as i64
    }

    /// Extract pattern from text using simple string matching
    pub fn extract_pattern(text: String, pattern: String) -> String {
        if let Some(idx) = text.find(&pattern) {
            let start = idx;
            let end = (idx + pattern.len()).min(text.len());
            text[start..end].to_string()
        } else {
            String::new()
        }
    }

    /// Calculate duration in milliseconds between two timestamps
    pub fn duration_ms(
        start_str: String,
        end_str: String,
    ) -> Result<i64, Box<rhai::EvalAltResult>> {
        use chrono::DateTime;

        let start = DateTime::parse_from_rfc3339(&start_str)
            .map_err(|e| format!("Failed to parse start time: {}", e))?;
        let end = DateTime::parse_from_rfc3339(&end_str)
            .map_err(|e| format!("Failed to parse end time: {}", e))?;

        let duration = end.signed_duration_since(start);
        Ok(duration.num_milliseconds())
    }

    /// Convert serde_json::Value to Rhai Dynamic
    fn json_to_dynamic(value: &JsonValue) -> Dynamic {
        match value {
            JsonValue::Null => Dynamic::UNIT,
            JsonValue::Bool(b) => Dynamic::from(*b),
            JsonValue::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Dynamic::from(i)
                } else if let Some(f) = n.as_f64() {
                    Dynamic::from(f)
                } else {
                    Dynamic::UNIT
                }
            }
            JsonValue::String(s) => Dynamic::from(s.clone()),
            JsonValue::Array(arr) => {
                let vec: Vec<Dynamic> = arr.iter().map(Self::json_to_dynamic).collect();
                Dynamic::from(vec)
            }
            JsonValue::Object(obj) => {
                let mut map = Map::new();
                for (k, v) in obj {
                    map.insert(k.clone().into(), Self::json_to_dynamic(v));
                }
                Dynamic::from(map)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_counting() {
        let text = "Hello world this is a test".to_string();
        assert_eq!(PluginApi::count_tokens_simple(text), 6);
    }

    #[test]
    fn test_extract_pattern() {
        let text = "The quick brown fox".to_string();
        let pattern = "quick".to_string();
        assert_eq!(PluginApi::extract_pattern(text, pattern), "quick");
    }
}
