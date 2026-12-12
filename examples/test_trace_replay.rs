//! Test trace replay functionality
//!
//! This example demonstrates the trace replay feature which allows
//! replaying observations with modified inputs for prompt iteration.
//!
//! Run with: cargo run --example test_trace_replay
//!
//! Make sure to start the collector first:
//!   ./target/debug/llmtrace local --listen ipc:///tmp/llmtrace-replay-test.ipc --storage /tmp/llmtrace-replay-test.db --ui-port 8090

use llmtrace_core::{Config, Error, LLMTraceClient, ObservationType};
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Error> {
    println!("🧪 Testing LLMTrace Trace Replay Feature\n");

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc:///tmp/llmtrace-replay-test.ipc".to_string())
        .with_tracing_enabled(true);

    println!("📡 Connecting to collector at ipc:///tmp/llmtrace-replay-test.ipc");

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
            println!("   ./target/debug/llmtrace local --listen ipc:///tmp/llmtrace-replay-test.ipc --storage /tmp/llmtrace-replay-test.db --ui-port 8090");
            return Err(e);
        }
    }

    // ====================================================================
    // Step 1: Create original trace and observation
    // ====================================================================
    println!("\n📝 Step 1: Creating original trace and observation...");

    let trace_id = client
        .create_trace(
            "replay-demo-project".to_string(),
            Some("Replay Demo Trace".to_string()),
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

    // Create an original LLM observation
    let original_obs_id = client.start_observation(
        "replay-demo-project".to_string(),
        Some(trace_id.clone()),
        None,
        Some("Summarize Text (Original)".to_string()),
        ObservationType::Generation,
        Some("development".to_string()),
        None,
        None,
        Some("gpt-3.5-turbo".to_string()),
        Some(serde_json::json!({
            "temperature": 0.7,
            "max_tokens": 100
        })),
        Some(serde_json::json!({
            "text": "The quick brown fox jumps over the lazy dog. This is a test sentence for summarization."
        })),
        None,
        None,
        None,
    ).await?;
    println!(
        "✓ Original observation created with ID: {}",
        original_obs_id
    );

    // Simulate some work
    tokio::time::sleep(Duration::from_millis(100)).await;

    // End the original observation
    client
        .end_observation(
            original_obs_id.clone(),
            Some(serde_json::json!({
                "summary": "A fox jumps over a dog."
            })),
            None,
            None,
            Some(serde_json::json!({
                "input": 150,
                "output": 50,
                "total": 200
            })),
            Some(serde_json::json!({
                "input": 0.00015,
                "output": 0.0001,
                "total": 0.00025
            })),
            Some(0.123),
            Some(0.045),
        )
        .await?;
    println!("✓ Original observation ended");

    // Flush data
    client.flush().await?;
    tokio::time::sleep(Duration::from_millis(200)).await;

    // ====================================================================
    // Step 2: Simulate getting replay configuration from API
    // ====================================================================
    println!("\n🔄 Step 2: Simulating replay of observation...");
    println!("   In a real scenario, you would:");
    println!(
        "   1. GET /api/observations/{}/replay-config",
        original_obs_id
    );
    println!("   2. Modify the input or model parameters");
    println!("   3. Re-execute the LLM call with modified config");
    println!("   4. Create a new observation linked to the original");

    // ====================================================================
    // Step 3: Create replay observation with modified input
    // ====================================================================
    println!("\n🎬 Step 3: Creating replay observation with modified input...");

    // In a real scenario, this configuration would come from the API endpoint
    // For this demo, we'll simulate modifying the input
    let modified_input = serde_json::json!({
        "text": "The quick brown fox jumps over the lazy dog. This is a test sentence for summarization. Please provide a more detailed summary."
    });

    let replay_obs_id = client
        .start_observation_replay(
            "replay-demo-project".to_string(),
            Some(trace_id.clone()),
            None,
            original_obs_id.clone(), // Link to the original observation
            Some("Summarize Text (Replay v1)".to_string()),
            ObservationType::Generation,
            Some("development".to_string()),
            None,
            None,
            Some("gpt-3.5-turbo".to_string()),
            Some(serde_json::json!({
                "temperature": 0.7,
                "max_tokens": 100
            })),
            Some(modified_input),
            None,
            None,
            None,
        )
        .await?;
    println!("✓ Replay observation created with ID: {}", replay_obs_id);
    println!("  → Linked to original observation: {}", original_obs_id);

    // Simulate work for the replay
    tokio::time::sleep(Duration::from_millis(120)).await;

    // End the replay observation
    client
        .end_observation(
            replay_obs_id.clone(),
            Some(serde_json::json!({
                "summary": "A quick brown fox jumps over a lazy dog in this test sentence."
            })),
            None,
            None,
            Some(serde_json::json!({
                "input": 175,
                "output": 65,
                "total": 240
            })),
            Some(serde_json::json!({
                "input": 0.000175,
                "output": 0.000130,
                "total": 0.000305
            })),
            Some(0.145),
            Some(0.050),
        )
        .await?;
    println!("✓ Replay observation ended");

    // ====================================================================
    // Step 4: Create another replay with different model parameters
    // ====================================================================
    println!("\n🎬 Step 4: Creating second replay with different temperature...");

    let replay2_obs_id = client.start_observation_replay(
        "replay-demo-project".to_string(),
        Some(trace_id.clone()),
        None,
        original_obs_id.clone(),
        Some("Summarize Text (Replay v2 - Higher Temp)".to_string()),
        ObservationType::Generation,
        Some("development".to_string()),
        None,
        None,
        Some("gpt-3.5-turbo".to_string()),
        Some(serde_json::json!({
            "temperature": 1.0,  // Higher temperature for more creative output
            "max_tokens": 100
        })),
        Some(serde_json::json!({
            "text": "The quick brown fox jumps over the lazy dog. This is a test sentence for summarization."
        })),
        None,
        None,
        None,
    ).await?;
    println!(
        "✓ Second replay observation created with ID: {}",
        replay2_obs_id
    );

    tokio::time::sleep(Duration::from_millis(110)).await;

    client
        .end_observation(
            replay2_obs_id.clone(),
            Some(serde_json::json!({
                "summary": "Swift vulpine creature leaps over a drowsy canine."
            })),
            None,
            None,
            Some(serde_json::json!({
                "input": 150,
                "output": 55,
                "total": 205
            })),
            Some(serde_json::json!({
                "input": 0.00015,
                "output": 0.00011,
                "total": 0.00026
            })),
            Some(0.132),
            Some(0.048),
        )
        .await?;
    println!("✓ Second replay observation ended");

    // Flush final data
    client.flush().await?;
    tokio::time::sleep(Duration::from_millis(200)).await;

    // ====================================================================
    // Summary and next steps
    // ====================================================================
    println!("\n📊 Summary:");
    println!("   Original observation: {}", original_obs_id);
    println!("   Replay 1 (modified input): {}", replay_obs_id);
    println!("   Replay 2 (higher temperature): {}", replay2_obs_id);

    println!("\n🔍 To compare these observations:");
    println!("   1. Open Debug UI at http://localhost:8090");
    println!("   2. Navigate to trace: {}", trace_id);
    println!("   3. Use the comparison API:");
    println!(
        "      GET /api/observations/compare?ids={},{},{}",
        original_obs_id, replay_obs_id, replay2_obs_id
    );

    println!("\n✨ All tests passed!");
    println!("\n💡 Key takeaways:");
    println!("   • Replays link to original observations via replay_source_id");
    println!("   • You can modify inputs, model parameters, or both");
    println!("   • Use comparison endpoints to analyze differences");
    println!("   • Perfect for prompt iteration and A/B testing");

    Ok(())
}
