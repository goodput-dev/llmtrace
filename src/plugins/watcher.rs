//! File watcher for hot reloading plugins

use notify::{
    event::{EventKind, ModifyKind},
    Config, Event, RecommendedWatcher, RecursiveMode, Watcher as NotifyWatcher,
};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use tracing::{debug, error, info};

/// Events emitted by the plugin file watcher
#[derive(Debug, Clone)]
pub enum PluginFileEvent {
    /// A plugin file was created
    Created(PathBuf),
    /// A plugin file was modified
    Modified(PathBuf),
    /// A plugin file was deleted
    Deleted(PathBuf),
}

/// File watcher for monitoring plugin directory changes
pub struct PluginWatcher {
    /// Directory being watched
    plugins_dir: PathBuf,
    /// Channel receiver for file events
    rx: mpsc::UnboundedReceiver<PluginFileEvent>,
    /// The notify watcher (kept alive)
    _watcher: RecommendedWatcher,
}

impl PluginWatcher {
    /// Create a new plugin file watcher
    pub fn new(plugins_dir: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let plugins_dir = plugins_dir.as_ref().to_path_buf();

        // Create channel for file events
        let (tx, rx) = mpsc::unbounded_channel();

        // Create the file watcher
        let tx_clone = tx.clone();
        let mut watcher = RecommendedWatcher::new(
            move |result: Result<Event, notify::Error>| {
                match result {
                    Ok(event) => {
                        // Filter for .rhai files only
                        let is_rhai_file = |path: &Path| {
                            path.extension()
                                .and_then(|s| s.to_str())
                                .map(|ext| ext == "rhai")
                                .unwrap_or(false)
                        };

                        // Process the event
                        match event.kind {
                            EventKind::Create(_) => {
                                for path in event.paths {
                                    if is_rhai_file(&path) {
                                        debug!("Plugin file created: {:?}", path);
                                        let _ = tx_clone.send(PluginFileEvent::Created(path));
                                    }
                                }
                            }
                            EventKind::Modify(ModifyKind::Data(_)) => {
                                for path in event.paths {
                                    if is_rhai_file(&path) {
                                        debug!("Plugin file modified: {:?}", path);
                                        let _ = tx_clone.send(PluginFileEvent::Modified(path));
                                    }
                                }
                            }
                            EventKind::Remove(_) => {
                                for path in event.paths {
                                    if is_rhai_file(&path) {
                                        debug!("Plugin file deleted: {:?}", path);
                                        let _ = tx_clone.send(PluginFileEvent::Deleted(path));
                                    }
                                }
                            }
                            _ => {
                                // Ignore other event types (access, metadata changes, etc.)
                            }
                        }
                    }
                    Err(e) => {
                        error!("File watcher error: {}", e);
                    }
                }
            },
            Config::default(),
        )?;

        // Start watching the plugins directory
        info!(
            "Starting file watcher for plugins directory: {:?}",
            plugins_dir
        );
        watcher.watch(&plugins_dir, RecursiveMode::NonRecursive)?;

        Ok(Self {
            plugins_dir,
            rx,
            _watcher: watcher,
        })
    }

    /// Get the next file event (async)
    pub async fn next_event(&mut self) -> Option<PluginFileEvent> {
        self.rx.recv().await
    }

    /// Get the plugins directory path
    pub fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_plugin_watcher_creation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let result = PluginWatcher::new(temp_dir.path());
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_plugin_watcher_detects_new_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut watcher = PluginWatcher::new(temp_dir.path()).unwrap();

        // Create a new .rhai file
        let plugin_path = temp_dir.path().join("test_plugin.rhai");
        fs::write(&plugin_path, "// Test plugin").unwrap();

        // Wait for the event
        let event = tokio::time::timeout(Duration::from_secs(2), watcher.next_event())
            .await
            .expect("Timeout waiting for file event")
            .expect("No event received");

        match event {
            PluginFileEvent::Created(path) => {
                assert_eq!(path, plugin_path);
            }
            _ => panic!("Expected Created event"),
        }
    }

    #[tokio::test]
    async fn test_plugin_watcher_detects_modification() {
        let temp_dir = tempfile::tempdir().unwrap();
        let plugin_path = temp_dir.path().join("test_plugin.rhai");

        // Create initial file
        fs::write(&plugin_path, "// Test plugin v1").unwrap();

        // Give filesystem time to settle
        sleep(Duration::from_millis(100)).await;

        // Now start watcher
        let mut watcher = PluginWatcher::new(temp_dir.path()).unwrap();

        // Give watcher time to initialize
        sleep(Duration::from_millis(100)).await;

        // Modify the file
        fs::write(&plugin_path, "// Test plugin v2").unwrap();

        // Wait for the event
        let event = tokio::time::timeout(Duration::from_secs(2), watcher.next_event())
            .await
            .expect("Timeout waiting for file event")
            .expect("No event received");

        match event {
            PluginFileEvent::Modified(path) => {
                assert_eq!(path, plugin_path);
            }
            _ => panic!("Expected Modified event, got {:?}", event),
        }
    }

    #[tokio::test]
    async fn test_plugin_watcher_ignores_non_rhai_files() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut watcher = PluginWatcher::new(temp_dir.path()).unwrap();

        // Create a non-.rhai file
        let non_plugin_path = temp_dir.path().join("test.txt");
        fs::write(&non_plugin_path, "Not a plugin").unwrap();

        // Try to receive an event with a short timeout
        let result = tokio::time::timeout(Duration::from_millis(500), watcher.next_event()).await;

        // Should timeout because we ignore non-.rhai files
        assert!(
            result.is_err(),
            "Should not receive events for non-.rhai files"
        );
    }
}
