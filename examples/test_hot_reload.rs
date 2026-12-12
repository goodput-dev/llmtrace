// ! Test Hot Reload functionality for plugins
//!
//! This example tests that plugins can be reloaded without restarting the collector.
//!
//! Run this with:
//! ```
//! # Terminal 1: Start the collector with plugins
//! cargo run -- local --listen ipc:///tmp/llmtrace-hotreload.ipc --storage /tmp/llmtrace-hotreload.db --ui-port 8090 --plugins-dir ./plugins
//!
//! # Terminal 2: Run this test
//! cargo run --example test_hot_reload
//!
//! # Terminal 3: Modify the plugin file while the test is running
//! # Edit plugins/test_hot_reload.rhai and change version numbers
//! ```

use llmtrace_core::{Config, Error, LLMTraceClient, ObservationType};
use std::collections::HashMap;
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() -> Result<(), Error> {
    env_logger::init();

    println!("🔄 Hot Reload Test");
    println!("==================");
    println!();
    println!("This test demonstrates plugin hot reload functionality.");
    println!();
    println!("Instructions:");
    println!("  1. Make sure the collector is running with --plugins-dir ./plugins");
    println!("  2. This test will create observations every 5 seconds");
    println!("  3. While running, edit plugins/test_hot_reload.rhai");
    println!("  4. Change version numbers and messages");
    println!("  5. Save the file");
    println!("  6. The plugin will be reloaded automatically");
    println!("  7. New observations will use the updated plugin");
    println!();
    println!("📺 Open the Live Tail view at: http://localhost:8090/live");
    println!();
    println!("Press Enter to start...");

    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc:///tmp/llmtrace-hotreload.ipc".to_string())
        .with_tracing_enabled(true);

    // Connect to the collector
    let client = LLMTraceClient::new(config).await?;

    println!("✅ Connected to collector");
    println!();
    println!("🔁 Creating observations every 5 seconds...");
    println!("   Modify plugins/test_hot_reload.rhai to see hot reload in action!");
    println!();

    let mut counter = 0;

    loop {
        counter += 1;

        // Create a trace
        let trace_id = client
            .create_trace(
                "hot-reload-test".to_string(),
                Some(format!("hot-reload-trace-{}", counter)),
                Some("test".to_string()),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await?;

        // Create an observation
        let mut metadata = HashMap::new();
        metadata.insert("test.counter".to_string(), Some(serde_json::json!(counter)));

        let _observation_id = client
            .start_observation(
                "hot-reload-test".to_string(),
                Some(trace_id.clone()),
                None,
                Some(format!("test-observation-{}", counter)),
                ObservationType::Generation,
                Some("test".to_string()),
                None,
                Some(metadata),
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await?;

        println!("📝 Created observation #{} (trace: {})", counter, trace_id);
        println!("   Check the observation metadata for plugin-added fields");
        println!();

        // Wait 5 seconds before creating the next observation
        sleep(Duration::from_secs(5)).await;
    }
}
