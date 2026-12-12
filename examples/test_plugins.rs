//! Test plugin system
//!
//! Run with: cargo run --example test_plugins

use llmtrace_core::{Config, Error, LLMTraceClient, ObservationType};
use serde_json::json;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Error> {
    println!("🧪 Testing LLMTrace Plugin System\n");

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc:///tmp/llmtrace-plugin-test.ipc".to_string())
        .with_tracing_enabled(true);

    println!("📡 Connecting to collector at ipc:///tmp/llmtrace-plugin-test.ipc");

    // Give collector time to start
    tokio::time::sleep(Duration::from_millis(1000)).await;

    // Create client
    let client = LLMTraceClient::new(config).await?;
    println!("✓ Client created\n");

    // Test health check
    println!("🏥 Testing health check...");
    match client.health_check().await {
        Ok(response) => {
            println!("✓ Health check successful: {}", response);
        }
        Err(e) => {
            println!("✗ Health check failed: {}", e);
            println!("\n💡 Make sure to start the collector first:");
            println!("   ./target/debug/llmtrace local --listen ipc:///tmp/llmtrace-plugin-test.ipc --storage /tmp/llmtrace-plugin-test.db --ui-port 8082 --plugins-dir ./plugins");
            return Err(e);
        }
    }

    // Create a trace
    println!("\n📝 Creating a test trace...");
    let trace_id = client
        .create_trace(
            "test-project".to_string(),
            Some("Plugin Test Trace".to_string()),
            Some("development".to_string()),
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
    println!("✓ Trace created with ID: {}", trace_id);

    // Create an LLM observation with input/output to trigger plugins
    println!("\n👁️ Creating LLM observation to trigger plugins...");

    let input_text = "What is the capital of France? This is a test with many words to test the token counter plugin. Lorem ipsum dolor sit amet, consectetur adipiscing elit.";
    let output_text = "The capital of France is Paris. This is a longer response to test the token counting and cost calculation plugins.";

    let obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            None,
            Some("Test LLM Call".to_string()),
            ObservationType::Generation,
            Some("development".to_string()),
            None,
            None,
            Some("gpt-3.5-turbo".to_string()), // Model to trigger cost calculator
            None,
            Some(json!(input_text)), // Input for token counter
            None,
            None,
            None,
        )
        .await?;
    println!("✓ Observation started with ID: {}", obs_id);

    // Complete the observation
    println!("\n⏱️ Completing observation (to trigger latency analyzer)...");
    tokio::time::sleep(Duration::from_millis(150)).await; // Simulate some processing time

    client
        .end_observation(
            obs_id.clone(),
            Some(json!(output_text)), // Output for token counter
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await?;
    println!("✓ Observation completed");

    // Flush to ensure plugins process the data
    println!("\n💾 Flushing data...");
    client.flush().await?;
    tokio::time::sleep(Duration::from_millis(500)).await; // Give plugins time to execute
    println!("✓ Data flushed");

    println!("\n✨ Test complete! Plugins should have:");
    println!("   • Token counter: Added tokens.input, tokens.output, tokens.total");
    println!("   • Latency analyzer: Added latency.ms, latency.category, latency.score");
    println!(
        "   • Cost calculator: Added cost.input_usd, cost.output_usd, cost.total_usd, cost.model"
    );
    println!("\nQuery the database to verify:");
    println!("   sqlite3 /tmp/llmtrace-plugin-test.db \"SELECT id, metadata FROM observations WHERE id='{}';\"", obs_id);

    Ok(())
}
