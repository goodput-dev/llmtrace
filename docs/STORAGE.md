# S3 Storage Architecture & Best Practices

## Current State Assessment

### ❌ What's Missing

1. **No S3 Implementation**
   - No `src/storage/s3_impl.rs` file
   - No Parquet writer/reader implementation
   - No object storage client (AWS SDK, MinIO client)

2. **No Compaction Strategy**
   - No small file merging
   - No file size optimization
   - No background compaction jobs

3. **No Soft Delete**
   - No `deleted_at` timestamp fields
   - No tombstone markers
   - No retention policy enforcement

4. **No Data Lifecycle Management**
   - No hot → warm → cold transitions
   - No automated archival
   - No TTL-based cleanup

5. **No Dependencies**
   - Missing `parquet` crate
   - Missing `arrow` crate for columnar data
   - Missing `aws-sdk-s3` or `object_store` crate

---

## Production-Grade S3 + Parquet Architecture

### Overview: Three-Tier Storage Strategy

```
┌─────────────────────────────────────────────────────────────┐
│                     WRITE PATH                               │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  Client SDK → Collector → ClickHouse (Hot Storage)          │
│                              ↓                               │
│                         Large Blobs?                         │
│                              ↓                               │
│                    S3 Object Storage                         │
│                    (Reference in CH)                         │
│                                                              │
└─────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────┐
│                  STORAGE TIERS                               │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  HOT (ClickHouse)                                           │
│  ├── Recent data (last 7 days)                             │
│  ├── Fast queries (sub-100ms)                              │
│  ├── Full-text search                                      │
│  └── Cost: ~$0.10/GB/month                                 │
│                                                              │
│  WARM (S3 Standard)                                         │
│  ├── 7-90 days old                                          │
│  ├── Parquet format                                        │
│  ├── Compacted files (128MB-1GB)                           │
│  ├── Partitioned by date/project                           │
│  └── Cost: ~$0.023/GB/month                                │
│                                                              │
│  COLD (S3 Glacier)                                          │
│  ├── 90+ days old                                           │
│  ├── Archived for compliance                               │
│  ├── Retrieval: minutes to hours                           │
│  └── Cost: ~$0.004/GB/month                                │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

---

## 1. Parquet Format Best Practices

### Schema Design

```rust
// Optimized Parquet schema for traces
pub struct TraceParquet {
    // Partition keys (should be in filename, not in data)
    // project_id: String,
    // date: Date,

    // Row data
    pub id: String,                    // UUID as string
    pub name: String,
    pub timestamp: i64,                // Unix timestamp (microseconds)
    pub user_id: Option<String>,
    pub session_id: Option<String>,

    // Nested structures (use Arrow structs)
    pub metadata: Option<String>,      // JSON string or use Arrow Map
    pub tags: Vec<String>,             // Array/List type

    // Metrics (numerical for aggregations)
    pub total_cost: Option<f64>,
    pub total_tokens: Option<i64>,
    pub latency_ms: Option<f64>,

    // Large blobs (store as S3 reference)
    pub input_ref: Option<String>,     // s3://bucket/path/to/input.json
    pub output_ref: Option<String>,    // s3://bucket/path/to/output.json

    // Soft delete
    pub deleted_at: Option<i64>,       // Unix timestamp
}
```

### Parquet Configuration

```rust
use parquet::file::properties::{WriterProperties, WriterVersion};
use parquet::basic::Compression;

fn create_parquet_writer_props() -> WriterProperties {
    WriterProperties::builder()
        .set_writer_version(WriterVersion::PARQUET_2_0)
        .set_compression(Compression::ZSTD)        // Best compression ratio
        .set_dictionary_enabled(true)              // Efficient for strings
        .set_statistics_enabled(true)              // Enable column statistics
        .set_max_row_group_size(1_000_000)        // 1M rows per row group
        .set_data_page_size_limit(1024 * 1024)    // 1MB pages
        .build()
}
```

**Why ZSTD?**
- Better compression than Snappy (~2-3x)
- Faster decompression than GZIP
- Industry standard for Parquet (used by Clickhouse, Snowflake)

---

## 2. Compaction Strategy

### The Small File Problem

**Without Compaction:**
```
s3://bucket/traces/project-123/2024-11-08/
├── 00:00:01_trace_abc.parquet (100KB)
├── 00:00:02_trace_def.parquet (120KB)
├── 00:00:03_trace_ghi.parquet (90KB)
└── ... (millions of tiny files)
```

**Problems:**
- S3 LIST operations become slow (max 1000 objects/call)
- High S3 request costs ($0.005 per 1000 requests)
- Poor query performance (opening millions of files)
- Metadata overhead

### Compaction Solution

#### Real-time Buffering (Before S3)

```rust
pub struct ParquetBuffer {
    buffer: Vec<Trace>,
    max_size: usize,           // Buffer up to 100K records
    max_age: Duration,          // Or 5 minutes
    target_file_size: usize,    // Target: 128MB-1GB
}

impl ParquetBuffer {
    /// Flush when buffer is full OR time limit reached
    async fn maybe_flush(&mut self) -> Result<()> {
        if self.buffer.len() >= self.max_size
           || self.buffer.age() > self.max_age {
            self.flush_to_s3().await?;
        }
        Ok(())
    }

    async fn flush_to_s3(&mut self) -> Result<String> {
        let file_path = format!(
            "traces/project={}/date={}/hour={}/{}.parquet",
            self.project_id,
            self.date,
            self.hour,
            Uuid::new_v4()
        );

        // Write to Parquet
        let mut writer = ParquetWriter::new(
            create_s3_writer(&file_path),
            Arc::new(self.schema.clone()),
            create_parquet_writer_props(),
        )?;

        for trace in &self.buffer {
            writer.write(trace)?;
        }

        writer.close()?;
        self.buffer.clear();

        Ok(file_path)
    }
}
```

#### Background Compaction (After S3)

```rust
/// Compaction job that runs hourly
pub struct CompactionJob {
    s3_client: S3Client,
    min_file_size: usize,      // 128MB
    max_files_per_job: usize,  // Compact 1000 files at a time
}

impl CompactionJob {
    /// Find small files and compact them
    async fn compact_partition(
        &self,
        project_id: &str,
        date: &str,
    ) -> Result<CompactionStats> {
        // 1. List all files in partition
        let files = self.list_small_files(project_id, date).await?;

        if files.is_empty() {
            return Ok(CompactionStats::default());
        }

        // 2. Group files to reach target size
        let file_groups = self.group_files_by_size(files, 512 * 1024 * 1024); // 512MB

        let mut stats = CompactionStats::default();

        for group in file_groups {
            // 3. Read all files in group
            let mut all_records = Vec::new();
            for file in &group {
                let records = self.read_parquet_file(file).await?;
                all_records.extend(records);
            }

            // 4. Write compacted file
            let compacted_path = format!(
                "traces/project={}/date={}/compacted_{}.parquet",
                project_id,
                date,
                Uuid::new_v4()
            );

            self.write_parquet_file(&compacted_path, &all_records).await?;

            // 5. Delete old files
            for file in &group {
                self.s3_client.delete_object(file).await?;
            }

            stats.files_compacted += group.len();
            stats.files_created += 1;
        }

        Ok(stats)
    }

    /// List files smaller than min_file_size
    async fn list_small_files(
        &self,
        project_id: &str,
        date: &str,
    ) -> Result<Vec<S3Object>> {
        let prefix = format!("traces/project={}/date={}/", project_id, date);
        let mut small_files = Vec::new();

        let mut continuation_token = None;
        loop {
            let response = self.s3_client
                .list_objects_v2()
                .bucket(&self.bucket)
                .prefix(&prefix)
                .set_continuation_token(continuation_token)
                .send()
                .await?;

            if let Some(contents) = response.contents {
                for obj in contents {
                    if obj.size < self.min_file_size as i64 {
                        small_files.push(obj);
                    }
                }
            }

            if response.next_continuation_token.is_none() {
                break;
            }
            continuation_token = response.next_continuation_token;
        }

        Ok(small_files)
    }
}
```

#### Compaction Schedule

```rust
pub enum CompactionTrigger {
    /// Run every N minutes
    Periodic(Duration),

    /// Run when file count exceeds threshold
    FileCountThreshold(usize),

    /// Run during off-peak hours
    ScheduledWindow { start: u8, end: u8 }, // Hours 0-23
}

pub struct CompactionConfig {
    /// When to trigger compaction
    pub trigger: CompactionTrigger,

    /// Minimum file size to compact (files smaller than this get compacted)
    pub min_file_size: usize, // 128MB

    /// Target file size after compaction
    pub target_file_size: usize, // 512MB-1GB

    /// Maximum files to process in one job
    pub max_files_per_job: usize, // 1000

    /// Compaction age threshold (only compact files older than N hours)
    pub min_age_hours: u64, // 1 hour (let recent data accumulate)
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            trigger: CompactionTrigger::ScheduledWindow {
                start: 2,  // 2 AM
                end: 6,    // 6 AM
            },
            min_file_size: 128 * 1024 * 1024,        // 128MB
            target_file_size: 512 * 1024 * 1024,     // 512MB
            max_files_per_job: 1000,
            min_age_hours: 1,
        }
    }
}
```

---

## 3. Soft Delete Implementation

### Schema Changes

```rust
// Add to all data models
pub struct Trace {
    // ... existing fields

    /// Soft delete timestamp (None = not deleted)
    pub deleted_at: Option<i64>,

    /// Who deleted it (for audit)
    pub deleted_by: Option<String>,

    /// Why it was deleted (GDPR, user request, TTL)
    pub deletion_reason: Option<DeletionReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeletionReason {
    UserRequested,
    GdprCompliance,
    DataRetentionPolicy,
    AdminAction,
}
```

### Database Schema

#### ClickHouse
```sql
CREATE TABLE traces (
    id String,
    name String,
    timestamp DateTime64(6),
    -- ... other fields
    deleted_at Nullable(DateTime64(6)),
    deleted_by Nullable(String),
    deletion_reason Nullable(String)
) ENGINE = MergeTree()
PARTITION BY toYYYYMMDD(timestamp)
ORDER BY (timestamp, id);

-- Index for efficient soft delete queries
CREATE INDEX idx_deleted ON traces (deleted_at) TYPE minmax;
```

#### PostgreSQL (for tenancy metadata)
```sql
CREATE TABLE projects (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    -- ... other fields
    deleted_at TIMESTAMPTZ,
    deleted_by UUID REFERENCES users(id),
    deletion_reason TEXT
);

-- Partial index for active projects (most common query)
CREATE INDEX idx_active_projects ON projects (id) WHERE deleted_at IS NULL;
```

### Soft Delete API

```rust
impl Database for ClickHouseDatabase {
    /// Soft delete a trace
    async fn delete_trace(&self, trace_id: &str, deleted_by: &str) -> Result<()> {
        let now = Utc::now().timestamp_micros();

        sqlx::query!(
            "ALTER TABLE traces UPDATE
             deleted_at = ?,
             deleted_by = ?,
             deletion_reason = ?
             WHERE id = ? AND deleted_at IS NULL",
            now,
            deleted_by,
            "UserRequested",
            trace_id
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Permanently delete (for compliance/GDPR right to be forgotten)
    async fn hard_delete_trace(&self, trace_id: &str) -> Result<()> {
        // 1. Delete from ClickHouse
        sqlx::query!("DELETE FROM traces WHERE id = ?", trace_id)
            .execute(&self.pool)
            .await?;

        // 2. Delete S3 objects
        self.delete_trace_s3_objects(trace_id).await?;

        Ok(())
    }

    /// Query with soft delete filter
    async fn get_trace(&self, trace_id: &str) -> Result<Option<Trace>> {
        let trace = sqlx::query_as!(
            Trace,
            "SELECT * FROM traces
             WHERE id = ? AND deleted_at IS NULL",
            trace_id
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(trace)
    }
}
```

### Retention Policies

```rust
pub struct RetentionPolicy {
    /// How long to keep data before soft delete
    pub soft_delete_after_days: u32,

    /// How long to keep soft-deleted data before hard delete
    pub hard_delete_after_days: u32,

    /// Exemptions (e.g., starred traces, incidents)
    pub exemptions: Vec<RetentionExemption>,
}

#[derive(Debug, Clone)]
pub enum RetentionExemption {
    /// Never delete bookmarked traces
    Bookmarked,

    /// Keep traces with errors longer
    HasErrors { keep_days: u32 },

    /// Keep high-cost traces for cost analysis
    HighCost { threshold: f64, keep_days: u32 },
}

impl RetentionPolicy {
    /// Apply retention policy (called by background job)
    pub async fn apply(&self, db: &impl Database) -> Result<RetentionStats> {
        let cutoff = Utc::now() - Duration::days(self.soft_delete_after_days as i64);

        // Find traces to soft delete
        let traces = db.find_traces_older_than(cutoff).await?;

        let mut stats = RetentionStats::default();

        for trace in traces {
            // Check exemptions
            if self.is_exempt(&trace) {
                continue;
            }

            // Soft delete
            db.delete_trace(&trace.id, "system").await?;
            stats.soft_deleted += 1;
        }

        // Find soft-deleted traces to hard delete
        let hard_delete_cutoff = Utc::now()
            - Duration::days(self.hard_delete_after_days as i64);

        let deleted_traces = db.find_deleted_traces_older_than(hard_delete_cutoff).await?;

        for trace in deleted_traces {
            db.hard_delete_trace(&trace.id).await?;
            stats.hard_deleted += 1;
        }

        Ok(stats)
    }
}
```

---

## 4. Tiered Storage Lifecycle

### Hot → Warm → Cold Transitions

```rust
pub struct StorageLifecycleManager {
    clickhouse: Arc<ClickHouseDatabase>,
    s3_client: Arc<S3Client>,
    config: LifecycleConfig,
}

pub struct LifecycleConfig {
    /// Move to S3 Standard after N days in ClickHouse
    pub warm_transition_days: u32,  // 7 days

    /// Move to S3 Glacier after N days in S3 Standard
    pub cold_transition_days: u32,  // 90 days

    /// Delete from ClickHouse after moved to S3
    pub delete_hot_after_move: bool, // true
}

impl StorageLifecycleManager {
    /// Move data from ClickHouse (hot) to S3 (warm)
    pub async fn transition_to_warm(&self, date: &str) -> Result<TransitionStats> {
        // 1. Export from ClickHouse to Parquet
        let parquet_data = self.export_clickhouse_partition(date).await?;

        // 2. Upload to S3 Standard
        let s3_path = format!("warm/traces/date={}/{}.parquet", date, Uuid::new_v4());
        self.s3_client.put_object(&s3_path, parquet_data).await?;

        // 3. Verify upload
        let uploaded = self.s3_client.head_object(&s3_path).await?;

        // 4. Delete from ClickHouse (if configured)
        if self.config.delete_hot_after_move {
            self.clickhouse.delete_partition(date).await?;
        }

        Ok(TransitionStats {
            rows_moved: 0, // TODO: track
            bytes_moved: uploaded.content_length,
        })
    }

    /// Move data from S3 Standard to S3 Glacier
    pub async fn transition_to_cold(&self, date: &str) -> Result<()> {
        // Use S3 Lifecycle Policy instead of manual transition
        // This is configured at bucket level

        // Or manual transition:
        let objects = self.list_warm_objects(date).await?;

        for obj in objects {
            self.s3_client
                .copy_object()
                .copy_source(format!("{}/{}", self.bucket, obj.key))
                .bucket(&self.bucket)
                .key(&obj.key.replace("warm/", "cold/"))
                .storage_class(StorageClass::Glacier)
                .send()
                .await?;

            // Delete from warm tier
            self.s3_client.delete_object(&obj.key).await?;
        }

        Ok(())
    }
}
```

### S3 Lifecycle Policies (Recommended Approach)

Instead of manual transitions, use S3 Lifecycle rules:

```json
{
  "Rules": [
    {
      "Id": "TransitionToGlacier",
      "Status": "Enabled",
      "Prefix": "warm/traces/",
      "Transitions": [
        {
          "Days": 90,
          "StorageClass": "GLACIER"
        }
      ]
    },
    {
      "Id": "DeleteOldColdData",
      "Status": "Enabled",
      "Prefix": "cold/traces/",
      "Expiration": {
        "Days": 2555
      }
    }
  ]
}
```

---

## 5. Partitioning Strategy

### Optimal Partition Scheme

```
s3://bucket/
├── hot/                           # ClickHouse recent data
├── warm/                          # S3 Standard (7-90 days)
│   └── traces/
│       ├── project=proj-123/
│       │   ├── date=2024-11-01/
│       │   │   ├── hour=00/
│       │   │   │   └── batch_uuid.parquet (500MB)
│       │   │   ├── hour=01/
│       │   │   └── ...
│       │   └── date=2024-11-02/
│       └── project=proj-456/
└── cold/                          # S3 Glacier (90+ days)
    └── traces/
        └── year=2024/
            └── month=01/
                └── compacted_monthly.parquet (10GB)
```

**Why this structure?**
- **Hive-style partitioning**: Compatible with Athena, Presto, Spark
- **Project isolation**: Easy to delete per-project data (GDPR)
- **Date partitioning**: Efficient for time-range queries
- **Hour granularity**: Balance between file count and file size

### Partition Pruning Benefits

```sql
-- Without partitioning: Scan all files
SELECT * FROM traces WHERE date = '2024-11-08';
-- Scans: 1,000,000 files

-- With partitioning: Only scan relevant files
SELECT * FROM traces WHERE project='proj-123' AND date='2024-11-08';
-- Scans: 24 files (one per hour)
```

---

## 6. Large Blob Handling

### When to Use S3 References

```rust
const MAX_INLINE_SIZE: usize = 64 * 1024; // 64KB

impl TraceStorage {
    async fn store_trace(&self, trace: &mut Trace) -> Result<()> {
        // Check if input/output are too large
        if let Some(input) = &trace.input {
            if input.len() > MAX_INLINE_SIZE {
                // Move to S3
                let s3_path = format!(
                    "blobs/traces/{}/input.json",
                    trace.id
                );
                self.s3_client.put_object(&s3_path, input.as_bytes()).await?;

                // Replace with reference
                trace.input = Some(format!("s3://{}/{}", self.bucket, s3_path));
                trace.input_size = Some(input.len());
            }
        }

        // Same for output
        if let Some(output) = &trace.output {
            if output.len() > MAX_INLINE_SIZE {
                let s3_path = format!("blobs/traces/{}/output.json", trace.id);
                self.s3_client.put_object(&s3_path, output.as_bytes()).await?;
                trace.output = Some(format!("s3://{}/{}", self.bucket, s3_path));
                trace.output_size = Some(output.len());
            }
        }

        // Store trace in ClickHouse
        self.clickhouse.store_trace(trace).await?;

        Ok(())
    }

    async fn get_trace(&self, trace_id: &str) -> Result<Trace> {
        let mut trace = self.clickhouse.get_trace(trace_id).await?;

        // Resolve S3 references
        if let Some(input_ref) = &trace.input {
            if input_ref.starts_with("s3://") {
                let data = self.s3_client.get_object(input_ref).await?;
                trace.input = Some(String::from_utf8(data)?);
            }
        }

        if let Some(output_ref) = &trace.output {
            if output_ref.starts_with("s3://") {
                let data = self.s3_client.get_object(output_ref).await?;
                trace.output = Some(String::from_utf8(data)?);
            }
        }

        Ok(trace)
    }
}
```

---

## 7. Implementation Checklist

### Phase 1: Core S3 Infrastructure
- [ ] Add dependencies to Cargo.toml
  - [ ] `parquet = "53"`
  - [ ] `arrow = "53"`
  - [ ] `aws-sdk-s3 = "1.0"`
  - [ ] `object_store = "0.10"` (abstraction over S3/GCS/Azure)
- [ ] Create `src/storage/s3_impl.rs`
- [ ] Create `src/storage/parquet.rs` (writer/reader utilities)
- [ ] Implement S3 client wrapper with retries

### Phase 2: Parquet Writing
- [ ] Design optimized Parquet schema
- [ ] Implement Arrow record batch builder
- [ ] Implement buffered Parquet writer
- [ ] Add compression (ZSTD)
- [ ] Add column statistics

### Phase 3: Soft Delete
- [ ] Add `deleted_at` field to all models
- [ ] Update ClickHouse schema with soft delete columns
- [ ] Update PostgreSQL schema with soft delete columns
- [ ] Implement soft delete API methods
- [ ] Implement hard delete API methods
- [ ] Update all queries to filter soft-deleted records

### Phase 4: Compaction
- [ ] Implement small file detection
- [ ] Implement compaction job
- [ ] Add compaction scheduler (cron-like)
- [ ] Add compaction metrics/monitoring
- [ ] Test compaction with production-scale data

### Phase 5: Lifecycle Management
- [ ] Implement hot → warm transition job
- [ ] Implement S3 lifecycle policies
- [ ] Implement retention policy engine
- [ ] Add exemption rules
- [ ] Test retention with various policies

### Phase 6: Monitoring & Optimization
- [ ] Add S3 cost tracking
- [ ] Add compaction metrics dashboard
- [ ] Add storage tier distribution metrics
- [ ] Optimize Parquet row group size
- [ ] Add query performance monitoring

---

## 8. Cost Optimization Summary

### Storage Costs (per GB/month)

| Tier | Storage Class | Cost | Use Case |
|------|--------------|------|----------|
| Hot | ClickHouse | $0.10 | 0-7 days (fast queries) |
| Warm | S3 Standard | $0.023 | 7-90 days (occasional queries) |
| Cold | S3 Glacier | $0.004 | 90+ days (compliance/archival) |

### Compaction Savings

**Before Compaction:**
- 1M files × 100KB = 100GB
- S3 LIST requests: 1000 calls = $0.005
- GET requests: 1M × $0.0004/1000 = $0.40/million reads

**After Compaction (1000:1 ratio):**
- 1000 files × 100MB = 100GB
- S3 LIST requests: 1 call = $0.000005
- GET requests: 1000 × $0.0004/1000 = $0.0004/million reads

**Savings: ~1000x reduction in S3 API costs**

---

## 9. Reference Architecture

```rust
// Example: Complete storage stack
pub struct HybridStorage {
    // Hot tier: ClickHouse
    clickhouse: Arc<ClickHouseDatabase>,

    // Warm/Cold tier: S3 + Parquet
    s3: Arc<S3Storage>,

    // Metadata: PostgreSQL
    postgres: Arc<PostgresDatabase>,

    // Lifecycle manager
    lifecycle: Arc<StorageLifecycleManager>,

    // Compaction engine
    compactor: Arc<CompactionJob>,
}

impl HybridStorage {
    pub async fn store_trace(&self, trace: &Trace) -> Result<()> {
        // 1. Store in hot tier (ClickHouse)
        self.clickhouse.store_trace(trace).await?;

        // 2. Store large blobs in S3 (if needed)
        if trace.needs_blob_storage() {
            self.s3.store_blobs(trace).await?;
        }

        // 3. Update metadata in PostgreSQL
        self.postgres.update_trace_metadata(trace).await?;

        Ok(())
    }

    pub async fn query_traces(&self, query: &TraceQuery) -> Result<Vec<Trace>> {
        // Route query to appropriate tier based on date range
        if query.is_hot_tier() {
            self.clickhouse.query_traces(query).await
        } else {
            self.s3.query_parquet(query).await
        }
    }
}
```

---

## Next Steps

1. **Fix compilation error** in `cloud.rs` (blocking)
2. **Implement PostgreSQL backend** for tenancy
3. **Implement S3 + Parquet storage** with compaction
4. **Add soft delete** to all models
5. **Implement lifecycle management** for tiered storage
6. **Add monitoring** for costs and performance
