//! Test soft delete functionality
//!
//! This example demonstrates:
//! - Soft deleting a trace
//! - Querying deleted traces
//! - Restoring a trace
//! - Hard deleting a trace permanently

use chrono::Utc;
use llmtrace_core::models::{DeletionReason, Trace, DEFAULT_ADMIN_TENANT_ID};
use llmtrace_core::storage::{Database, DuckDBDatabase};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== LLMTrace Soft Delete Test ===\n");

    // Create in-memory DuckDB database
    let db = Arc::new(DuckDBDatabase::new(":memory:")?);

    println!("1. Creating test trace...");
    let trace = Trace {
        id: "trace_test_123".to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("Test Trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
        project_id: Some("test_project".to_string()),
        user_id: None,
        tags: None,
        bookmarked: None,
        public: None,
        release: None,
        version: None,
        input: None,
        output: None,
        metadata: None,
        created_at: None,
        updated_at: None,
        session_id: None,
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };

    db.store_trace(&trace).await?;
    println!("   ✓ Trace created: {}", trace.id);

    // Verify trace exists
    let fetched = db.get_trace_by_id(&trace.id).await?;
    assert!(fetched.is_some(), "Trace should exist");
    println!("   ✓ Trace verified in database\n");

    // Soft delete the trace
    println!("2. Soft deleting trace...");
    db.soft_delete_trace(
        &trace.id,
        "admin@example.com",
        DeletionReason::UserRequested,
    )
    .await?;
    println!("   ✓ Trace soft deleted");
    println!("   ✓ Deleted by: admin@example.com");
    println!("   ✓ Reason: UserRequested\n");

    // Query deleted traces
    println!("3. Querying deleted traces...");
    let deleted = db.get_deleted_traces(Utc::now(), Some(10)).await?;
    println!("   ✓ Found {} deleted trace(s)", deleted.len());

    if let Some(deleted_trace) = deleted.first() {
        println!("   ✓ Deleted trace ID: {}", deleted_trace.id);
        if let Some(deleted_by) = &deleted_trace.deleted_by {
            println!("   ✓ Deleted by: {}", deleted_by);
        }
        if let Some(reason) = &deleted_trace.deletion_reason {
            println!("   ✓ Deletion reason: {:?}", reason);
        }
    }
    println!();

    // Restore the trace
    println!("4. Restoring trace...");
    db.restore_trace(&trace.id).await?;
    println!("   ✓ Trace restored");

    // Verify restoration
    let restored = db.get_trace_by_id(&trace.id).await?;
    assert!(restored.is_some(), "Trace should be restored");
    let restored = restored.unwrap();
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
    println!("   ✓ Trace verified as restored (deletion fields cleared)\n");

    // Hard delete permanently
    println!("5. Hard deleting trace (permanent)...");
    db.hard_delete_trace(&trace.id).await?;
    println!("   ✓ Trace permanently deleted");

    // Verify hard deletion
    let deleted_permanently = db.get_trace_by_id(&trace.id).await?;
    assert!(
        deleted_permanently.is_none(),
        "Trace should be permanently deleted"
    );
    println!("   ✓ Trace verified as permanently removed\n");

    println!("=== All Soft Delete Tests Passed ✓ ===");

    Ok(())
}
