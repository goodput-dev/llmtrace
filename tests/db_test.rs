use chrono::Utc;
use llmtrace_core::models::{
    Observation, ObservationLevel, ObservationType, Score, ScoreDataType, ScoreSource, Trace,
    DEFAULT_ADMIN_TENANT_ID,
};
use llmtrace_core::storage::duckdb_impl::DuckDBDatabase;
use llmtrace_core::storage::traits::Database;
use std::collections::HashMap;
use uuid::Uuid;

#[tokio::test]
async fn test_store_and_get_trace() {
    let db = DuckDBDatabase::new("/tmp/test_store_get.db").unwrap();
    let trace_id = Uuid::new_v4().to_string();
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
        tags: Some(vec!["tag1".to_string(), "tag2".to_string()]),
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
    };
    db.store_trace(&trace).await.unwrap();
    let retrieved_trace = db.get_trace_by_id(&trace_id).await.unwrap();
    assert!(retrieved_trace.is_some());
    assert_eq!(retrieved_trace.unwrap().id, trace_id);
}

#[tokio::test]
async fn test_update_trace() {
    let db = DuckDBDatabase::new("/tmp/test_update_trace.db").unwrap();
    let trace_id = Uuid::new_v4().to_string();

    // Create initial trace
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("original-name".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
        tags: Some(vec!["tag1".to_string()]),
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
    };
    db.store_trace(&trace).await.unwrap();

    // Update the trace
    db.update_trace(
        &trace_id,
        Some("updated-name".to_string()),
        Some("updated-user".to_string()),
        None,
        Some(vec!["tag1".to_string(), "tag2".to_string()]),
        Some(true),
    )
    .await
    .unwrap();

    // Verify updates
    let updated_trace = db.get_trace_by_id(&trace_id).await.unwrap().unwrap();
    assert_eq!(updated_trace.name, Some("updated-name".to_string()));
    assert_eq!(updated_trace.user_id, Some("updated-user".to_string()));
    assert_eq!(updated_trace.public, Some(true));
    assert_eq!(
        updated_trace.tags,
        Some(vec!["tag1".to_string(), "tag2".to_string()])
    );
}

#[tokio::test]
async fn test_update_observation() {
    let db = DuckDBDatabase::new("/tmp/test_update_observation.db").unwrap();
    let trace_id = Uuid::new_v4().to_string();
    let obs_id = Uuid::new_v4().to_string();

    // Create trace first
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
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
        project_id: Some("test-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };
    db.store_trace(&trace).await.unwrap();

    // Create observation
    let observation = Observation {
        id: obs_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        trace_id: Some(trace_id.clone()),
        project_id: "test-project".to_string(),
        environment: "test".to_string(),
        observation_type: ObservationType::Span,
        start_time: Utc::now(),
        end_time: None,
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
    };
    db.store_observation(&observation).await.unwrap();

    // Update observation
    let end_time = Utc::now();
    let output = serde_json::json!({"result": "success"});
    db.update_observation(
        &obs_id,
        Some(end_time),
        Some(output.clone()),
        None,
        Some("completed".to_string()),
        None,
        None,
        Some(1.5),
        Some(0.5),
    )
    .await
    .unwrap();

    // Note: We don't have a get_observation_by_id method, but we can verify the update succeeded
    // In a real implementation, you would verify the updated values
}

#[tokio::test]
async fn test_store_score() {
    let db = DuckDBDatabase::new("/tmp/test_store_score.db").unwrap();
    let trace_id = Uuid::new_v4().to_string();
    let score_id = Uuid::new_v4().to_string();

    // Create trace first
    let trace = Trace {
        id: trace_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("test".to_string()),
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
        project_id: Some("test-project".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };
    db.store_trace(&trace).await.unwrap();

    // Create score
    let score = Score {
        id: score_id.clone(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        timestamp: Utc::now(),
        project_id: "test-project".to_string(),
        environment: "test".to_string(),
        name: "test-score".to_string(),
        value: Some(0.95),
        source: ScoreSource::Api,
        author_user_id: None,
        comment: Some("test comment".to_string()),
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

    // Verify score was stored (we don't have get_score_by_id, but the operation should not error)
}
