//! Test Debug UI with sample data
//!
//! This example:
//! 1. Starts the Debug UI server on port 3000
//! 2. Creates sample traces with observations
//! 3. Demonstrates WebSocket real-time updates
//!
//! Run with: cargo run --example test_debug_ui
//!
//! Then open http://localhost:3000 in your browser

use chrono::Utc;
use llmtrace_core::{
    debug_ui::DebugUI,
    models::{
        Observation, ObservationLevel, ObservationType, Score, ScoreDataType, ScoreSource, Trace,
        DEFAULT_ADMIN_TENANT_ID,
    },
    storage::{Database, Db},
    Error,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    println!("🚀 Starting LLMTrace Debug UI Test\n");

    // Create database
    println!("📦 Creating DuckDB database at ./debug-ui-test.db");
    let db = Arc::new(Db::open("duckdb", "./debug-ui-test.db").await?);
    println!("✓ Database created\n");

    // Create and start Debug UI
    println!("🎨 Starting Debug UI on http://localhost:3000");
    let debug_ui = DebugUI::new(3000, db.clone()).await?;
    let _broadcast_tx = debug_ui.get_broadcast_sender();

    // Start UI server in background
    tokio::spawn(async move {
        if let Err(e) = debug_ui.start().await {
            eprintln!("Debug UI error: {}", e);
        }
    });

    // Give the server time to start
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!("✓ Debug UI started at http://localhost:3000\n");
    println!("📊 Open your browser to http://localhost:3000 to see the Debug UI\n");

    // Create sample traces
    println!("📝 Creating sample traces...\n");

    for i in 1..=5 {
        let trace_id = format!("trace-{}", Uuid::new_v4());
        let session_id = if i % 2 == 0 {
            Some(format!("session-{}", i / 2))
        } else {
            None
        };

        let trace = Trace {
            id: trace_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some(format!("Sample Trace #{}", i)),
            timestamp: Some(Utc::now()),
            environment: Some(
                match i % 3 {
                    0 => "production",
                    1 => "staging",
                    _ => "development",
                }
                .to_string(),
            ),
            tags: Some(vec!["test".to_string(), format!("group-{}", i % 2)]),
            bookmarked: Some(i == 1),
            public: Some(true),
            release: Some("v1.0.0".to_string()),
            version: Some(format!("1.{}.0", i)),
            input: Some(
                serde_json::json!({"query": format!("What is the meaning of {}?", i * 42)}),
            ),
            output: Some(serde_json::json!({"response": format!("The answer is {}", i * 42)})),
            metadata: Some({
                let mut m = HashMap::new();
                m.insert(
                    "user_agent".to_string(),
                    Some(serde_json::json!("Debug UI Test")),
                );
                m.insert(
                    "ip_address".to_string(),
                    Some(serde_json::json!("127.0.0.1")),
                );
                m
            }),
            created_at: Some(Utc::now()),
            updated_at: Some(Utc::now()),
            session_id,
            user_id: Some(format!("user-{}", i % 3)),
            project_id: Some("debug-ui-test".to_string()),
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };

        db.store_trace(&trace).await?;
        println!(
            "  ✓ Created trace: {} ({})",
            trace.name.as_ref().unwrap(),
            trace_id
        );

        // Create 1-3 observations per trace
        let num_observations = (i % 3) + 1;
        for j in 1..=num_observations {
            let obs_id = format!("obs-{}-{}", i, j);
            let start_time = Utc::now();
            let end_time = if j < num_observations {
                Some(Utc::now() + chrono::Duration::milliseconds(100 * j as i64))
            } else {
                None // Last observation is still running
            };

            let observation = Observation {
                id: obs_id.clone(),
                tenant_id: DEFAULT_ADMIN_TENANT_ID,
                trace_id: Some(trace_id.clone()),
                project_id: "debug-ui-test".to_string(),
                environment: "development".to_string(),
                observation_type: match j % 3 {
                    0 => ObservationType::Generation,
                    1 => ObservationType::Span,
                    _ => ObservationType::Event,
                },
                start_time,
                end_time,
                name: Some(format!("Operation #{}", j)),
                metadata: HashMap::new(),
                parent_observation_id: if j > 1 {
                    Some(format!("obs-{}-{}", i, j - 1))
                } else {
                    None
                },
                replay_source_id: None,
                level: if j == 2 {
                    ObservationLevel::Warning
                } else {
                    ObservationLevel::Default
                },
                status_message: None,
                version: Some("1.0.0".to_string()),
                created_at: Utc::now(),
                updated_at: Utc::now(),
                model: Some("gpt-4".to_string()),
                internal_model_id: None,
                model_parameters: None,
                input: Some(serde_json::json!({"prompt": format!("Step {}", j)})),
                output: Some(serde_json::json!({"result": format!("Output {}", j)})),
                completion_start_time: None,
                prompt_id: None,
                prompt_name: None,
                prompt_version: None,
                trace_context: None,
                latency: end_time.map(|et| (et - start_time).num_milliseconds() as f64),
                time_to_first_token: Some(50.0 * j as f64),
                usage_details: {
                    let mut details = HashMap::new();
                    details.insert("prompt_tokens".to_string(), 100 * j as i64);
                    details.insert("completion_tokens".to_string(), 50 * j as i64);
                    details.insert("total_tokens".to_string(), 150 * j as i64);
                    details
                },
                cost_details: {
                    let mut details = HashMap::new();
                    details.insert("input_cost".to_string(), 0.001 * j as f64);
                    details.insert("output_cost".to_string(), 0.002 * j as f64);
                    details.insert("total_cost".to_string(), 0.003 * j as f64);
                    details
                },
                provided_cost_details: HashMap::new(),
                input_cost: Some(0.001 * j as f64),
                output_cost: Some(0.002 * j as f64),
                total_cost: Some(0.003 * j as f64),
                input_usage: 100 * j as i64,
                output_usage: 50 * j as i64,
                total_usage: 150 * j as i64,
                deleted_at: None,
                deleted_by: None,
                deletion_reason: None,
            };

            db.store_observation(&observation).await?;
            println!("    → Added observation: {}", obs_id);
        }

        // Add a score to the first trace
        if i == 1 {
            let score = Score {
                id: format!("score-{}", Uuid::new_v4()),
                tenant_id: DEFAULT_ADMIN_TENANT_ID,
                timestamp: Utc::now(),
                project_id: "debug-ui-test".to_string(),
                environment: "development".to_string(),
                name: "quality".to_string(),
                value: Some(0.95),
                source: ScoreSource::Api,
                author_user_id: None,
                comment: Some("Excellent response!".to_string()),
                trace_id: Some(trace_id.clone()),
                session_id: None,
                dataset_run_id: None,
                metadata: HashMap::new(),
                observation_id: None,
                config_id: None,
                string_value: None,
                queue_id: None,
                created_at: Utc::now(),
                updated_at: Utc::now(),
                data_type: ScoreDataType::Numeric,
                deleted_at: None,
                deleted_by: None,
                deletion_reason: None,
            };
            db.store_score(&score).await?;
            println!("    ⭐ Added score: {}", score.value.unwrap_or(0.0));
        }

        println!();
    }

    println!("✅ Created 5 sample traces with observations\n");
    println!("🌐 Debug UI is running at http://localhost:3000");
    println!("   - View all traces in the UI");
    println!("   - Test filtering by environment, user, session");
    println!("   - WebSocket connection shows 'Live' indicator");
    println!("\n⌨️  Press Ctrl+C to stop\n");

    // Keep the server running
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
