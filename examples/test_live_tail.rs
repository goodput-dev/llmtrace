//! Test Live Tail Mode with high-volume trace generation
//!
//! This example generates a high volume of traces to test the Live Tail mode's
//! performance and verify that it can handle 100+ traces/second.
//!
//! Run this with:
//! ```
//! cargo run --example test_live_tail
//! ```

use llmtrace_core::{Config, Error, LLMTraceClient, ObservationType};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::time::sleep;

#[tokio::main]
async fn main() -> Result<(), Error> {
    env_logger::init();

    println!("🚀 Starting Live Tail High-Volume Test");
    println!("======================================");
    println!();
    println!("This test will:");
    println!("  1. Generate 100 traces/second for 10 seconds");
    println!("  2. Include varied costs, latencies, and errors");
    println!("  3. Test the Live Tail UI's performance");
    println!();
    println!("📺 Open the Live Tail view at: http://localhost:8080/live");
    println!();
    println!("Press Enter to start the test...");

    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;

    // Create client configuration
    let config = Config::default()
        .with_ipc_url("ipc:///tmp/llmtrace-test.ipc".to_string())
        .with_tracing_enabled(true);

    // Connect to the collector
    let client = LLMTraceClient::new(config).await?;

    println!("✅ Connected to collector");
    println!();
    println!("🔥 Starting trace generation...");
    println!();

    let start_time = Instant::now();
    let target_traces_per_second = 100;
    let duration_seconds = 10;
    let total_traces = target_traces_per_second * duration_seconds;

    let mut traces_sent = 0;
    let mut observations_sent = 0;

    for i in 0..total_traces {
        let iteration_start = Instant::now();

        // Create a trace with varied characteristics
        let has_error = i % 10 == 0; // 10% error rate
        let is_expensive = i % 5 == 0; // 20% expensive calls
        let is_slow = i % 7 == 0; // ~14% slow calls

        // Create the trace
        let trace_id = client
            .create_trace(
                "test-project".to_string(),
                Some(format!("load-test-trace-{}", i)),
                Some("production".to_string()),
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

        traces_sent += 1;

        // Create an observation with metadata
        let cost = if is_expensive {
            0.05 + (i as f64 * 0.001)
        } else {
            0.001 + (i as f64 * 0.0001)
        };

        let latency = if is_slow {
            500.0 + (i as f64 * 10.0)
        } else {
            50.0 + (i as f64)
        };

        let mut metadata = HashMap::new();
        metadata.insert("cost.total_usd".to_string(), Some(serde_json::json!(cost)));
        metadata.insert("latency.ms".to_string(), Some(serde_json::json!(latency)));
        metadata.insert("test.iteration".to_string(), Some(serde_json::json!(i)));

        if has_error {
            metadata.insert("error.detected".to_string(), Some(serde_json::json!(true)));
            metadata.insert(
                "error.message".to_string(),
                Some(serde_json::json!("Simulated error")),
            );
        }

        let _observation_id = client
            .start_observation(
                "test-project".to_string(),
                Some(trace_id.clone()),
                None, // no parent
                Some(format!("test-observation-{}", i)),
                ObservationType::Generation,
                Some("production".to_string()),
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

        observations_sent += 1;

        // Print progress every 100 traces
        if (i + 1) % 100 == 0 {
            let elapsed = start_time.elapsed();
            let rate = (i + 1) as f64 / elapsed.as_secs_f64();
            println!(
                "📊 Progress: {}/{} traces ({:.1} traces/s)",
                i + 1,
                total_traces,
                rate
            );
        }

        // Rate limiting: sleep to maintain target rate
        let elapsed_iteration = iteration_start.elapsed();
        let target_duration = Duration::from_millis(1000 / target_traces_per_second as u64);

        if elapsed_iteration < target_duration {
            sleep(target_duration - elapsed_iteration).await;
        }
    }

    let total_elapsed = start_time.elapsed();
    let actual_rate = total_traces as f64 / total_elapsed.as_secs_f64();

    println!();
    println!("✅ Test Complete!");
    println!("==================");
    println!("Total traces sent:       {}", traces_sent);
    println!("Total observations sent: {}", observations_sent);
    println!(
        "Total time:              {:.2}s",
        total_elapsed.as_secs_f64()
    );
    println!("Actual rate:             {:.1} traces/s", actual_rate);
    println!(
        "Target rate:             {} traces/s",
        target_traces_per_second
    );
    println!();
    println!("📈 Statistics:");
    println!("  - Error rate:    10% ({} traces)", traces_sent / 10);
    println!("  - Expensive:     20% ({} traces)", traces_sent / 5);
    println!("  - Slow calls:    ~14% ({} traces)", traces_sent / 7);
    println!();
    println!("💡 Check the Live Tail UI to verify:");
    println!("  ✓ Events are displayed in real-time");
    println!("  ✓ Auto-scroll is working");
    println!("  ✓ Filter by cost, latency, and errors");
    println!("  ✓ No lag warnings (check footer)");
    println!(
        "  ✓ Event rate counter shows ~{} events/s",
        target_traces_per_second
    );

    Ok(())
}
