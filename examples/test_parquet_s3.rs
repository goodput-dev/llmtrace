//! Test Parquet file generation for S3 storage
//!
//! This example demonstrates:
//! - Converting traces to Parquet format
//! - Using ZSTD compression
//! - Hive-style partitioning structure
//! - Writing Parquet files (ready for S3 upload)

use chrono::Utc;
use llmtrace_core::models::{Trace, DEFAULT_ADMIN_TENANT_ID};
use llmtrace_core::storage::parquet::{ParquetConfig, ParquetTraceWriter};
use std::fs::{self, File};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== LLMTrace Parquet/S3 Test ===\n");

    // Create test traces
    println!("1. Creating test traces...");
    let traces = [
        Trace {
            id: "trace_001".to_string(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some("First Trace".to_string()),
            timestamp: Some(Utc::now()),
            environment: Some("production".to_string()),
            project_id: Some("project_123".to_string()),
            user_id: Some("user_456".to_string()),
            tags: Some(vec!["important".to_string(), "customer".to_string()]),
            bookmarked: Some(true),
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
        },
        Trace {
            id: "trace_002".to_string(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some("Second Trace".to_string()),
            timestamp: Some(Utc::now()),
            environment: Some("production".to_string()),
            project_id: Some("project_123".to_string()),
            user_id: Some("user_789".to_string()),
            tags: Some(vec!["test".to_string()]),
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
        },
        Trace {
            id: "trace_003".to_string(),
            tenant_id: DEFAULT_ADMIN_TENANT_ID,
            name: Some("Third Trace".to_string()),
            timestamp: Some(Utc::now()),
            environment: Some("staging".to_string()),
            project_id: Some("project_456".to_string()),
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
        },
    ];
    println!("   ✓ Created {} test traces\n", traces.len());

    // Show Parquet configuration
    println!("2. Parquet configuration:");
    let config = ParquetConfig::default();
    let buffer_size = 1000; // traces per file
    println!("   - Compression: ZSTD (default level)");
    println!(
        "   - Max row group size: {:?} rows",
        config.max_row_group_size
    );
    println!("   - Data page size: {} bytes", config.data_page_size);
    println!("   - Dictionary encoding: {}", config.dictionary_enabled);
    println!("   - Statistics enabled: {}", config.statistics_enabled);
    println!("   - Buffer size: {} traces\n", buffer_size);

    // Create temporary directory for Parquet files
    let temp_dir = "/tmp/llmtrace_parquet_test";
    fs::create_dir_all(temp_dir)?;
    println!("3. Writing Parquet files...");

    // Example 1: Single project partition
    let file_path_1 = format!(
        "{}/project=project_123/date=2025-11-09/hour=12/traces.parquet",
        temp_dir
    );
    let dir_1 = format!("{}/project=project_123/date=2025-11-09/hour=12", temp_dir);
    fs::create_dir_all(&dir_1)?;

    let file_1 = File::create(&file_path_1)?;
    let mut writer = ParquetTraceWriter::new(file_1, config.clone(), buffer_size)?;

    // Write traces individually
    for trace in &traces[0..2] {
        // First two traces for project_123
        writer.write(trace.clone())?;
    }
    writer.close()?;

    let file_size_1 = fs::metadata(&file_path_1)?.len();
    println!("   ✓ Written: {}", file_path_1);
    println!(
        "   ✓ File size: {} bytes ({:.2} KB)",
        file_size_1,
        file_size_1 as f64 / 1024.0
    );
    println!("   ✓ Hive partition: project=project_123/date=2025-11-09/hour=12");
    println!("   ✓ Traces written: 2\n");

    // Demonstrate multiple partitions
    println!("4. Creating additional partition...");
    let file_path_2 = format!(
        "{}/project=project_456/date=2025-11-09/hour=13/traces.parquet",
        temp_dir
    );
    let dir_2 = format!("{}/project=project_456/date=2025-11-09/hour=13", temp_dir);
    fs::create_dir_all(&dir_2)?;

    let file_2 = File::create(&file_path_2)?;
    let mut writer_2 = ParquetTraceWriter::new(file_2, config.clone(), buffer_size)?;
    writer_2.write(traces[2].clone())?; // Third trace for project_456
    writer_2.close()?;

    let file_size_2 = fs::metadata(&file_path_2)?.len();
    println!("   ✓ Written: {}", file_path_2);
    println!(
        "   ✓ File size: {} bytes ({:.2} KB)",
        file_size_2,
        file_size_2 as f64 / 1024.0
    );
    println!("   ✓ Hive partition: project=project_456/date=2025-11-09/hour=13");
    println!("   ✓ Traces written: 1\n");

    // Show directory structure
    println!("5. S3-compatible directory structure:");
    println!("   /tmp/llmtrace_parquet_test/");
    println!("   ├── project=project_123/");
    println!("   │   └── date=2025-11-09/");
    println!("   │       └── hour=12/");
    println!("   │           └── traces.parquet ({} bytes)", file_size_1);
    println!("   └── project=project_456/");
    println!("       └── date=2025-11-09/");
    println!("           └── hour=13/");
    println!(
        "               └── traces.parquet ({} bytes)\n",
        file_size_2
    );

    println!("6. S3 upload simulation:");
    println!("   These files would be uploaded to:");
    println!(
        "   s3://bucket-name/traces/project=project_123/date=2025-11-09/hour=12/traces.parquet"
    );
    println!(
        "   s3://bucket-name/traces/project=project_456/date=2025-11-09/hour=13/traces.parquet"
    );
    println!();
    println!("   Query engines (ClickHouse/DuckDB) can then:");
    println!("   - Query by project: WHERE project = 'project_123'");
    println!("   - Query by date: WHERE date = '2025-11-09'");
    println!("   - Query by hour: WHERE hour = 12");
    println!("   - Partition pruning automatically optimizes queries\n");

    println!("7. Compression benefits:");
    let total_size = file_size_1 + file_size_2;
    println!(
        "   Total Parquet size: {} bytes ({:.2} KB)",
        total_size,
        total_size as f64 / 1024.0
    );
    println!("   ZSTD compression typically achieves:");
    println!("   - 5-10x space reduction for JSON data");
    println!("   - Better than Snappy (default in some systems)");
    println!("   - S3 cost at $0.023/GB after compression\n");

    println!("=== Parquet/S3 Test Complete ✓ ===");
    println!("\nFiles written to: {}", temp_dir);
    println!("Clean up with: rm -rf {}", temp_dir);

    Ok(())
}
