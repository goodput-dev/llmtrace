//! Plugin system for llmtrace using Rhai scripts
//!
//! This module provides a flexible plugin system that allows extending llmtrace functionality
//! through Rhai scripts. Plugins can hook into various points in the observation/trace lifecycle
//! and add/modify metadata, transform data, and implement custom logic.

mod api;
mod engine;
mod hooks;
mod watcher;

pub use api::PluginApi;
pub use engine::{Plugin, PluginConfig, PluginEngine};
pub use hooks::{HookContext, HookPoint};
pub use watcher::{PluginFileEvent, PluginWatcher};

use crate::error::Error;
use crate::models::{Observation, Trace};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Result type for plugin operations
pub type PluginResult<T> = Result<T, Error>;

/// Plugin manager that coordinates all plugins
pub struct PluginManager {
    /// The plugin engine that runs Rhai scripts
    engine: Arc<RwLock<PluginEngine>>,
}

impl PluginManager {
    /// Create a new plugin manager
    pub fn new() -> Self {
        Self {
            engine: Arc::new(RwLock::new(PluginEngine::new())),
        }
    }

    /// Load a plugin from a file
    pub async fn load_plugin(&self, path: &str) -> PluginResult<()> {
        let mut engine = self.engine.write().await;
        engine.load_plugin(path).await
    }

    /// Load all plugins from a directory
    pub async fn load_plugins_from_directory(&self, dir: &str) -> PluginResult<()> {
        let mut engine = self.engine.write().await;
        engine.load_plugins_from_directory(dir).await
    }

    /// Execute a hook for an observation
    pub async fn execute_observation_hook(
        &self,
        hook: HookPoint,
        observation: &mut Observation,
    ) -> PluginResult<()> {
        let engine = self.engine.read().await;
        engine.execute_observation_hook(hook, observation).await
    }

    /// Execute a hook for a trace
    pub async fn execute_trace_hook(&self, hook: HookPoint, trace: &mut Trace) -> PluginResult<()> {
        let engine = self.engine.read().await;
        engine.execute_trace_hook(hook, trace).await
    }

    /// Get the number of loaded plugins
    pub async fn plugin_count(&self) -> usize {
        let engine = self.engine.read().await;
        engine.plugin_count()
    }

    /// Reload a specific plugin by path
    pub async fn reload_plugin(&self, path: &str) -> PluginResult<()> {
        let mut engine = self.engine.write().await;
        engine.reload_plugin(path).await
    }

    /// Remove a plugin by path
    pub async fn remove_plugin(&self, path: &str) -> PluginResult<()> {
        let mut engine = self.engine.write().await;
        engine.remove_plugin(path).await
    }

    /// Get all loaded plugin configurations
    pub async fn get_plugin_configs(&self) -> Vec<PluginConfig> {
        let engine = self.engine.read().await;
        engine.get_plugin_configs()
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_manager_creation() {
        let manager = PluginManager::new();
        assert_eq!(manager.plugin_count().await, 0);
    }
}
