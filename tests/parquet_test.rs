//! Unit tests for Parquet serialization and deserialization

use chrono::Utc;
use llmtrace_core::models::{Trace, DEFAULT_ADMIN_TENANT_ID};
use llmtrace_core::storage::parquet::{ParquetConfig, ParquetTraceWriter};
use std::fs::{self, File};
use tempfile::TempDir;

/// Helper to create a test trace
fn create_test_trace(id: &str) -> Trace {
    Trace {
        id: id.to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: Some("test-trace".to_string()),
        timestamp: Some(Utc::now()),
        environment: Some("production".to_string()),
        tags: Some(vec!["important".to_string(), "test".to_string()]),
        bookmarked: Some(true),
        public: Some(false),
        release: Some("v1.0.0".to_string()),
        version: Some("1.0".to_string()),
        input: Some(serde_json::json!({"prompt": "test"})),
        output: Some(serde_json::json!({"result": "success"})),
        metadata: None,
        created_at: Some(Utc::now()),
        updated_at: Some(Utc::now()),
        session_id: Some("session_123".to_string()),
        user_id: Some("user_456".to_string()),
        project_id: Some("project_789".to_string()),
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    }
}

#[test]
fn test_parquet_config_default() {
    let config = ParquetConfig::default();

    // Verify default configuration
    assert_eq!(config.max_row_group_size, 1_000_000);
    assert_eq!(config.data_page_size, 1024 * 1024); // 1MB
    assert!(config.dictionary_enabled);
    assert!(config.statistics_enabled);
}

#[test]
fn test_parquet_writer_creation() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let buffer_size = 100;

    let result = ParquetTraceWriter::new(file, config, buffer_size);
    assert!(result.is_ok());
}

#[test]
fn test_parquet_write_single_trace() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("single_trace.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let buffer_size = 100;

    let mut writer = ParquetTraceWriter::new(file, config, buffer_size).unwrap();

    // Write a single trace
    let trace = create_test_trace("trace_001");
    let result = writer.write(trace);
    assert!(result.is_ok());

    // Close the writer
    let result = writer.close();
    assert!(result.is_ok());

    // Verify file was created and has content
    let metadata = fs::metadata(&file_path).unwrap();
    assert!(metadata.len() > 0);
}

#[test]
fn test_parquet_write_multiple_traces() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("multiple_traces.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let buffer_size = 100;

    let mut writer = ParquetTraceWriter::new(file, config, buffer_size).unwrap();

    // Write multiple traces
    for i in 0..10 {
        let trace_id = format!("trace_{:03}", i);
        let trace = create_test_trace(&trace_id);
        writer.write(trace).unwrap();
    }

    writer.close().unwrap();

    // Verify file was created and has content
    let metadata = fs::metadata(&file_path).unwrap();
    assert!(metadata.len() > 0);
}

#[test]
fn test_parquet_write_with_flush() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("flush_test.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let buffer_size = 5; // Small buffer to trigger flush

    let mut writer = ParquetTraceWriter::new(file, config, buffer_size).unwrap();

    // Write traces that exceed buffer size
    for i in 0..10 {
        let trace_id = format!("trace_{:03}", i);
        let trace = create_test_trace(&trace_id);
        writer.write(trace).unwrap();

        // Manually flush after every 5 traces
        if i == 4 {
            writer.flush().unwrap();
        }
    }

    writer.close().unwrap();

    // Verify file exists
    assert!(file_path.exists());
}

#[test]
fn test_parquet_compression() {
    let temp_dir = TempDir::new().unwrap();

    // Write with compression (default is ZSTD)
    let compressed_path = temp_dir.path().join("compressed.parquet");
    let file = File::create(&compressed_path).unwrap();
    let config = ParquetConfig::default(); // Uses ZSTD by default
    let mut writer = ParquetTraceWriter::new(file, config, 100).unwrap();

    // Write several traces
    for i in 0..100 {
        let trace = create_test_trace(&format!("trace_{}", i));
        writer.write(trace).unwrap();
    }
    writer.close().unwrap();

    // Verify file exists and check size
    let compressed_size = fs::metadata(&compressed_path).unwrap().len();
    assert!(compressed_size > 0);

    // ZSTD compression should create reasonably sized file
    // With 100 traces, even with compression, file should be < 1MB
    assert!(compressed_size < 1024 * 1024);
}

#[test]
fn test_parquet_hive_partitioning_structure() {
    // Test creating Hive-style partitioned directory structure
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    // Create Hive-style partitioned paths
    let partitions = vec![
        "project=project_123/date=2025-01-01/hour=12",
        "project=project_123/date=2025-01-01/hour=13",
        "project=project_456/date=2025-01-01/hour=12",
    ];

    for partition in &partitions {
        let partition_path = base_path.join(partition);
        fs::create_dir_all(&partition_path).unwrap();

        let file_path = partition_path.join("traces.parquet");
        let file = File::create(&file_path).unwrap();
        let config = ParquetConfig::default();
        let mut writer = ParquetTraceWriter::new(file, config, 10).unwrap();

        // Write a few traces
        for i in 0..3 {
            let trace = create_test_trace(&format!("trace_{}", i));
            writer.write(trace).unwrap();
        }
        writer.close().unwrap();

        // Verify file exists in partition
        assert!(file_path.exists());
    }

    // Verify all partition directories exist
    for partition in &partitions {
        let partition_path = base_path.join(partition);
        assert!(partition_path.exists());
        assert!(partition_path.join("traces.parquet").exists());
    }
}

#[test]
fn test_parquet_write_trace_with_nulls() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("nulls.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let mut writer = ParquetTraceWriter::new(file, config, 100).unwrap();

    // Create trace with many null/None fields
    let trace = Trace {
        id: "minimal_trace".to_string(),
        tenant_id: DEFAULT_ADMIN_TENANT_ID,
        name: None,
        timestamp: None,
        environment: None,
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
        user_id: None,
        project_id: None,
        deleted_at: None,
        deleted_by: None,
        deletion_reason: None,
    };

    let result = writer.write(trace);
    assert!(result.is_ok());

    writer.close().unwrap();

    // Verify file was created
    assert!(file_path.exists());
}

#[test]
fn test_parquet_write_large_dataset() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("large_dataset.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let buffer_size = 1000;

    let mut writer = ParquetTraceWriter::new(file, config, buffer_size).unwrap();

    // Write 5000 traces
    for i in 0..5000 {
        let trace = create_test_trace(&format!("trace_{:05}", i));
        writer.write(trace).unwrap();
    }

    writer.close().unwrap();

    // Verify file was created
    let metadata = fs::metadata(&file_path).unwrap();
    assert!(metadata.len() > 0);

    // File should be reasonably sized with compression
    // 5000 traces should be < 10MB with ZSTD compression
    assert!(metadata.len() < 10 * 1024 * 1024);
}

#[test]
fn test_parquet_custom_config() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("custom_config.parquet");

    let file = File::create(&file_path).unwrap();

    // Create custom configuration
    let config = ParquetConfig {
        compression: parquet::basic::Compression::ZSTD(parquet::basic::ZstdLevel::default()),
        max_row_group_size: 500,
        data_page_size: 512 * 1024, // 512KB
        dictionary_enabled: true,
        statistics_enabled: true,
    };

    let mut writer = ParquetTraceWriter::new(file, config, 100).unwrap();

    // Write traces
    for i in 0..100 {
        let trace = create_test_trace(&format!("trace_{}", i));
        writer.write(trace).unwrap();
    }

    writer.close().unwrap();

    // Verify file exists
    assert!(file_path.exists());
}

#[test]
fn test_parquet_file_size_with_compression() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("compression_test.parquet");

    let file = File::create(&file_path).unwrap();
    let config = ParquetConfig::default();
    let mut writer = ParquetTraceWriter::new(file, config, 100).unwrap();

    // Write 1000 traces with realistic data
    for i in 0..1000 {
        let mut trace = create_test_trace(&format!("trace_{}", i));
        // Add some realistic data
        trace.input = Some(serde_json::json!({
            "prompt": format!("This is a test prompt number {}", i),
            "parameters": {
                "temperature": 0.7,
                "max_tokens": 100
            }
        }));
        trace.output = Some(serde_json::json!({
            "result": format!("This is a test result for trace {}", i),
            "tokens": 50
        }));
        writer.write(trace).unwrap();
    }

    writer.close().unwrap();

    let file_size = fs::metadata(&file_path).unwrap().len();

    // With ZSTD compression, 1000 traces should be well under 5MB
    assert!(file_size < 5 * 1024 * 1024);

    // Print file size for reference
    println!(
        "Compressed 1000 traces: {} bytes ({:.2} KB)",
        file_size,
        file_size as f64 / 1024.0
    );
}

#[test]
fn test_parquet_multiple_files_same_partition() {
    // Test writing multiple Parquet files to the same partition
    let temp_dir = TempDir::new().unwrap();
    let partition_path = temp_dir.path().join("project=test/date=2025-01-01/hour=12");
    fs::create_dir_all(&partition_path).unwrap();

    // Write multiple files to same partition
    for file_num in 0..3 {
        let file_path = partition_path.join(format!("traces_{}.parquet", file_num));
        let file = File::create(&file_path).unwrap();
        let config = ParquetConfig::default();
        let mut writer = ParquetTraceWriter::new(file, config, 100).unwrap();

        // Write traces to this file
        for i in 0..10 {
            let trace_id = format!("trace_{}_{}", file_num, i);
            let trace = create_test_trace(&trace_id);
            writer.write(trace).unwrap();
        }

        writer.close().unwrap();
        assert!(file_path.exists());
    }

    // Verify all files exist in the partition
    for file_num in 0..3 {
        let file_path = partition_path.join(format!("traces_{}.parquet", file_num));
        assert!(file_path.exists());
    }
}
