//! Test local mode
//!
//! Run with: cargo run --example test_local_mode

use llmtrace_core::{Config, Error, LLMTraceClient};
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Error> {
    println!("🧪 Testing LLMTrace Local Mode\n");

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc://./llmtrace-test.ipc".to_string())
        .with_tracing_enabled(true);

    println!("📡 Connecting to collector at ipc://./llmtrace-test.ipc");

    // Give collector time to start if running separately
    tokio::time::sleep(Duration::from_millis(500)).await;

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
            println!("   ./target/debug/llmtrace local --listen ipc://./llmtrace-test.ipc --storage ./llmtrace-test.db --ui-port 9091");
            return Err(e);
        }
    }

    // Test creating a trace
    println!("\n📝 Creating a test trace...");
    let trace_id = client
        .create_trace(
            "test-project".to_string(),      // project_id
            Some("Test Trace".to_string()),  // name
            Some("development".to_string()), // environment
            None,                            // tags
            None,                            // bookmarked
            None,                            // public
            None,                            // release
            None,                            // version
            None,                            // input
            None,                            // output
            None,                            // metadata
            None,                            // session_id
            None,                            // user_id
        )
        .await?;
    println!("✓ Trace created with ID: {}", trace_id);

    // Test creating an observation
    println!("\n👁️ Creating a test observation...");
    let obs_id = client
        .start_observation(
            "test-project".to_string(),           // project_id
            Some(trace_id.clone()),               // trace_id
            None,                                 // parent_observation_id
            Some("Test Observation".to_string()), // name
            llmtrace_core::ObservationType::Span, // observation_type
            Some("development".to_string()),      // environment
            None,                                 // version
            None,                                 // metadata
            None,                                 // model
            None,                                 // model_parameters
            None,                                 // input
            None,                                 // prompt_id
            None,                                 // prompt_name
            None,                                 // prompt_version
        )
        .await?;
    println!("✓ Observation created with ID: {}", obs_id);

    // Flush to ensure data is written
    println!("\n💾 Flushing data...");
    client.flush().await?;
    println!("✓ Data flushed");

    println!("\n✨ All tests passed!");

    Ok(())
}
