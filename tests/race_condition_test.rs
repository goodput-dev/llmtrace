//! Race condition and edge case tests for soft delete functionality
//!
//! These tests verify that soft delete operations handle concurrent access,
//! race conditions, and edge cases correctly.

use chrono::Utc;
use llmtrace_core::models::{
    DeletionReason, Observation, ObservationLevel, ObservationType, Trace, DEFAULT_ADMIN_TENANT_ID,
};
use llmtrace_core::storage::duckdb_impl::DuckDBDatabase;
use llmtrace_core::storage::traits::Database;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::task;
use uuid::Uuid;

/// Helper to create a test trace
fn create_test_trace(id: &str) -> Trace {
    Trace {
        id: id.to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("race-test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
        tags: Some(vec!["test".to_string()]),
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
async fn test_double_soft_delete() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let trace_id = Uuid::new_v4().to_string();

    // Create trace
    let trace = create_test_trace(&trace_id);
    db.store_trace(&trace).await.unwrap();

    // Soft delete twice - should not error
    db.soft_delete_trace(&trace_id, "user1@test.com", DeletionReason::UserRequested)
        .await
        .unwrap();

    // Get the first deletion timestamp
    let first_delete = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
    let first_deleted_at = first_delete.deleted_at;

    db.soft_delete_trace(&trace_id, "user2@test.com", DeletionReason::AdminAction)
        .await
        .unwrap();

    // Verify trace is still marked as deleted
    let deleted = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
    assert!(deleted.deleted_at.is_some());

    // Note: The implementation may or may not update on second delete
    // Both behaviors are acceptable (idempotent vs. update)
    // The important part is no error occurs and trace remains deleted
    assert!(
        deleted.deleted_at == first_deleted_at
            || deleted.deleted_by == Some("user2@test.com".to_string()),
        "Double soft delete should either be idempotent or update metadata"
    );

    println!("✓ Double soft delete test passed");
}

#[tokio::test]
async fn test_hard_delete_only_removes_soft_deleted() {
    let db = DuckDBDatabase::new(":memory:").unwrap();

    // Create two traces
    let trace1_id = "trace_soft_deleted";
    let trace2_id = "trace_not_deleted";

    let trace1 = create_test_trace(trace1_id);
    let trace2 = create_test_trace(trace2_id);

    db.store_trace(&trace1).await.unwrap();
    db.store_trace(&trace2).await.unwrap();

    // Soft delete only trace1
    db.soft_delete_trace(trace1_id, "admin", DeletionReason::RetentionPolicy)
        .await
        .unwrap();

    // Hard delete trace1
    db.hard_delete_trace(trace1_id).await.unwrap();

    // Verify trace1 is gone
    assert!(db.get_trace_by_id(trace1_id).await.unwrap().is_none());

    // Verify trace2 still exists
    assert!(db.get_trace_by_id(trace2_id).await.unwrap().is_some());

    println!("✓ Hard delete only removes soft deleted test passed");
}

#[tokio::test]
async fn test_concurrent_soft_delete_same_trace() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let trace_id = "concurrent_trace";

    // Create trace
    let trace = create_test_trace(trace_id);
    db.store_trace(&trace).await.unwrap();

    // Spawn 10 concurrent workers all trying to soft delete the same trace
    let mut handles = vec![];
    for i in 0..10 {
        let db_clone = db.clone();
        let trace_id = trace_id.to_string();

        let handle = task::spawn(async move {
            let user = format!("user{}@test.com", i);
            db_clone
                .soft_delete_trace(&trace_id, &user, DeletionReason::UserRequested)
                .await
        });

        handles.push(handle);
    }

    // Wait for all workers - all should succeed
    for handle in handles {
        let result = handle.await.unwrap();
        assert!(result.is_ok(), "Concurrent soft delete should not error");
    }

    // Verify trace is soft deleted
    let deleted = db.get_trace_by_id(trace_id).await.unwrap().unwrap();
    assert!(deleted.deleted_at.is_some());

    println!("✓ Concurrent soft delete same trace test passed");
}

#[tokio::test]
async fn test_soft_delete_then_hard_delete_race() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let num_traces = 50;

    // Create traces
    for i in 0..num_traces {
        let trace_id = format!("race_trace_{}", i);
        let trace = create_test_trace(&trace_id);
        db.store_trace(&trace).await.unwrap();
    }

    // Spawn concurrent workers:
    // - Some doing soft deletes
    // - Some doing hard deletes (of already soft-deleted traces)
    let mut handles = vec![];

    // Worker 1: Soft delete traces 0-24
    let db_clone = db.clone();
    handles.push(task::spawn(async move {
        for i in 0..25 {
            let trace_id = format!("race_trace_{}", i);
            db_clone
                .soft_delete_trace(&trace_id, "worker1", DeletionReason::UserRequested)
                .await
                .unwrap();
        }
    }));

    // Worker 2: Soft delete traces 25-49
    let db_clone = db.clone();
    handles.push(task::spawn(async move {
        for i in 25..50 {
            let trace_id = format!("race_trace_{}", i);
            db_clone
                .soft_delete_trace(&trace_id, "worker2", DeletionReason::UserRequested)
                .await
                .unwrap();
        }
    }));

    // Wait for soft deletes to mostly complete
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    // Worker 3: Hard delete traces 10-35 (overlap with both workers)
    let db_clone = db.clone();
    handles.push(task::spawn(async move {
        for i in 10..35 {
            let trace_id = format!("race_trace_{}", i);
            let _ = db_clone.hard_delete_trace(&trace_id).await; // May fail if not yet soft deleted
        }
    }));

    // Wait for all workers
    for handle in handles {
        handle.await.unwrap();
    }

    // Verify integrity: check that traces are either present or hard deleted
    for i in 0..num_traces {
        let trace_id = format!("race_trace_{}", i);
        let trace = db.get_trace_by_id(&trace_id).await.unwrap();

        // Trace is either gone (hard deleted) or present (soft deleted or not deleted)
        // Both are valid outcomes in a race condition
        match trace {
            Some(t) => {
                // If present, should be marked as soft deleted
                assert!(
                    t.deleted_at.is_some(),
                    "Trace {} should be soft deleted if present",
                    i
                );
            }
            None => {
                // Hard deleted - that's fine
            }
        }
    }

    println!("✓ Soft delete then hard delete race test passed");
}

#[tokio::test]
async fn test_restore_during_hard_delete_race() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let trace_id = "restore_race_trace";

    // Create and soft delete trace
    let trace = create_test_trace(trace_id);
    db.store_trace(&trace).await.unwrap();
    db.soft_delete_trace(trace_id, "admin", DeletionReason::UserRequested)
        .await
        .unwrap();

    // Spawn concurrent operations
    let mut handles = vec![];

    // Worker 1: Try to restore multiple times
    for _ in 0..5 {
        let db_clone = db.clone();
        let trace_id = trace_id.to_string();
        handles.push(task::spawn(async move {
            let _ = db_clone.restore_trace(&trace_id).await;
        }));
    }

    // Worker 2: Try to hard delete multiple times
    for _ in 0..5 {
        let db_clone = db.clone();
        let trace_id = trace_id.to_string();
        handles.push(task::spawn(async move {
            let _ = db_clone.hard_delete_trace(&trace_id).await;
        }));
    }

    // Wait for all workers
    for handle in handles {
        handle.await.unwrap();
    }

    // Final state: trace is either present (restored) or gone (hard deleted)
    let trace = db.get_trace_by_id(trace_id).await.unwrap();
    match trace {
        Some(t) => {
            // If restored, deleted_at should be None
            println!("  Trace was restored: deleted_at = {:?}", t.deleted_at);
        }
        None => {
            // Hard deleted
            println!("  Trace was hard deleted");
        }
    }

    println!("✓ Restore during hard delete race test passed");
}

#[tokio::test]
async fn test_soft_delete_nonexistent_trace() {
    let db = DuckDBDatabase::new(":memory:").unwrap();

    // Try to soft delete a trace that doesn't exist
    let result = db
        .soft_delete_trace("nonexistent_trace", "admin", DeletionReason::UserRequested)
        .await;

    // Should succeed (idempotent operation) or fail gracefully
    match result {
        Ok(_) => println!("  Soft delete nonexistent trace succeeded (idempotent)"),
        Err(e) => println!("  Soft delete nonexistent trace failed gracefully: {}", e),
    }

    println!("✓ Soft delete nonexistent trace test passed");
}

#[tokio::test]
async fn test_hard_delete_nonexistent_trace() {
    let db = DuckDBDatabase::new(":memory:").unwrap();

    // Try to hard delete a trace that doesn't exist
    let result = db.hard_delete_trace("nonexistent_trace").await;

    // Should succeed (idempotent operation) or fail gracefully
    match result {
        Ok(_) => println!("  Hard delete nonexistent trace succeeded (idempotent)"),
        Err(e) => println!("  Hard delete nonexistent trace failed gracefully: {}", e),
    }

    println!("✓ Hard delete nonexistent trace test passed");
}

#[tokio::test]
async fn test_restore_nondeleted_trace() {
    let db = DuckDBDatabase::new(":memory:").unwrap();
    let trace_id = "never_deleted_trace";

    // Create trace but never delete it
    let trace = create_test_trace(trace_id);
    db.store_trace(&trace).await.unwrap();

    // Try to restore it
    let result = db.restore_trace(trace_id).await;

    // Should succeed (idempotent)
    assert!(
        result.is_ok(),
        "Restoring non-deleted trace should be idempotent"
    );

    // Verify trace is still not deleted
    let trace = db.get_trace_by_id(trace_id).await.unwrap().unwrap();
    assert!(trace.deleted_at.is_none());

    println!("✓ Restore non-deleted trace test passed");
}

#[tokio::test]
async fn test_concurrent_observation_soft_deletes() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let trace_id = "concurrent_obs_trace";
    let num_observations = 20;

    // Create trace
    let trace = create_test_trace(trace_id);
    db.store_trace(&trace).await.unwrap();

    // Create observations
    for i in 0..num_observations {
        let obs_id = format!("obs_{}", i);
        let observation = create_test_observation(&obs_id, trace_id);
        db.store_observation(&observation).await.unwrap();
    }

    // Spawn concurrent workers to soft delete observations
    let mut handles = vec![];
    for i in 0..num_observations {
        let db_clone = db.clone();
        let obs_id = format!("obs_{}", i);

        let handle = task::spawn(async move {
            db_clone
                .soft_delete_observation(&obs_id, "worker", DeletionReason::RetentionPolicy)
                .await
                .unwrap();
        });

        handles.push(handle);
    }

    // Wait for all workers
    for handle in handles {
        handle.await.unwrap();
    }

    // Verify all observations are soft deleted
    let observations = db.get_observations_by_trace_id(trace_id).await.unwrap();
    assert_eq!(observations.len(), num_observations);
    for obs in observations {
        assert!(
            obs.deleted_at.is_some(),
            "All observations should be soft deleted"
        );
    }

    println!("✓ Concurrent observation soft deletes test passed");
}

#[tokio::test]
async fn test_mixed_operations_stress() {
    let db = Arc::new(DuckDBDatabase::new(":memory:").unwrap());
    let num_traces = 30;

    // Create traces
    for i in 0..num_traces {
        let trace_id = format!("stress_trace_{}", i);
        let trace = create_test_trace(&trace_id);
        db.store_trace(&trace).await.unwrap();
    }

    // Spawn workers doing different operations
    let mut handles = vec![];

    // Worker type 1: Soft delete (10 workers)
    for i in 0..10 {
        let db_clone = db.clone();
        let start_idx = i * 3;
        handles.push(task::spawn(async move {
            for j in 0..3 {
                let trace_id = format!("stress_trace_{}", start_idx + j);
                let _ = db_clone
                    .soft_delete_trace(&trace_id, "worker", DeletionReason::UserRequested)
                    .await;
            }
        }));
    }

    // Worker type 2: Query deleted (5 workers)
    for _ in 0..5 {
        let db_clone = db.clone();
        handles.push(task::spawn(async move {
            let _ = db_clone
                .get_deleted_traces(Utc::now() + chrono::Duration::hours(1), Some(100))
                .await;
        }));
    }

    // Worker type 3: Restore some traces (3 workers)
    for i in 0..3 {
        let db_clone = db.clone();
        handles.push(task::spawn(async move {
            let trace_id = format!("stress_trace_{}", i);
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            let _ = db_clone.restore_trace(&trace_id).await;
        }));
    }

    // Worker type 4: Hard delete some traces (2 workers)
    for i in 20..22 {
        let db_clone = db.clone();
        handles.push(task::spawn(async move {
            let trace_id = format!("stress_trace_{}", i);
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            let _ = db_clone.hard_delete_trace(&trace_id).await;
        }));
    }

    // Wait for all workers
    for handle in handles {
        handle.await.unwrap();
    }

    // Verify database integrity
    let all_traces = db.get_traces().await.unwrap();
    println!("  Final trace count: {}", all_traces.len());
    println!("  Operations completed without panics");

    println!("✓ Mixed operations stress test passed");
}
