//! Plugin engine that loads and executes Rhai scripts
//!
//! This module provides the core functionality for loading Rhai scripts,
//! managing plugin state, and executing plugins at hook points.

use super::api::PluginApi;
use super::hooks::HookPoint;
use crate::error::Error;
use crate::models::{Observation, Trace};
use rhai::{Dynamic, Engine as RhaiEngine, Map, Scope, AST};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::{debug, error, info, warn};

/// Configuration for a plugin
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    /// Name of the plugin
    pub name: String,
    /// Description of what the plugin does
    pub description: Option<String>,
    /// Version of the plugin
    pub version: Option<String>,
    /// Hook points this plugin subscribes to
    pub hooks: Vec<String>,
    /// Component this plugin is specific to (if any)
    pub component: Option<String>,
    /// Whether the plugin is enabled
    pub enabled: bool,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            name: "unnamed".to_string(),
            description: None,
            version: None,
            hooks: Vec::new(),
            component: None,
            enabled: true,
        }
    }
}

/// A loaded plugin with its script and configuration
pub struct Plugin {
    /// Plugin configuration
    pub config: PluginConfig,
    /// Compiled AST of the plugin script
    ast: AST,
    /// File path the plugin was loaded from
    path: PathBuf,
}

impl Plugin {
    /// Create a new plugin from a script file
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let script = std::fs::read_to_string(path)
            .map_err(|e| Error::General(format!("Failed to read plugin file: {}", e)))?;

        Self::from_script(&script, path)
    }

    /// Create a plugin from a script string
    pub fn from_script(script: &str, path: impl AsRef<Path>) -> Result<Self, Error> {
        // Create a temporary engine to compile the script
        let mut engine = RhaiEngine::new();
        PluginApi::register(&mut engine);

        // Compile the script
        let ast = engine
            .compile(script)
            .map_err(|e| Error::General(format!("Failed to compile plugin script: {}", e)))?;

        // Try to extract configuration from the script
        // Plugins can define a config() function that returns configuration
        let config = Self::extract_config(&engine, &ast).unwrap_or_default();

        Ok(Self {
            config,
            ast,
            path: path.as_ref().to_path_buf(),
        })
    }

    /// Extract configuration from the plugin script
    fn extract_config(engine: &RhaiEngine, ast: &AST) -> Option<PluginConfig> {
        let mut scope = Scope::new();

        // Try to call the config() function if it exists
        match engine.call_fn::<Map>(&mut scope, ast, "config", ()) {
            Ok(map) => {
                // Convert Rhai map to PluginConfig
                let name = map
                    .get("name")
                    .and_then(|v| v.clone().try_cast::<String>())
                    .unwrap_or_else(|| "unnamed".to_string());

                let description = map
                    .get("description")
                    .and_then(|v| v.clone().try_cast::<String>());

                let version = map
                    .get("version")
                    .and_then(|v| v.clone().try_cast::<String>());

                let hooks = map
                    .get("hooks")
                    .and_then(|v| v.clone().try_cast::<Vec<Dynamic>>())
                    .map(|vec| {
                        vec.into_iter()
                            .filter_map(|d| d.try_cast::<String>())
                            .collect()
                    })
                    .unwrap_or_default();

                let component = map
                    .get("component")
                    .and_then(|v| v.clone().try_cast::<String>());

                let enabled = map
                    .get("enabled")
                    .and_then(|v| v.clone().try_cast::<bool>())
                    .unwrap_or(true);

                Some(PluginConfig {
                    name,
                    description,
                    version,
                    hooks,
                    component,
                    enabled,
                })
            }
            Err(_) => None,
        }
    }
}

/// Plugin execution limits configuration
#[derive(Debug, Clone)]
pub struct PluginLimits {
    /// Maximum number of operations before script is terminated (prevents infinite loops)
    pub max_operations: u64,
    /// Maximum call stack depth (prevents deep recursion)
    pub max_call_levels: usize,
    /// Maximum expression nesting depth
    pub max_expr_depth: usize,
    /// Maximum function expression nesting depth
    pub max_function_expr_depth: usize,
    /// Maximum string length
    pub max_string_size: usize,
    /// Maximum array size
    pub max_array_size: usize,
    /// Maximum map size
    pub max_map_size: usize,
    /// Maximum execution time in seconds (0 = no timeout)
    pub timeout_seconds: u64,
}

impl Default for PluginLimits {
    fn default() -> Self {
        Self {
            max_operations: 10_000,      // Terminate after 10k operations
            max_call_levels: 32,         // Max 32 nested calls
            max_expr_depth: 64,          // Max expression depth
            max_function_expr_depth: 64, // Max function expression depth
            max_string_size: 1_000_000,  // 1MB max string
            max_array_size: 10_000,      // Max 10k array elements
            max_map_size: 10_000,        // Max 10k map entries
            timeout_seconds: 5,          // 5 second timeout per plugin execution
        }
    }
}

/// Plugin engine that manages and executes plugins
pub struct PluginEngine {
    /// Rhai engine instance (used for plugin loading/compilation)
    #[allow(dead_code)]
    engine: RhaiEngine,
    /// Loaded plugins
    plugins: Vec<Plugin>,
    /// Plugin hooks registry - maps hook points to plugin indices
    hook_registry: HashMap<HookPoint, Vec<usize>>,
    /// Execution limits
    limits: PluginLimits,
}

impl PluginEngine {
    /// Create a new plugin engine with default limits
    pub fn new() -> Self {
        Self::with_limits(PluginLimits::default())
    }

    /// Create a new plugin engine with custom limits
    pub fn with_limits(limits: PluginLimits) -> Self {
        let mut engine = RhaiEngine::new();

        // Apply execution limits to prevent runaway scripts
        engine.set_max_operations(limits.max_operations);
        engine.set_max_call_levels(limits.max_call_levels);
        engine.set_max_expr_depths(limits.max_expr_depth, limits.max_function_expr_depth);
        engine.set_max_string_size(limits.max_string_size);
        engine.set_max_array_size(limits.max_array_size);
        engine.set_max_map_size(limits.max_map_size);

        // Register the plugin API
        PluginApi::register(&mut engine);

        Self {
            engine,
            plugins: Vec::new(),
            hook_registry: HashMap::new(),
            limits,
        }
    }

    /// Get the current execution limits
    pub fn limits(&self) -> &PluginLimits {
        &self.limits
    }

    /// Load a plugin from a file
    pub async fn load_plugin(&mut self, path: &str) -> Result<(), Error> {
        info!("Loading plugin from: {}", path);

        let plugin = Plugin::from_file(path)?;

        if !plugin.config.enabled {
            warn!("Plugin '{}' is disabled, skipping", plugin.config.name);
            return Ok(());
        }

        info!(
            "Loaded plugin: {} ({})",
            plugin.config.name,
            plugin.config.version.as_deref().unwrap_or("unknown")
        );

        // Register hooks
        for hook_str in &plugin.config.hooks {
            if let Some(hook) = Self::parse_hook_point(hook_str) {
                let plugin_idx = self.plugins.len();
                self.hook_registry.entry(hook).or_default().push(plugin_idx);
                debug!("  Registered hook: {}", hook_str);
            } else {
                warn!("  Unknown hook point: {}", hook_str);
            }
        }

        self.plugins.push(plugin);

        Ok(())
    }

    /// Load all plugins from a directory
    pub async fn load_plugins_from_directory(&mut self, dir: &str) -> Result<(), Error> {
        info!("Loading plugins from directory: {}", dir);

        let dir_path = Path::new(dir);
        if !dir_path.exists() {
            warn!("Plugin directory does not exist: {}", dir);
            return Ok(());
        }

        let entries = std::fs::read_dir(dir_path)
            .map_err(|e| Error::General(format!("Failed to read plugin directory: {}", e)))?;

        for entry in entries {
            let entry =
                entry.map_err(|e| Error::General(format!("Failed to read entry: {}", e)))?;
            let path = entry.path();

            // Only load .rhai files
            if path.extension().and_then(|s| s.to_str()) == Some("rhai") {
                if let Some(path_str) = path.to_str() {
                    if let Err(e) = self.load_plugin(path_str).await {
                        error!("Failed to load plugin {:?}: {}", path, e);
                    }
                } else {
                    warn!("Skipping plugin with non-UTF8 path: {:?}", path);
                }
            }
        }

        Ok(())
    }

    /// Execute all plugins registered for an observation hook
    pub async fn execute_observation_hook(
        &self,
        hook: HookPoint,
        observation: &mut Observation,
    ) -> Result<(), Error> {
        if let Some(plugin_indices) = self.hook_registry.get(&hook) {
            for &idx in plugin_indices {
                if let Some(plugin) = self.plugins.get(idx) {
                    // Check if the plugin is component-specific
                    if let Some(component) = &plugin.config.component {
                        // Skip if the observation doesn't match the component
                        // You could add component checking logic here
                        debug!(
                            "Plugin {} is for component: {}",
                            plugin.config.name, component
                        );
                    }

                    if let Err(e) = self
                        .execute_observation_plugin(plugin, hook, observation)
                        .await
                    {
                        error!(
                            "Plugin '{}' failed at hook {:?}: {}",
                            plugin.config.name, hook, e
                        );
                    }
                }
            }
        }

        Ok(())
    }

    /// Execute all plugins registered for a trace hook
    pub async fn execute_trace_hook(
        &self,
        hook: HookPoint,
        trace: &mut Trace,
    ) -> Result<(), Error> {
        if let Some(plugin_indices) = self.hook_registry.get(&hook) {
            for &idx in plugin_indices {
                if let Some(plugin) = self.plugins.get(idx) {
                    if let Err(e) = self.execute_trace_plugin(plugin, hook, trace).await {
                        error!(
                            "Plugin '{}' failed at hook {:?}: {}",
                            plugin.config.name, hook, e
                        );
                    }
                }
            }
        }

        Ok(())
    }

    /// Execute a single plugin for an observation with crash isolation
    async fn execute_observation_plugin(
        &self,
        plugin: &Plugin,
        hook: HookPoint,
        observation: &mut Observation,
    ) -> Result<(), Error> {
        let plugin_name = plugin.config.name.clone();
        let timeout_secs = self.limits.timeout_seconds;

        // Convert observation to Rhai map
        let obs_map = Self::observation_to_map(observation);
        let function_name = format!("on_{}", hook.as_str());
        let hook_str = hook.as_str().to_string();

        // Clone what we need for the closure
        let ast = plugin.ast.clone();
        let limits = self.limits.clone();

        // Execute with timeout and panic catching
        let execution = async {
            tokio::task::spawn_blocking(move || {
                // Catch any panics from the Rhai execution
                catch_unwind(AssertUnwindSafe(|| {
                    // Create a fresh engine for this execution (safe for the blocking thread)
                    let mut engine = RhaiEngine::new();
                    engine.set_max_operations(limits.max_operations);
                    engine.set_max_call_levels(limits.max_call_levels);
                    engine
                        .set_max_expr_depths(limits.max_expr_depth, limits.max_function_expr_depth);
                    engine.set_max_string_size(limits.max_string_size);
                    engine.set_max_array_size(limits.max_array_size);
                    engine.set_max_map_size(limits.max_map_size);
                    PluginApi::register(&mut engine);

                    let mut scope = Scope::new();
                    scope.push("hook", hook_str.clone());
                    scope.push("observation", obs_map.clone());

                    // Try to call the hook function
                    let result =
                        engine.call_fn::<()>(&mut scope, &ast, &function_name, (obs_map.clone(),));

                    // Return modifications if successful
                    if result.is_ok() {
                        scope.get_value::<Map>("observation")
                    } else {
                        None
                    }
                }))
            })
            .await
        };

        // Apply timeout if configured
        let result = if timeout_secs > 0 {
            match tokio::time::timeout(Duration::from_secs(timeout_secs), execution).await {
                Ok(inner) => inner,
                Err(_) => {
                    error!("Plugin '{}' timed out at hook {:?}", plugin_name, hook);
                    return Err(Error::plugin_timeout(&plugin_name));
                }
            }
        } else {
            execution.await
        };

        // Handle spawn_blocking result
        match result {
            Ok(Ok(Some(modified))) => {
                Self::update_observation_from_map(observation, &modified);
                Ok(())
            }
            Ok(Ok(None)) => Ok(()), // No modifications or execution failed gracefully
            Ok(Err(_panic)) => {
                error!("Plugin '{}' panicked at hook {:?}", plugin_name, hook);
                Err(Error::plugin_panic(&plugin_name))
            }
            Err(join_error) => {
                error!("Plugin '{}' task failed: {}", plugin_name, join_error);
                Err(Error::General(format!(
                    "Plugin task failed: {}",
                    join_error
                )))
            }
        }
    }

    /// Execute a single plugin for a trace with crash isolation
    async fn execute_trace_plugin(
        &self,
        plugin: &Plugin,
        hook: HookPoint,
        trace: &mut Trace,
    ) -> Result<(), Error> {
        let plugin_name = plugin.config.name.clone();
        let timeout_secs = self.limits.timeout_seconds;

        // Convert trace to Rhai map
        let trace_map = Self::trace_to_map(trace);
        let function_name = format!("on_{}", hook.as_str());
        let hook_str = hook.as_str().to_string();

        // Clone what we need for the closure
        let ast = plugin.ast.clone();
        let limits = self.limits.clone();

        // Execute with timeout and panic catching
        let execution = async {
            tokio::task::spawn_blocking(move || {
                // Catch any panics from the Rhai execution
                catch_unwind(AssertUnwindSafe(|| {
                    // Create a fresh engine for this execution (safe for the blocking thread)
                    let mut engine = RhaiEngine::new();
                    engine.set_max_operations(limits.max_operations);
                    engine.set_max_call_levels(limits.max_call_levels);
                    engine
                        .set_max_expr_depths(limits.max_expr_depth, limits.max_function_expr_depth);
                    engine.set_max_string_size(limits.max_string_size);
                    engine.set_max_array_size(limits.max_array_size);
                    engine.set_max_map_size(limits.max_map_size);
                    PluginApi::register(&mut engine);

                    let mut scope = Scope::new();
                    scope.push("hook", hook_str.clone());
                    scope.push("trace", trace_map.clone());

                    // Try to call the hook function
                    let result = engine.call_fn::<()>(
                        &mut scope,
                        &ast,
                        &function_name,
                        (trace_map.clone(),),
                    );

                    // Return modifications if successful
                    if result.is_ok() {
                        scope.get_value::<Map>("trace")
                    } else {
                        None
                    }
                }))
            })
            .await
        };

        // Apply timeout if configured
        let result = if timeout_secs > 0 {
            match tokio::time::timeout(Duration::from_secs(timeout_secs), execution).await {
                Ok(inner) => inner,
                Err(_) => {
                    error!("Plugin '{}' timed out at hook {:?}", plugin_name, hook);
                    return Err(Error::plugin_timeout(&plugin_name));
                }
            }
        } else {
            execution.await
        };

        // Handle spawn_blocking result
        match result {
            Ok(Ok(Some(modified))) => {
                Self::update_trace_from_map(trace, &modified);
                Ok(())
            }
            Ok(Ok(None)) => Ok(()), // No modifications or execution failed gracefully
            Ok(Err(_panic)) => {
                error!("Plugin '{}' panicked at hook {:?}", plugin_name, hook);
                Err(Error::plugin_panic(&plugin_name))
            }
            Err(join_error) => {
                error!("Plugin '{}' task failed: {}", plugin_name, join_error);
                Err(Error::General(format!(
                    "Plugin task failed: {}",
                    join_error
                )))
            }
        }
    }

    /// Convert Observation to Rhai map
    fn observation_to_map(observation: &Observation) -> Map {
        let mut map = Map::new();

        map.insert("id".into(), Dynamic::from(observation.id.clone()));
        map.insert(
            "trace_id".into(),
            Dynamic::from(observation.trace_id.clone().unwrap_or_default()),
        );
        map.insert(
            "observation_type".into(),
            Dynamic::from(format!("{:?}", observation.observation_type)),
        );
        map.insert(
            "name".into(),
            Dynamic::from(observation.name.clone().unwrap_or_default()),
        );

        // Add input/output
        if let Some(input) = &observation.input {
            map.insert("input".into(), Dynamic::from(input.to_string()));
        }
        if let Some(output) = &observation.output {
            map.insert("output".into(), Dynamic::from(output.to_string()));
        }

        // Add model information
        if let Some(model) = &observation.model {
            map.insert("model".into(), Dynamic::from(model.clone()));
        }

        // Add timestamps
        map.insert(
            "start_time".into(),
            Dynamic::from(observation.start_time.to_rfc3339()),
        );
        if let Some(end_time) = observation.end_time {
            map.insert("end_time".into(), Dynamic::from(end_time.to_rfc3339()));
        }

        // Add usage information
        if observation.input_usage > 0 {
            map.insert("input_usage".into(), Dynamic::from(observation.input_usage));
        }
        if observation.output_usage > 0 {
            map.insert(
                "output_usage".into(),
                Dynamic::from(observation.output_usage),
            );
        }
        if observation.total_usage > 0 {
            map.insert("total_usage".into(), Dynamic::from(observation.total_usage));
        }

        // Add status/error information
        if let Some(status_msg) = &observation.status_message {
            map.insert("status_message".into(), Dynamic::from(status_msg.clone()));
        }

        // Add metadata
        if !observation.metadata.is_empty() {
            let mut metadata_map = Map::new();
            for (k, v) in &observation.metadata {
                if let Some(val) = v {
                    // Convert serde_json::Value to Dynamic (simplified)
                    metadata_map.insert(k.clone().into(), Dynamic::from(val.to_string()));
                }
            }
            map.insert("metadata".into(), Dynamic::from(metadata_map));
        }

        map
    }

    /// Convert Trace to Rhai map
    fn trace_to_map(trace: &Trace) -> Map {
        let mut map = Map::new();

        map.insert("id".into(), Dynamic::from(trace.id.clone()));
        map.insert(
            "name".into(),
            Dynamic::from(trace.name.clone().unwrap_or_default()),
        );

        // Add metadata
        if let Some(metadata) = &trace.metadata {
            let mut metadata_map = Map::new();
            for (k, v) in metadata {
                if let Some(val) = v {
                    metadata_map.insert(k.clone().into(), Dynamic::from(val.to_string()));
                }
            }
            map.insert("metadata".into(), Dynamic::from(metadata_map));
        }

        map
    }

    /// Update observation from modified Rhai map
    fn update_observation_from_map(observation: &mut Observation, map: &Map) {
        // Update metadata if it was modified
        if let Some(metadata) = map.get("metadata") {
            if let Some(metadata_map) = metadata.clone().try_cast::<Map>() {
                for (k, v) in metadata_map {
                    let key = k.to_string();
                    let value = serde_json::Value::String(v.to_string());
                    observation.metadata.insert(key, Some(value));
                }
            }
        }
    }

    /// Update trace from modified Rhai map
    fn update_trace_from_map(trace: &mut Trace, map: &Map) {
        // Update metadata if it was modified
        if let Some(metadata) = map.get("metadata") {
            if let Some(metadata_map) = metadata.clone().try_cast::<Map>() {
                let mut new_metadata = HashMap::new();
                for (k, v) in metadata_map {
                    let key = k.to_string();
                    let value = serde_json::Value::String(v.to_string());
                    new_metadata.insert(key, Some(value));
                }
                trace.metadata = Some(new_metadata);
            }
        }
    }

    /// Parse a hook point string
    fn parse_hook_point(s: &str) -> Option<HookPoint> {
        match s {
            "before_observation_create" => Some(HookPoint::BeforeObservationCreate),
            "after_observation_create" => Some(HookPoint::AfterObservationCreate),
            "before_observation_store" => Some(HookPoint::BeforeObservationStore),
            "after_observation_store" => Some(HookPoint::AfterObservationStore),
            "before_observation_complete" => Some(HookPoint::BeforeObservationComplete),
            "after_observation_complete" => Some(HookPoint::AfterObservationComplete),
            "before_trace_create" => Some(HookPoint::BeforeTraceCreate),
            "after_trace_create" => Some(HookPoint::AfterTraceCreate),
            "before_trace_store" => Some(HookPoint::BeforeTraceStore),
            "after_trace_store" => Some(HookPoint::AfterTraceStore),
            "before_trace_complete" => Some(HookPoint::BeforeTraceComplete),
            "after_trace_complete" => Some(HookPoint::AfterTraceComplete),
            _ => None,
        }
    }

    /// Get the number of loaded plugins
    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    /// Reload a specific plugin by path
    /// This will recompile the plugin and update it in place if it exists
    pub async fn reload_plugin(&mut self, path: &str) -> Result<(), Error> {
        info!("Reloading plugin from: {}", path);

        // Find the plugin by path
        let plugin_idx = self
            .plugins
            .iter()
            .position(|p| p.path.to_str() == Some(path));

        match plugin_idx {
            Some(idx) => {
                // Plugin exists, reload it
                let new_plugin = match Plugin::from_file(path) {
                    Ok(p) => p,
                    Err(e) => {
                        error!("Failed to reload plugin {}: {}", path, e);
                        return Err(e);
                    }
                };

                if !new_plugin.config.enabled {
                    warn!(
                        "Reloaded plugin '{}' is disabled, removing from engine",
                        new_plugin.config.name
                    );
                    self.remove_plugin_by_index(idx);
                    return Ok(());
                }

                // Update the plugin
                let old_name = self.plugins[idx].config.name.clone();
                self.plugins[idx] = new_plugin;

                // Rebuild hook registry
                self.rebuild_hook_registry();

                info!(
                    "Successfully reloaded plugin: {} -> {} ({})",
                    old_name,
                    self.plugins[idx].config.name,
                    self.plugins[idx]
                        .config
                        .version
                        .as_deref()
                        .unwrap_or("unknown")
                );

                Ok(())
            }
            None => {
                // Plugin doesn't exist, load it as new
                warn!("Plugin {} not found in engine, loading as new", path);
                self.load_plugin(path).await
            }
        }
    }

    /// Remove a plugin by path
    pub async fn remove_plugin(&mut self, path: &str) -> Result<(), Error> {
        info!("Removing plugin: {}", path);

        let plugin_idx = self
            .plugins
            .iter()
            .position(|p| p.path.to_str() == Some(path));

        match plugin_idx {
            Some(idx) => {
                let plugin_name = self.plugins[idx].config.name.clone();
                self.remove_plugin_by_index(idx);
                self.rebuild_hook_registry();
                info!("Removed plugin: {}", plugin_name);
                Ok(())
            }
            None => {
                warn!("Plugin {} not found, nothing to remove", path);
                Ok(())
            }
        }
    }

    /// Remove a plugin by index
    fn remove_plugin_by_index(&mut self, idx: usize) {
        self.plugins.remove(idx);
    }

    /// Rebuild the hook registry after plugin changes
    fn rebuild_hook_registry(&mut self) {
        self.hook_registry.clear();

        for (idx, plugin) in self.plugins.iter().enumerate() {
            if !plugin.config.enabled {
                continue;
            }

            for hook_str in &plugin.config.hooks {
                if let Some(hook) = Self::parse_hook_point(hook_str) {
                    self.hook_registry.entry(hook).or_default().push(idx);
                }
            }
        }
    }

    /// Get all loaded plugin configurations (for UI display)
    pub fn get_plugin_configs(&self) -> Vec<PluginConfig> {
        self.plugins.iter().map(|p| p.config.clone()).collect()
    }
}

impl Default for PluginEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_engine_creation() {
        let engine = PluginEngine::new();
        assert_eq!(engine.plugin_count(), 0);
    }

    #[test]
    fn test_parse_hook_point() {
        assert_eq!(
            PluginEngine::parse_hook_point("before_observation_create"),
            Some(HookPoint::BeforeObservationCreate)
        );
        assert_eq!(PluginEngine::parse_hook_point("invalid"), None);
    }
}
