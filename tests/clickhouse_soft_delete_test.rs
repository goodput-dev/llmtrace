//! ClickHouse-specific soft delete and retention tests
//!
//! These tests verify that the ClickHouse implementation correctly handles
//! soft delete operations, which use ClickHouse-specific SQL syntax.
//!
//! Note: These tests require a running ClickHouse instance.
//! Set CLICKHOUSE_URL environment variable to run these tests.
//! Example: CLICKHOUSE_URL=http://localhost:8123 cargo test --test clickhouse_soft_delete_test

#![cfg(test)]

use chrono::{Duration, Utc};
use llmtrace_core::models::{
    DeletionReason, Observation, ObservationLevel, ObservationType, Trace, DEFAULT_ADMIN_TENANT_ID,
};
use llmtrace_core::storage::clickhouse_impl::ClickHouseDatabase;
use llmtrace_core::storage::retention::{RetentionExecutor, RetentionExemption, RetentionPolicy};
use llmtrace_core::storage::traits::Database;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Helper to check if ClickHouse is available
fn clickhouse_available() -> bool {
    std::env::var("CLICKHOUSE_URL").is_ok()
}

/// Helper to create ClickHouse database for testing
async fn create_test_db() -> Option<ClickHouseDatabase> {
    if !clickhouse_available() {
        println!("⚠️  Skipping ClickHouse tests - CLICKHOUSE_URL not set");
        return None;
    }

    let url =
        std::env::var("CLICKHOUSE_URL").unwrap_or_else(|_| "http://localhost:8123".to_string());

    match ClickHouseDatabase::new(&url) {
        Ok(db) => Some(db),
        Err(e) => {
            println!("⚠️  Could not connect to ClickHouse: {}", e);
            None
        }
    }
}

/// Helper to create a test trace
fn create_test_trace(id: &str, bookmarked: bool, has_error: bool) -> Trace {
    Trace {
        id: id.to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("clickhouse-test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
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
        metadata: None,
        created_at: Some(Utc::now()),
        updated_at: Some(Utc::now()),
        session_id: None,
        user_id: Some("test-user".to_string()),
        project_id: Some("test-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    }
}

/// Helper to create a test observation
fn create_test_observation(id: &str, trace_id: &str) -> Observation {
    Observation {
        id: id.to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        trace_id: Some(trace_id.to_string()),
        project_id: "test-project".to_string(),
        environment: "test".to_string(),
        observation_type: ObservationType::Span,
        start_time: Utc::now(),
        end_time: Some(Utc::now()),
        name: Some("test-obs".to_string()),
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
    }
}

#[tokio::test]
async fn test_clickhouse_soft_delete_trace() {
    let Some(db) = create_test_db().await else {
        return; // Skip if ClickHouse not available
    };

    let trace_id = Uuid::new_v4().to_string();

    // Create and store trace
    let trace = create_test_trace(&trace_id, false, false);
    db.store_trace(&trace).await.unwrap();

    // Verify trace exists and is not deleted
    let fetched = db.get_trace_by_id(&trace_id).await.unwrap();
    assert!(fetched.is_some());
    assert!(fetched.unwrap().deleted_at.is_none());

    // Soft delete the trace using ClickHouse ALTER TABLE UPDATE
    db.soft_delete_trace(&trace_id, "admin@test.com", DeletionReason::UserRequested)
        .await
        .unwrap();

    // Verify soft delete fields are set correctly
    let deleted = db.get_trace_by_id(&trace_id).await.unwrap();
    assert!(deleted.is_some());
    let deleted = deleted.unwrap();
    assert!(deleted.deleted_at.is_some(), "deleted_at should be set");
    assert_eq!(deleted.deleted_by, Some("admin@test.com".to_string()));
    assert!(matches!(
        deleted.deletion_reason,
        Some(DeletionReason::UserRequested)
    ));

    println!("✓ ClickHouse soft delete trace test passed");
}

#[tokio::test]
async fn test_clickhouse_soft_delete_observation() {
    let Some(db) = create_test_db().await else {
        return;
    };

    let trace_id = Uuid::new_v4().to_string();
    let obs_id = Uuid::new_v4().to_string();

    // Create trace and observation
    let trace = create_test_trace(&trace_id, false, false);
    db.store_trace(&trace).await.unwrap();

    let observation = create_test_observation(&obs_id, &trace_id);
    db.store_observation(&observation).await.unwrap();

    // Soft delete the observation
    db.soft_delete_observation(&obs_id, "admin@test.com", DeletionReason::RetentionPolicy)
        .await
        .unwrap();

    // Verify observation is marked as deleted
    let observations = db.get_observations_by_trace_id(&trace_id).await.unwrap();
    assert_eq!(observations.len(), 1);
    assert!(observations[0].deleted_at.is_some());
    assert_eq!(
        observations[0].deleted_by,
        Some("admin@test.com".to_string())
    );

    println!("✓ ClickHouse soft delete observation test passed");
}

#[tokio::test]
async fn test_clickhouse_get_deleted_traces() {
    let Some(db) = create_test_db().await else {
        return;
    };

    // Create and soft delete multiple traces
    let mut trace_ids = Vec::new();
    for i in 0..5 {
        let trace_id = format!("ch_trace_{}", i);
        let trace = create_test_trace(&trace_id, false, false);
        db.store_trace(&trace).await.unwrap();
        db.soft_delete_trace(&trace_id, "admin@test.com", DeletionReason::UserRequested)
            .await
            .unwrap();
        trace_ids.push(trace_id);
    }

    // Query deleted traces using ClickHouse-specific query
    let cutoff = Utc::now() + Duration::hours(1); // Future time to include all
    let deleted = db.get_deleted_traces(cutoff, Some(10)).await.unwrap();

    assert!(
        deleted.len() >= 5,
        "Should retrieve at least 5 deleted traces"
    );

    // Verify all our traces are in the deleted set
    for trace_id in &trace_ids {
        let found = deleted.iter().any(|t| &t.id == trace_id);
        assert!(found, "Trace {} should be in deleted traces", trace_id);
    }

    println!("✓ ClickHouse get deleted traces test passed");
}

#[tokio::test]
async fn test_clickhouse_restore_trace() {
    let Some(db) = create_test_db().await else {
        return;
    };

    let trace_id = Uuid::new_v4().to_string();

    // Create, soft delete, then restore
    let trace = create_test_trace(&trace_id, false, false);
    db.store_trace(&trace).await.unwrap();
    db.soft_delete_trace(&trace_id, "admin@test.com", DeletionReason::UserRequested)
        .await
        .unwrap();

    // Verify it's deleted
    let deleted = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
    assert!(deleted.deleted_at.is_some());

    // Restore using ClickHouse UPDATE
    db.restore_trace(&trace_id).await.unwrap();

    // Verify restoration
    let restored = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
    assert!(
        restored.deleted_at.is_none(),
        "deleted_at should be cleared"
    );
    assert!(
        restored.deleted_by.is_none(),
        "deleted_by should be cleared"
    );
    assert!(
        restored.deletion_reason.is_none(),
        "deletion_reason should be cleared"
    );

    println!("✓ ClickHouse restore trace test passed");
}

#[tokio::test]
async fn test_clickhouse_hard_delete_trace() {
    let Some(db) = create_test_db().await else {
        return;
    };

    let trace_id = Uuid::new_v4().to_string();

    // Create trace
    let trace = create_test_trace(&trace_id, false, false);
    db.store_trace(&trace).await.unwrap();

    // Verify it exists
    assert!(db.get_trace_by_id(&trace_id).await.unwrap().is_some());

    // Hard delete using ClickHouse ALTER TABLE DELETE
    db.hard_delete_trace(&trace_id).await.unwrap();

    // Verify it's permanently gone
    assert!(db.get_trace_by_id(&trace_id).await.unwrap().is_none());

    println!("✓ ClickHouse hard delete trace test passed");
}

#[tokio::test]
async fn test_clickhouse_hard_delete_observation() {
    let Some(db) = create_test_db().await else {
        return;
    };

    let trace_id = Uuid::new_v4().to_string();
    let obs_id = Uuid::new_v4().to_string();

    // Create trace and observation
    let trace = create_test_trace(&trace_id, false, false);
    db.store_trace(&trace).await.unwrap();

    let observation = create_test_observation(&obs_id, &trace_id);
    db.store_observation(&observation).await.unwrap();

    // Verify observation exists
    let obs_list = db.get_observations_by_trace_id(&trace_id).await.unwrap();
    assert_eq!(obs_list.len(), 1);

    // Hard delete
    db.hard_delete_observation(&obs_id).await.unwrap();

    // Verify it's gone
    let obs_list = db.get_observations_by_trace_id(&trace_id).await.unwrap();
    assert_eq!(obs_list.len(), 0);

    println!("✓ ClickHouse hard delete observation test passed");
}

#[tokio::test]
async fn test_clickhouse_deletion_reason_types() {
    let Some(db) = create_test_db().await else {
        return;
    };

    // Test all deletion reason types
    let reasons = [
        DeletionReason::UserRequested,
        DeletionReason::RetentionPolicy,
        DeletionReason::GdprCompliance,
        DeletionReason::AdminAction,
    ];

    for (i, reason) in reasons.iter().enumerate() {
        let trace_id = format!("ch_reason_trace_{}", i);
        let trace = create_test_trace(&trace_id, false, false);
        db.store_trace(&trace).await.unwrap();
        db.soft_delete_trace(&trace_id, "admin@test.com", reason.clone())
            .await
            .unwrap();

        let deleted = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
        assert!(deleted.deleted_at.is_some());
        assert_eq!(deleted.deletion_reason, Some(reason.clone()));
    }

    println!("✓ ClickHouse deletion reason types test passed");
}

#[tokio::test]
async fn test_clickhouse_retention_policy_integration() {
    let Some(db) = create_test_db().await else {
        return;
    };

    let db_arc: Arc<dyn Database> = Arc::new(db);

    // Create old traces with different characteristics
    let old_time = Utc::now() - Duration::days(60);

    let mut bookmarked_trace = create_test_trace("ch_bookmarked", true, false);
    bookmarked_trace.timestamp = Some(old_time);
    db_arc.store_trace(&bookmarked_trace).await.unwrap();

    let mut normal_trace = create_test_trace("ch_normal", false, false);
    normal_trace.timestamp = Some(old_time);
    db_arc.store_trace(&normal_trace).await.unwrap();

    // Apply retention policy
    let policy = RetentionPolicy {
        soft_delete_after_days: Some(30),
        hard_delete_after_days: 90,
        exemptions: vec![RetentionExemption::Bookmarked],
        enabled: true,
    };

    let executor = RetentionExecutor::new(db_arc.clone(), policy);
    let stats = executor.apply().await.unwrap();

    // Verify bookmarked trace is NOT soft deleted
    let bookmarked = db_arc
        .get_trace_by_id("ch_bookmarked")
        .await
        .unwrap()
        .unwrap();
    assert!(
        bookmarked.deleted_at.is_none(),
        "Bookmarked trace should be exempt"
    );

    // Verify normal trace IS soft deleted
    let normal = db_arc.get_trace_by_id("ch_normal").await.unwrap().unwrap();
    assert!(
        normal.deleted_at.is_some(),
        "Normal trace should be deleted"
    );

    assert!(
        stats.traces_soft_deleted >= 1,
        "Should have soft deleted at least 1 trace"
    );

    println!("✓ ClickHouse retention policy integration test passed");
}

#[tokio::test]
async fn test_clickhouse_concurrent_soft_deletes() {
    let Some(db) = create_test_db().await else {
        return;
    };

    use tokio::task;

    let db = Arc::new(db);
    let num_traces = 20;
    let num_workers = 4;

    // Create traces
    for i in 0..num_traces {
        let trace_id = format!("ch_concurrent_{}", i);
        let trace = create_test_trace(&trace_id, false, false);
        db.store_trace(&trace).await.unwrap();
    }

    // Spawn concurrent workers to soft delete traces
    let mut handles = vec![];
    for worker_id in 0..num_workers {
        let db_clone = db.clone();
        let start_idx = worker_id * (num_traces / num_workers);
        let end_idx = start_idx + (num_traces / num_workers);

        let handle = task::spawn(async move {
            for i in start_idx..end_idx {
                let trace_id = format!("ch_concurrent_{}", i);
                db_clone
                    .soft_delete_trace(&trace_id, "worker", DeletionReason::UserRequested)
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

    // Verify all traces were deleted
    let deleted = db
        .get_deleted_traces(Utc::now() + Duration::hours(1), Some(num_traces as i64))
        .await
        .unwrap();
    let our_traces = deleted
        .iter()
        .filter(|t| t.id.starts_with("ch_concurrent_"))
        .count();
    assert_eq!(our_traces, num_traces, "All traces should be soft deleted");

    println!("✓ ClickHouse concurrent soft deletes test passed");
}

#[tokio::test]
async fn test_clickhouse_query_performance() {
    let Some(db) = create_test_db().await else {
        return;
    };

    use std::time::Instant;

    // Create and soft delete 100 traces
    println!("Creating 100 traces for performance test...");
    for i in 0..100 {
        let trace_id = format!("ch_perf_{}", i);
        let trace = create_test_trace(&trace_id, false, false);
        db.store_trace(&trace).await.unwrap();
        db.soft_delete_trace(&trace_id, "admin", DeletionReason::RetentionPolicy)
            .await
            .unwrap();
    }

    // Benchmark query performance
    let start = Instant::now();
    let deleted = db
        .get_deleted_traces(Utc::now() + Duration::hours(1), Some(100))
        .await
        .unwrap();
    let duration = start.elapsed();

    let our_traces = deleted
        .iter()
        .filter(|t| t.id.starts_with("ch_perf_"))
        .count();
    assert!(
        our_traces >= 100,
        "Should retrieve at least 100 deleted traces"
    );

    println!(
        "✓ ClickHouse query retrieved {} traces in {:?}",
        our_traces, duration
    );
    println!(
        "  Query rate: {:.2} traces/sec",
        our_traces as f64 / duration.as_secs_f64()
    );
}
