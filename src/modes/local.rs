//! Local Mode Implementation
//!
//! Local mode runs everything in one process: collector, storage (DuckDB), and UI.
//! This is the development mode for fast iteration.

use crate::collector::LocalCollector;
use crate::debug_ui::DebugUI;
use crate::error::Error;
use crate::storage::{Db, DuckDBDatabase};
use std::sync::Arc;

/// Configuration for local mode
#[derive(Debug, Clone)]
pub struct LocalModeConfig {
    /// Path to DuckDB storage file
    pub storage_path: String,
    /// IPC URL for communication (e.g., ipc:///tmp/llmtrace.ipc)
    pub listen_url: String,
    /// HTTP port for UI (0 to disable)
    pub ui_port: u16,
    /// Optional plugins directory
    pub plugins_dir: Option<String>,
    /// Optional plugins manifest file
    pub plugins_manifest: Option<String>,
}

impl Default for LocalModeConfig {
    fn default() -> Self {
        Self {
            storage_path: "/tmp/llmtrace.db".to_string(),
            listen_url: "ipc:///tmp/llmtrace.ipc".to_string(),
            ui_port: 8080,
            plugins_dir: None,
            plugins_manifest: None,
        }
    }
}

/// Local mode runner
pub struct LocalMode {
    config: LocalModeConfig,
    collector: Option<LocalCollector>,
}

impl LocalMode {
    /// Create a new local mode instance
    pub fn new(config: LocalModeConfig) -> Self {
        Self {
            config,
            collector: None,
        }
    }

    /// Start local mode
    pub async fn start(&mut self) -> Result<(), Error> {
        println!("🚀 Starting LLMTrace in Local Mode");
        println!("   Storage: {}", self.config.storage_path);
        println!("   Listen:  {}", self.config.listen_url);
        println!("   UI:      http://localhost:{}", self.config.ui_port);

        // Create the DebugUI first to get the broadcast sender (if UI is enabled)
        let broadcast_tx = if self.config.ui_port > 0 {
            let temp_db = Arc::new(Db::DuckDB(DuckDBDatabase::new(&self.config.storage_path)?));
            let debug_ui_temp = DebugUI::new(self.config.ui_port, temp_db).await?;
            Some(debug_ui_temp.get_broadcast_sender())
        } else {
            None
        };

        // Create and start collector with broadcast sender
        let mut collector = LocalCollector::new(
            "duckdb",
            &self.config.storage_path,
            &self.config.listen_url,
            self.config.plugins_dir.as_deref(),
            broadcast_tx,
        )
        .await?;

        if let Some(plugins_dir) = &self.config.plugins_dir {
            println!("   Plugins: {}", plugins_dir);
        }

        collector.start()?;
        // Yield to allow the spawned collector task to start
        tokio::task::yield_now().await;
        println!("✓ Collector started");

        // Start UI server if port is configured
        if self.config.ui_port > 0 {
            let debug_ui = DebugUI::new(self.config.ui_port, collector.db.clone()).await?;

            println!("✓ UI server started");

            // Store for cleanup
            self.collector = Some(collector);

            // Keep running
            println!("\n✨ LLMTrace is ready!");
            println!("   Press Ctrl+C to stop\n");

            // Spawn UI server to run in background and wait for shutdown signal
            let shutdown = tokio::signal::ctrl_c();

            tokio::select! {
                result = debug_ui.start() => {
                    if let Err(e) = result {
                        eprintln!("UI server error: {}", e);
                    }
                }
                _ = shutdown => {
                    println!("\nShutdown signal received");
                }
            }
        } else {
            self.collector = Some(collector);
            println!("\n✨ LLMTrace is ready (UI disabled)!");
            println!("   Press Ctrl+C to stop\n");

            // Keep running indefinitely
            tokio::signal::ctrl_c()
                .await
                .map_err(|e| Error::General(format!("Signal error: {}", e)))?;
        }

        Ok(())
    }

    /// Stop local mode
    pub async fn stop(&mut self) -> Result<(), Error> {
        println!("Stopping local mode...");

        if let Some(collector) = &mut self.collector {
            collector.stop().await?;
        }

        println!("Local mode stopped");
        Ok(())
    }
}
