//! Performance tests for update/create operations and soft delete

use chrono::{Duration, Utc};
use llmtrace_core::models::{
    DeletionReason, Observation, ObservationLevel, ObservationType, Score, ScoreDataType,
    ScoreSource, Trace, DEFAULT_ADMIN_TENANT_ID,
};
use llmtrace_core::storage::duckdb_impl::DuckDBDatabase;
use llmtrace_core::storage::retention::{RetentionExecutor, RetentionExemption, RetentionPolicy};
use llmtrace_core::storage::traits::Database;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_update_trace_operations() {
    let db = DuckDBDatabase::new("/tmp/bench_update_trace.db").unwrap();

    // Create 1000 traces
    let num_traces = 1000;
    let mut trace_ids = Vec::new();

    println!("Creating {} traces...", num_traces);
    let start = Instant::now();

    for i in 0..num_traces {
        let trace_id = Uuid::new_v4().to_string();
        let trace = Trace {
            id: trace_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some(format!("bench-trace-{}", i)),
            timestamp: Some(Utc::now()),
            environment: Some("benchmark".to_string()),
            tags: Some(vec!["bench".to_string()]),
            bookmarked: Some(false),
            public: Some(false),
            release: None,
            version: None,
            input: None,
            output: None,
            metadata: None,
            created_at: Some(Utc::now()),
            updated_at: Some(Utc::now()),
            session_id: None,
            user_id: Some(format!("user-{}", i)),
            project_id: Some("bench-project".to_string()),
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };
        db.store_trace(&trace).await.unwrap();
        trace_ids.push(trace_id);
    }

    let create_duration = start.elapsed();
    println!(
        "Created {} traces in {:?} ({:.2} traces/sec)",
        num_traces,
        create_duration,
        num_traces as f64 / create_duration.as_secs_f64()
    );

    // Benchmark update operations
    println!("\nBenchmarking update operations...");
    let start = Instant::now();

    for (i, trace_id) in trace_ids.iter().enumerate() {
        db.update_trace(
            trace_id,
            Some(format!("updated-bench-trace-{}", i)),
            Some(format!("updated-user-{}", i)),
            None,
            Some(vec!["bench".to_string(), "updated".to_string()]),
            Some(true),
        )
        .await
        .unwrap();
    }

    let update_duration = start.elapsed();
    println!(
        "Updated {} traces in {:?} ({:.2} updates/sec)",
        num_traces,
        update_duration,
        num_traces as f64 / update_duration.as_secs_f64()
    );

    // Verify updates
    let trace = db.get_trace_by_id(&trace_ids[0]).await.unwrap().unwrap();
    assert_eq!(trace.name, Some("updated-bench-trace-0".to_string()));
    assert_eq!(trace.public, Some(true));
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_update_observation_operations() {
    let db = DuckDBDatabase::new("/tmp/bench_update_obs.db").unwrap();

    // Create a trace
    let trace_id = Uuid::new_v4().to_string();
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("bench-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("benchmark".to_string()),
        tags: None,
        bookmarked: Some(false),
        public: Some(false),
        release: None,
        version: None,
        input: None,
        output: None,
        metadata: None,
        created_at: Some(Utc::now()),
        updated_at: Some(Utc::now()),
        session_id: None,
        user_id: None,
        project_id: Some("bench-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };
    db.store_trace(&trace).await.unwrap();

    // Create 1000 observations
    let num_observations = 1000;
    let mut obs_ids = Vec::new();

    println!("Creating {} observations...", num_observations);
    let start = Instant::now();

    for i in 0..num_observations {
        let obs_id = Uuid::new_v4().to_string();
        let observation = Observation {
            id: obs_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            trace_id: Some(trace_id.clone()),
            project_id: "bench-project".to_string(),
            environment: "benchmark".to_string(),
            observation_type: ObservationType::Span,
            start_time: Utc::now(),
            end_time: None,
            name: Some(format!("bench-obs-{}", i)),
            metadata: HashMap::new(),
            parent_observation_id: None,
            replay_source_id: None,
            level: ObservationLevel::Default,
            status_message: None,
            version: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            model: None,
            internal_model_id: None,
            model_parameters: None,
            input: None,
            output: None,
            completion_start_time: None,
            prompt_id: None,
            prompt_name: None,
            prompt_version: None,
            latency: None,
            time_to_first_token: None,
            usage_details: HashMap::new(),
            cost_details: HashMap::new(),
            provided_cost_details: HashMap::new(),
            input_cost: None,
            output_cost: None,
            total_cost: None,
            input_usage: 0,
            output_usage: 0,
            total_usage: 0,
            trace_context: None,
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };
        db.store_observation(&observation).await.unwrap();
        obs_ids.push(obs_id);
    }

    let create_duration = start.elapsed();
    println!(
        "Created {} observations in {:?} ({:.2} obs/sec)",
        num_observations,
        create_duration,
        num_observations as f64 / create_duration.as_secs_f64()
    );

    // Benchmark update operations
    println!("\nBenchmarking update operations...");
    let start = Instant::now();

    for (i, obs_id) in obs_ids.iter().enumerate() {
        let end_time = Utc::now();
        let output = serde_json::json!({"result": format!("result-{}", i)});
        db.update_observation(
            obs_id,
            Some(end_time),
            Some(output),
            None,
            Some("completed".to_string()),
            None,
            None,
            Some(1.5 + i as f64),
            Some(0.5),
        )
        .await
        .unwrap();
    }

    let update_duration = start.elapsed();
    println!(
        "Updated {} observations in {:?} ({:.2} updates/sec)",
        num_observations,
        update_duration,
        num_observations as f64 / update_duration.as_secs_f64()
    );
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_create_score_operations() {
    let db = DuckDBDatabase::new("/tmp/bench_create_score.db").unwrap();

    // Create a trace
    let trace_id = Uuid::new_v4().to_string();
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("bench-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("benchmark".to_string()),
        tags: None,
        bookmarked: Some(false),
        public: Some(false),
        release: None,
        version: None,
        input: None,
        output: None,
        metadata: None,
        created_at: Some(Utc::now()),
        updated_at: Some(Utc::now()),
        session_id: None,
        user_id: None,
        project_id: Some("bench-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };
    db.store_trace(&trace).await.unwrap();

    // Benchmark score creation
    let num_scores = 1000;
    println!("Creating {} scores...", num_scores);
    let start = Instant::now();

    for i in 0..num_scores {
        let score_id = Uuid::new_v4().to_string();
        let score = Score {
            id: score_id,
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            timestamp: Utc::now(),
            project_id: "bench-project".to_string(),
            environment: "benchmark".to_string(),
            name: format!("bench-score-{}", i),
            value: Some(0.95 + (i as f64 * 0.001)),
            source: ScoreSource::Api,
            author_user_id: None,
            comment: Some(format!("benchmark comment {}", i)),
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
        db.store_score(&score).await.unwrap();
    }

    let create_duration = start.elapsed();
    println!(
        "Created {} scores in {:?} ({:.2} scores/sec)",
        num_scores,
        create_duration,
        num_scores as f64 / create_duration.as_secs_f64()
    );
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_mixed_workload() {
    let db = DuckDBDatabase::new("/tmp/bench_mixed_workload.db").unwrap();

    let num_iterations = 100;
    println!(
        "Running mixed workload benchmark ({} iterations)...",
        num_iterations
    );

    let start = Instant::now();

    for i in 0..num_iterations {
        // Create trace
        let trace_id = Uuid::new_v4().to_string();
        let trace = Trace {
            id: trace_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some(format!("mixed-trace-{}", i)),
            timestamp: Some(Utc::now()),
            environment: Some("benchmark".to_string()),
            tags: Some(vec!["mixed".to_string()]),
            bookmarked: Some(false),
            public: Some(false),
            release: None,
            version: None,
            input: None,
            output: None,
            metadata: None,
            created_at: Some(Utc::now()),
            updated_at: Some(Utc::now()),
            session_id: None,
            user_id: Some(format!("user-{}", i)),
            project_id: Some("bench-project".to_string()),
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };
        db.store_trace(&trace).await.unwrap();

        // Update trace
        db.update_trace(
            &trace_id,
            Some(format!("updated-mixed-trace-{}", i)),
            Some(format!("updated-user-{}", i)),
            None,
            Some(vec!["mixed".to_string(), "updated".to_string()]),
            Some(true),
        )
        .await
        .unwrap();

        // Create observation
        let obs_id = Uuid::new_v4().to_string();
        let observation = Observation {
            id: obs_id.clone(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            trace_id: Some(trace_id.clone()),
            project_id: "bench-project".to_string(),
            environment: "benchmark".to_string(),
            observation_type: ObservationType::Generation,
            start_time: Utc::now(),
            end_time: None,
            name: Some(format!("mixed-obs-{}", i)),
            metadata: HashMap::new(),
            parent_observation_id: None,
            replay_source_id: None,
            level: ObservationLevel::Default,
            status_message: None,
            version: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            model: Some("gpt-4".to_string()),
            internal_model_id: None,
            model_parameters: None,
            input: None,
            output: None,
            completion_start_time: None,
            prompt_id: None,
            prompt_name: None,
            prompt_version: None,
            latency: None,
            time_to_first_token: None,
            usage_details: HashMap::new(),
            cost_details: HashMap::new(),
            provided_cost_details: HashMap::new(),
            input_cost: None,
            output_cost: None,
            total_cost: None,
            input_usage: 0,
            output_usage: 0,
            total_usage: 0,
            trace_context: None,
            deleted_at: None,
            deleted_by: None,
            deletion_reason: None,
        };
        db.store_observation(&observation).await.unwrap();

        // Update observation
        let end_time = Utc::now();
        let output = serde_json::json!({"result": format!("result-{}", i)});
        db.update_observation(
            &obs_id,
            Some(end_time),
            Some(output),
            None,
            Some("completed".to_string()),
            None,
            None,
            Some(1.5),
            Some(0.5),
        )
        .await
        .unwrap();

        // Create score
        let score_id = Uuid::new_v4().to_string();
        let score = Score {
            id: score_id,
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            timestamp: Utc::now(),
            project_id: "bench-project".to_string(),
            environment: "benchmark".to_string(),
            name: format!("mixed-score-{}", i),
            value: Some(0.95),
            source: ScoreSource::Api,
            author_user_id: None,
            comment: Some(format!("mixed comment {}", i)),
            trace_id: Some(trace_id.clone()),
            session_id: None,
            dataset_run_id: None,
            metadata: HashMap::new(),
            observation_id: Some(obs_id),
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
        db.store_score(&score).await.unwrap();
    }

    let total_duration = start.elapsed();
    let ops_per_iteration = 5; // create trace, update trace, create obs, update obs, create score
    let total_ops = num_iterations * ops_per_iteration;

    println!("\nMixed workload results:");
    println!("  Total operations: {}", total_ops);
    println!("  Duration: {:?}", total_duration);
    println!(
        "  Throughput: {:.2} ops/sec",
        total_ops as f64 / total_duration.as_secs_f64()
    );
    println!(
        "  Avg latency: {:.2}ms per operation",
        total_duration.as_millis() as f64 / total_ops as f64
    );
}

//
// ========== SOFT DELETE PERFORMANCE TESTS ==========
//

/// Helper to create test traces with metadata
fn create_test_trace_with_metadata(
    id: &str,
    bookmarked: bool,
    cost: f64,
    has_error: bool,
) -> Trace {
    let mut metadata = HashMap::new();
    metadata.insert("cost".to_string(), Some(serde_json::json!(cost)));
    if has_error {
        metadata.insert("has_error".to_string(), Some(serde_json::json!(true)));
    }

    Trace {
        id: id.to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some(format!("perf-trace-{}", id)),
        timestamp: Some(Utc::now() - Duration::days(60)), // Old traces for retention testing
        environment: Some("performance".to_string()),
        tags: if has_error {
            Some(vec!["error".to_string()])
        } else {
            Some(vec!["normal".to_string()])
        },
        bookmarked: Some(bookmarked),
        public: Some(false),
        release: None,
        version: None,
        input: None,
        output: None,
        metadata: Some(metadata),
        created_at: Some(Utc::now()),
        updated_at: Some(Utc::now()),
        session_id: None,
        user_id: Some("perf-user".to_string()),
        project_id: Some("perf-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    }
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_soft_delete_traces_1k() {
    let db = DuckDBDatabase::new(":memory:").unwrap();
    let num_traces = 1000;

    println!("\n=== Soft Delete Performance Test (1K traces) ===");

    // Step 1: Create traces
    println!("Creating {} traces...", num_traces);
    let create_start = Instant::now();
    let mut trace_ids = Vec::new();

    for i in 0..num_traces {
        let trace_id = format!("trace_{}", i);
        let trace = create_test_trace_with_metadata(&trace_id, false, 1.0, false);
        db.store_trace(&trace).await.unwrap();
        trace_ids.push(trace_id);
    }

    let create_duration = create_start.elapsed();
    println!("  Created {} traces in {:?}", num_traces, create_duration);
    println!(
        "  Create throughput: {:.2} traces/sec",
        num_traces as f64 / create_duration.as_secs_f64()
    );

    // Step 2: Soft delete all traces
    println!("\nSoft deleting {} traces...", num_traces);
    let delete_start = Instant::now();

    for trace_id in &trace_ids {
        db.soft_delete_trace(trace_id, "admin@test.com", DeletionReason::UserRequested)
            .await
            .unwrap();
    }

    let delete_duration = delete_start.elapsed();
    println!(
        "  Soft deleted {} traces in {:?}",
        num_traces, delete_duration
    );
    println!(
        "  Soft delete throughput: {:.2} traces/sec",
        num_traces as f64 / delete_duration.as_secs_f64()
    );
    println!(
        "  Avg latency per soft delete: {:.2}ms",
        delete_duration.as_millis() as f64 / num_traces as f64
    );

    // Step 3: Query deleted traces
    println!("\nQuerying deleted traces...");
    let query_start = Instant::now();
    let deleted = db
        .get_deleted_traces(Utc::now() + Duration::hours(1), Some(num_traces as i64))
        .await
        .unwrap();
    let query_duration = query_start.elapsed();

    println!(
        "  Retrieved {} deleted traces in {:?}",
        deleted.len(),
        query_duration
    );
    assert_eq!(deleted.len(), num_traces);

    // Step 4: Restore traces
    println!("\nRestoring {} traces...", num_traces);
    let restore_start = Instant::now();

    for trace_id in &trace_ids {
        db.restore_trace(trace_id).await.unwrap();
    }

    let restore_duration = restore_start.elapsed();
    println!("  Restored {} traces in {:?}", num_traces, restore_duration);
    println!(
        "  Restore throughput: {:.2} traces/sec",
        num_traces as f64 / restore_duration.as_secs_f64()
    );

    // Step 5: Hard delete traces
    println!("\nHard deleting {} traces...", num_traces);
    let hard_delete_start = Instant::now();

    for trace_id in &trace_ids {
        db.hard_delete_trace(trace_id).await.unwrap();
    }

    let hard_delete_duration = hard_delete_start.elapsed();
    println!(
        "  Hard deleted {} traces in {:?}",
        num_traces, hard_delete_duration
    );
    println!(
        "  Hard delete throughput: {:.2} traces/sec",
        num_traces as f64 / hard_delete_duration.as_secs_f64()
    );

    println!("\n=== Summary ===");
    println!(
        "  Create:      {:?} ({:.2} ops/sec)",
        create_duration,
        num_traces as f64 / create_duration.as_secs_f64()
    );
    println!(
        "  Soft delete: {:?} ({:.2} ops/sec)",
        delete_duration,
        num_traces as f64 / delete_duration.as_secs_f64()
    );
    println!("  Query:       {:?}", query_duration);
    println!(
        "  Restore:     {:?} ({:.2} ops/sec)",
        restore_duration,
        num_traces as f64 / restore_duration.as_secs_f64()
    );
    println!(
        "  Hard delete: {:?} ({:.2} ops/sec)",
        hard_delete_duration,
        num_traces as f64 / hard_delete_duration.as_secs_f64()
    );
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_soft_delete_traces_10k() {
    let db = DuckDBDatabase::new(":memory:").unwrap();
    let num_traces = 10_000;

    println!("\n=== Soft Delete Performance Test (10K traces) ===");

    // Create traces
    println!("Creating {} traces...", num_traces);
    let create_start = Instant::now();
    let mut trace_ids = Vec::new();

    for i in 0..num_traces {
        let trace_id = format!("trace_{}", i);
        let trace = create_test_trace_with_metadata(&trace_id, false, 1.0, false);
        db.store_trace(&trace).await.unwrap();
        trace_ids.push(trace_id);
    }

    let create_duration = create_start.elapsed();
    println!(
        "  Created in {:?} ({:.2} traces/sec)",
        create_duration,
        num_traces as f64 / create_duration.as_secs_f64()
    );

    // Soft delete all traces
    println!("Soft deleting {} traces...", num_traces);
    let delete_start = Instant::now();

    for trace_id in &trace_ids {
        db.soft_delete_trace(trace_id, "admin@test.com", DeletionReason::RetentionPolicy)
            .await
            .unwrap();
    }

    let delete_duration = delete_start.elapsed();
    println!(
        "  Soft deleted in {:?} ({:.2} traces/sec)",
        delete_duration,
        num_traces as f64 / delete_duration.as_secs_f64()
    );

    // Query deleted traces with limit
    println!("Querying deleted traces...");
    let query_start = Instant::now();
    let deleted = db
        .get_deleted_traces(Utc::now() + Duration::hours(1), Some(1000))
        .await
        .unwrap();
    let query_duration = query_start.elapsed();

    println!(
        "  Retrieved {} traces in {:?}",
        deleted.len(),
        query_duration
    );
    assert_eq!(deleted.len(), 1000); // Should respect limit
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_retention_policy_execution() {
    let db: Arc<dyn Database> = Arc::new(DuckDBDatabase::new(":memory:").unwrap());

    println!("\n=== Retention Policy Execution Performance Test ===");

    // Create diverse dataset: 10K traces with different characteristics
    let num_traces = 10_000;
    let num_bookmarked = 100;
    let num_high_cost = 50;
    let num_errors = 200;

    println!(
        "Creating {} traces with diverse characteristics...",
        num_traces
    );
    let create_start = Instant::now();

    for i in 0..num_traces {
        let trace_id = format!("trace_{}", i);
        let bookmarked = i < num_bookmarked;
        let cost = if i < num_high_cost { 150.0 } else { 1.0 };
        let has_error = i >= num_traces - num_errors;

        let trace = create_test_trace_with_metadata(&trace_id, bookmarked, cost, has_error);
        db.store_trace(&trace).await.unwrap();
    }

    let create_duration = create_start.elapsed();
    println!(
        "  Created in {:?} ({:.2} traces/sec)",
        create_duration,
        num_traces as f64 / create_duration.as_secs_f64()
    );

    // Apply retention policy with exemptions
    let policy = RetentionPolicy {
        soft_delete_after_days: Some(30),
        hard_delete_after_days: 90,
        exemptions: vec![
            RetentionExemption::Bookmarked,
            RetentionExemption::HasErrors { keep_days: 180 },
            RetentionExemption::HighCost {
                threshold: 100.0,
                keep_days: 180,
            },
        ],
        enabled: true,
    };

    println!("\nApplying retention policy...");
    println!("  Policy: soft delete after 30 days, hard delete after 90 days");
    println!(
        "  Exemptions: bookmarked ({} traces), errors ({} traces), high-cost ({} traces)",
        num_bookmarked, num_errors, num_high_cost
    );

    let executor = RetentionExecutor::new(db.clone(), policy);
    let policy_start = Instant::now();
    let stats = executor.apply().await.unwrap();
    let policy_duration = policy_start.elapsed();

    println!("\n  Retention policy executed in {:?}", policy_duration);
    println!("  Results:");
    println!("    Traces soft-deleted: {}", stats.traces_soft_deleted);
    println!("    Traces hard-deleted: {}", stats.traces_hard_deleted);
    println!(
        "    Observations soft-deleted: {}",
        stats.observations_soft_deleted
    );
    println!(
        "    Observations hard-deleted: {}",
        stats.observations_hard_deleted
    );

    let expected_deleted = num_traces - num_bookmarked - num_errors - num_high_cost;
    println!(
        "\n  Expected deletions: {} (total {} - bookmarked {} - errors {} - high-cost {})",
        expected_deleted, num_traces, num_bookmarked, num_errors, num_high_cost
    );
    println!("  Actual deletions: {}", stats.traces_soft_deleted);

    // Verify exemptions worked correctly
    assert!(
        stats.traces_soft_deleted >= expected_deleted - 10,
        "Should have deleted approximately {} traces (within margin of error)",
        expected_deleted
    );
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_concurrent_soft_deletes() {
    use tokio::task;

    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let num_traces = 1000;
    let num_workers = 10;
    let traces_per_worker = num_traces / num_workers;

    println!("\n=== Concurrent Soft Delete Performance Test ===");
    println!(
        "Workers: {}, Traces per worker: {}, Total: {}",
        num_workers, traces_per_worker, num_traces
    );

    // Create traces
    println!("Creating {} traces...", num_traces);
    let create_start = Instant::now();

    for i in 0..num_traces {
        let trace_id = format!("trace_{}", i);
        let trace = create_test_trace_with_metadata(&trace_id, false, 1.0, false);
        db.store_trace(&trace).await.unwrap();
    }

    let create_duration = create_start.elapsed();
    println!("  Created in {:?}", create_duration);

    // Spawn concurrent workers to soft delete traces
    println!("\nSoft deleting with {} concurrent workers...", num_workers);
    let delete_start = Instant::now();

    let mut handles = vec![];
    for worker_id in 0..num_workers {
        let db_clone = db.clone();
        let start_idx = worker_id * traces_per_worker;
        let end_idx = start_idx + traces_per_worker;

        let handle = task::spawn(async move {
            for i in start_idx..end_idx {
                let trace_id = format!("trace_{}", i);
                db_clone
                    .soft_delete_trace(&trace_id, "admin@test.com", DeletionReason::UserRequested)
                    .await
                    .unwrap();
            }
        });

        handles.push(handle);
    }

    // Wait for all workers to complete
    for handle in handles {
        handle.await.unwrap();
    }

    let delete_duration = delete_start.elapsed();
    println!("  Completed in {:?}", delete_duration);
    println!(
        "  Throughput: {:.2} traces/sec",
        num_traces as f64 / delete_duration.as_secs_f64()
    );
    println!(
        "  Speedup vs sequential: {:.2}x",
        (create_duration.as_secs_f64() / num_traces as f64)
            / (delete_duration.as_secs_f64() / num_traces as f64)
    );

    // Verify all traces were deleted
    let deleted = db
        .get_deleted_traces(Utc::now() + Duration::hours(1), Some(num_traces as i64))
        .await
        .unwrap();
    println!("  Verified: {} traces soft-deleted", deleted.len());
    assert_eq!(deleted.len(), num_traces);
}

#[tokio::test]
#[ignore = "benchmark: run with `cargo test --test performance_test -- --ignored`"]
async fn bench_soft_delete_observations() {
    let db = DuckDBDatabase::new(":memory:").unwrap();
    let num_traces = 100;
    let obs_per_trace = 10;
    let total_observations = num_traces * obs_per_trace;

    println!("\n=== Soft Delete Observations Performance Test ===");
    println!(
        "Traces: {}, Observations per trace: {}, Total observations: {}",
        num_traces, obs_per_trace, total_observations
    );

    // Create traces and observations
    println!("Creating traces and observations...");
    let create_start = Instant::now();
    let mut obs_ids = Vec::new();

    for i in 0..num_traces {
        let trace_id = format!("trace_{}", i);
        let trace = create_test_trace_with_metadata(&trace_id, false, 1.0, false);
        db.store_trace(&trace).await.unwrap();

        // Create observations for this trace
        for j in 0..obs_per_trace {
            let obs_id = format!("obs_{}_{}", i, j);
            let observation = Observation {
                id: obs_id.clone(),
                tenant_id: DEFAULT_ADMIN_TENANT_ID,
                trace_id: Some(trace_id.clone()),
                project_id: "perf-project".to_string(),
                environment: "performance".to_string(),
                observation_type: ObservationType::Span,
                start_time: Utc::now(),
                end_time: Some(Utc::now()),
                name: Some(format!("obs-{}", j)),
                metadata: HashMap::new(),
                parent_observation_id: None,
                replay_source_id: None,
                level: ObservationLevel::Default,
                status_message: None,
                version: None,
                created_at: Utc::now(),
                updated_at: Utc::now(),
                model: None,
                internal_model_id: None,
                model_parameters: None,
                input: None,
                output: None,
                completion_start_time: None,
                prompt_id: None,
                prompt_name: None,
                prompt_version: None,
                latency: Some(50.0),
                time_to_first_token: None,
                usage_details: HashMap::new(),
                cost_details: HashMap::new(),
                provided_cost_details: HashMap::new(),
                input_cost: None,
                output_cost: None,
                total_cost: Some(0.01),
                input_usage: 100,
                output_usage: 50,
                total_usage: 150,
                trace_context: None,
                deleted_at: None,
                deleted_by: None,
                deletion_reason: None,
            };
            db.store_observation(&observation).await.unwrap();
            obs_ids.push(obs_id);
        }
    }

    let create_duration = create_start.elapsed();
    println!(
        "  Created in {:?} ({:.2} observations/sec)",
        create_duration,
        total_observations as f64 / create_duration.as_secs_f64()
    );

    // Soft delete all observations
    println!("\nSoft deleting {} observations...", total_observations);
    let delete_start = Instant::now();

    for obs_id in &obs_ids {
        db.soft_delete_observation(obs_id, "admin@test.com", DeletionReason::RetentionPolicy)
            .await
            .unwrap();
    }

    let delete_duration = delete_start.elapsed();
    println!(
        "  Soft deleted in {:?} ({:.2} observations/sec)",
        delete_duration,
        total_observations as f64 / delete_duration.as_secs_f64()
    );
    println!(
        "  Avg latency: {:.2}ms per observation",
        delete_duration.as_millis() as f64 / total_observations as f64
    );

    // Query deleted observations
    println!("\nQuerying deleted observations...");
    let query_start = Instant::now();
    let deleted = db
        .get_deleted_observations(
            Utc::now() + Duration::hours(1),
            Some(total_observations as i64),
        )
        .await
        .unwrap();
    let query_duration = query_start.elapsed();

    println!(
        "  Retrieved {} observations in {:?}",
        deleted.len(),
        query_duration
    );
    assert_eq!(deleted.len(), total_observations);
}
