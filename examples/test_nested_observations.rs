//! Test nested observations with hierarchical tree structure
//!
//! This creates a trace with multiple levels of nested observations
//! to test the observation tree view in the debug UI.
//!
//! Run with: cargo run --example test_nested_observations

use llmtrace_core::{Config, Error, LLMTraceClient, ObservationType};
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Error> {
    println!("🧪 Testing Nested Observations\n");

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc:///tmp/llmtrace-nested-test.ipc".to_string())
        .with_tracing_enabled(true);

    println!("📡 Connecting to collector at ipc:///tmp/llmtrace-nested-test.ipc");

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
            println!("   ./target/release/llmtrace local --listen ipc:///tmp/llmtrace-nested-test.ipc --storage /tmp/llmtrace-nested-test.db --ui-port 8080");
            return Err(e);
        }
    }

    // Create a trace
    println!("\n📝 Creating a test trace...");
    let trace_id = client
        .create_trace(
            "test-project".to_string(),
            Some("LLM Agent Workflow".to_string()),
            Some("development".to_string()),
            Some(vec!["agent".to_string(), "test".to_string()]),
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

    // Create root observation (AGENT)
    println!("\n👁️ Creating root observation (AGENT)...");
    let agent_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            None, // no parent
            Some("Customer Support Agent".to_string()),
            ObservationType::Agent,
            Some("development".to_string()),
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
    println!("✓ Agent observation created: {}", agent_obs_id);

    tokio::time::sleep(Duration::from_millis(100)).await;

    // Create first child observation (CHAIN)
    println!("\n🔗 Creating child observation (CHAIN)...");
    let chain_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            Some(agent_obs_id.clone()), // parent is agent
            Some("RAG Chain".to_string()),
            ObservationType::Chain,
            Some("development".to_string()),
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
    println!("✓ Chain observation created: {}", chain_obs_id);

    tokio::time::sleep(Duration::from_millis(50)).await;

    // Create grandchild observation 1 (RETRIEVER)
    println!("\n🔍 Creating grandchild observation (RETRIEVER)...");
    let retriever_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            Some(chain_obs_id.clone()), // parent is chain
            Some("Vector DB Search".to_string()),
            ObservationType::Retriever,
            Some("development".to_string()),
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
    println!("✓ Retriever observation created: {}", retriever_obs_id);

    tokio::time::sleep(Duration::from_millis(150)).await;

    // End retriever
    client
        .end_observation(
            retriever_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Retriever observation ended");

    // Create grandchild observation 2 (GENERATION)
    println!("\n🤖 Creating grandchild observation (GENERATION)...");
    let generation_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            Some(chain_obs_id.clone()), // parent is chain
            Some("GPT-4 Response Generation".to_string()),
            ObservationType::Generation,
            Some("development".to_string()),
            None,
            None,
            Some("gpt-4".to_string()), // model
            None,
            None,
            None,
            None,
            None,
        )
        .await?;
    println!("✓ Generation observation created: {}", generation_obs_id);

    tokio::time::sleep(Duration::from_millis(300)).await;

    // End generation
    client
        .end_observation(
            generation_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Generation observation ended");

    // End chain
    tokio::time::sleep(Duration::from_millis(50)).await;
    client
        .end_observation(
            chain_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Chain observation ended");

    // Create second child observation (TOOL)
    println!("\n🔧 Creating second child observation (TOOL)...");
    let tool_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            Some(agent_obs_id.clone()), // parent is agent
            Some("Database Query Tool".to_string()),
            ObservationType::Tool,
            Some("development".to_string()),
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
    println!("✓ Tool observation created: {}", tool_obs_id);

    tokio::time::sleep(Duration::from_millis(120)).await;

    // End tool
    client
        .end_observation(
            tool_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Tool observation ended");

    // Create third child observation (GUARDRAIL)
    println!("\n🛡️ Creating third child observation (GUARDRAIL)...");
    let guardrail_obs_id = client
        .start_observation(
            "test-project".to_string(),
            Some(trace_id.clone()),
            Some(agent_obs_id.clone()), // parent is agent
            Some("Content Safety Check".to_string()),
            ObservationType::Guardrail,
            Some("development".to_string()),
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
    println!("✓ Guardrail observation created: {}", guardrail_obs_id);

    tokio::time::sleep(Duration::from_millis(80)).await;

    // End guardrail
    client
        .end_observation(
            guardrail_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Guardrail observation ended");

    // End agent
    tokio::time::sleep(Duration::from_millis(50)).await;
    client
        .end_observation(
            agent_obs_id.clone(),
            None, // output
            None, // metadata
            None, // status_message
            None, // usage_details
            None, // cost_details
            None, // latency
            None, // time_to_first_token
        )
        .await?;
    println!("✓ Agent observation ended");

    // Flush to ensure data is written
    println!("\n💾 Flushing data...");
    client.flush().await?;
    println!("✓ Data flushed");

    println!("\n✨ Test completed!");
    println!("\n📊 Created observation hierarchy:");
    println!("   └─ Customer Support Agent (AGENT)");
    println!("      ├─ RAG Chain (CHAIN)");
    println!("      │  ├─ Vector DB Search (RETRIEVER)");
    println!("      │  └─ GPT-4 Response Generation (GENERATION)");
    println!("      ├─ Database Query Tool (TOOL)");
    println!("      └─ Content Safety Check (GUARDRAIL)");
    println!("\n🌐 View in browser: http://localhost:8080");
    println!("📝 Click on trace: {}\n", trace_id);

    Ok(())
}
