# LLMTrace Retention Policy Guide

> **Complete guide to data lifecycle management, soft delete, and retention policies**

## Table of Contents

1. [Overview](#overview)
2. [Soft Delete vs Hard Delete](#soft-delete-vs-hard-delete)
3. [Retention Policies](#retention-policies)
4. [Exemptions](#exemptions)
5. [Configuration](#configuration)
6. [Monitoring](#monitoring)
7. [Best Practices](#best-practices)
8. [Examples](#examples)

---

## Overview

LLMTrace provides automatic data lifecycle management through **retention policies** that balance:
- **Cost optimization** - Remove old/unnecessary data
- **Compliance** - Meet GDPR and data retention requirements
- **Operational intelligence** - Keep valuable traces for analysis

### Key Features

✅ **Soft Delete** - Mark data as deleted without removing it
✅ **Hard Delete** - Permanently remove soft-deleted data
✅ **Exemptions** - Keep important traces longer
✅ **Automated Execution** - Set and forget retention jobs
✅ **Monitoring** - Track what's being deleted

---

## Soft Delete vs Hard Delete

### Soft Delete

**Soft delete** marks traces/observations as deleted without removing them from the database.

**Benefits:**
- **Recoverable** - Can restore accidentally deleted data
- **Audit trail** - Track what was deleted, when, and by whom
- **Compliance** - Meet "right to be forgotten" while maintaining logs

**Fields added:**
```rust
deleted_at: Option<DateTime<Utc>>      // When deleted
deleted_by: Option<String>              // Who/what deleted it
deletion_reason: Option<DeletionReason> // Why it was deleted
```

**Deletion Reasons:**
- `UserRequested` - Manual deletion by user
- `RetentionPolicy` - Automatic policy-based deletion
- `GdprCompliance` - GDPR right-to-be-forgotten request
- `AdminAction` - Administrative cleanup

### Hard Delete

**Hard delete** permanently removes soft-deleted data from the database.

**Characteristics:**
- **Irreversible** - Data cannot be recovered
- **Frees storage** - Reduces database size and costs
- **Only deletes soft-deleted data** - Prevents accidental data loss

---

## Retention Policies

Retention policies automatically manage data lifecycle based on age and characteristics.

### Policy Structure

```rust
pub struct RetentionPolicy {
    /// How many days to keep data before soft delete
    pub soft_delete_after_days: Option<u32>,

    /// How many days to keep soft-deleted data before hard delete
    pub hard_delete_after_days: u32,

    /// Exemptions from retention policy
    pub exemptions: Vec<RetentionExemption>,

    /// Whether retention is enabled
    pub enabled: bool,
}
```

### Default Policy

```rust
RetentionPolicy {
    soft_delete_after_days: Some(90),  // Soft delete after 90 days
    hard_delete_after_days: 30,        // Hard delete 30 days after soft delete
    exemptions: vec![RetentionExemption::Bookmarked],
    enabled: true,
}
```

**Timeline:**
```
Day 0: Trace created
Day 90: Soft deleted (if not exempted)
Day 120: Hard deleted permanently
```

---

## Exemptions

Exemptions allow you to keep certain traces longer than the default retention period.

### Available Exemptions

#### 1. Bookmarked Traces
```rust
RetentionExemption::Bookmarked
```
**Never delete bookmarked traces** - Perfect for golden test cases, important examples, or reference traces.

#### 2. Error Traces
```rust
RetentionExemption::HasErrors {
    keep_days: 180  // Keep error traces for 6 months
}
```
**Keep traces with errors longer** - Useful for debugging recurring issues.

#### 3. High-Cost Traces
```rust
RetentionExemption::HighCost {
    threshold: 100.0,  // $100 USD
    keep_days: 180     // Keep for 6 months
}
```
**Keep expensive traces for cost analysis** - Identify cost optimization opportunities.

#### 4. Production Environment
```rust
RetentionExemption::Environment {
    environment: "production".to_string(),
    keep_days: 365  // Keep production traces for 1 year
}
```
**Keep production data longer** - Meet compliance requirements.

#### 5. Specific Projects
```rust
RetentionExemption::Project {
    project_id: "critical-app".to_string(),
    keep_days: 730  // Keep for 2 years
}
```
**Per-project retention** - Different policies for different applications.

### Combining Exemptions

Exemptions can be combined. A trace matching **any** exemption will be kept longer.

```rust
RetentionPolicy {
    soft_delete_after_days: Some(30),  // Default: 30 days
    hard_delete_after_days: 90,
    exemptions: vec![
        RetentionExemption::Bookmarked,
        RetentionExemption::HasErrors { keep_days: 180 },
        RetentionExemption::HighCost { threshold: 50.0, keep_days: 180 },
        RetentionExemption::Environment {
            environment: "production".to_string(),
            keep_days: 365,
        },
    ],
    enabled: true,
}
```

---

## Configuration

### Creating a Policy

```rust
use llmtrace_core::storage::retention::{RetentionPolicy, RetentionExemption};

let policy = RetentionPolicy {
    // Soft delete non-critical traces after 60 days
    soft_delete_after_days: Some(60),

    // Hard delete 90 days after soft delete
    hard_delete_after_days: 90,

    // Keep important traces
    exemptions: vec![
        RetentionExemption::Bookmarked,
        RetentionExemption::HasErrors { keep_days: 180 },
        RetentionExemption::HighCost { threshold: 100.0, keep_days: 180 },
    ],

    enabled: true,
};
```

### Applying a Policy

```rust
use llmtrace_core::storage::retention::RetentionExecutor;
use std::sync::Arc;

// Create executor
let executor = RetentionExecutor::new(db.clone(), policy);

// Apply policy (run this periodically)
let stats = executor.apply().await?;

// Log results
println!("{}", stats.summary());
// Output: "Retention: 150 traces soft-deleted, 42 hard-deleted, 8 exempted,
//          320 observations soft-deleted, 95 hard-deleted (607 total ops) in 245ms"
```

### Scheduling Retention Jobs

#### Option 1: Cron Job (Recommended for Cloud Mode)

```bash
# Run retention daily at 2 AM
0 2 * * * /usr/bin/llmtrace-retention-job
```

#### Option 2: Background Task

```rust
use tokio::time::{interval, Duration};

let mut retention_interval = interval(Duration::from_secs(86400)); // 24 hours

loop {
    retention_interval.tick().await;

    let stats = executor.apply().await?;
    log::info!("Retention job completed: {}", stats.summary());

    // Alert if errors occurred
    if !stats.is_successful() {
        log::error!("Retention job had errors: {:?}", stats.errors);
    }
}
```

---

## Monitoring

### Retention Statistics

```rust
pub struct RetentionStats {
    pub traces_soft_deleted: u64,
    pub observations_soft_deleted: u64,
    pub traces_hard_deleted: u64,
    pub observations_hard_deleted: u64,
    pub traces_exempted: u64,
    pub bytes_freed: u64,
    pub execution_time_ms: u64,
    pub executed_at: DateTime<Utc>,
    pub errors: Vec<String>,
}
```

### Methods

```rust
// Get total deletions
let total = stats.total_deletions();

// Check success
if stats.is_successful() {
    println!("✓ Retention job succeeded");
}

// Get summary for logging
println!("{}", stats.summary());
```

### Metrics to Track

**Operational Metrics:**
- Execution time (should be < 1 minute for most workloads)
- Error rate (should be 0%)
- Total deletions per run

**Business Metrics:**
- Bytes freed (cost savings)
- Exemption rate (% of traces kept longer)
- Soft delete → hard delete conversion rate

### Alerting

```rust
// Alert if retention takes too long
if stats.execution_time_ms > 300_000 { // 5 minutes
    alert("Retention job slow", &stats);
}

// Alert if too many errors
if !stats.is_successful() {
    alert("Retention job failed", &stats);
}

// Alert if deletion rate is unusually high
let deletion_rate = stats.total_deletions() as f64 / total_traces as f64;
if deletion_rate > 0.5 { // More than 50%
    alert("High deletion rate", &stats);
}
```

---

## Best Practices

### 1. Start Conservative

Begin with longer retention periods and adjust based on actual needs:

```rust
RetentionPolicy {
    soft_delete_after_days: Some(180), // 6 months
    hard_delete_after_days: 90,         // 3 months grace period
    exemptions: vec![RetentionExemption::Bookmarked],
    enabled: true,
}
```

### 2. Use Bookmarks for Important Traces

Mark golden test cases and important reference traces as bookmarked:

```rust
db.update_trace_metadata(
    trace_id,
    serde_json::json!({"bookmarked": true}),
).await?;
```

### 3. Monitor Before Enabling

Run retention in **dry-run mode** first to see what would be deleted:

```rust
let policy = RetentionPolicy {
    enabled: false,  // Dry run
    ..policy
};

let stats = executor.apply().await?;
println!("Would delete {} traces", stats.traces_soft_deleted);
```

### 4. Different Policies for Different Environments

```rust
let dev_policy = RetentionPolicy {
    soft_delete_after_days: Some(7),  // 1 week for dev
    ..Default::default()
};

let prod_policy = RetentionPolicy {
    soft_delete_after_days: Some(365), // 1 year for production
    ..Default::default()
};
```

### 5. Regular Audits

Periodically review retention stats to ensure policies are working as expected:

```bash
# Weekly retention report
0 9 * * 1 /usr/bin/llmtrace-retention-report
```

---

## Examples

### Example 1: Basic Setup

**Use case:** Simple retention for a side project

```rust
use llmtrace_core::storage::retention::{RetentionPolicy, RetentionExemption};

let policy = RetentionPolicy {
    soft_delete_after_days: Some(30),
    hard_delete_after_days: 7,
    exemptions: vec![RetentionExemption::Bookmarked],
    enabled: true,
};
```

**Timeline:**
- Day 0-30: All traces active
- Day 30: Soft delete (except bookmarked)
- Day 37: Hard delete

### Example 2: Production SaaS

**Use case:** Multi-tenant production application with compliance requirements

```rust
let policy = RetentionPolicy {
    soft_delete_after_days: Some(90),
    hard_delete_after_days: 30,
    exemptions: vec![
        // Keep all bookmarked traces
        RetentionExemption::Bookmarked,

        // Keep errors for 6 months for debugging
        RetentionExemption::HasErrors { keep_days: 180 },

        // Keep high-cost traces for cost analysis
        RetentionExemption::HighCost {
            threshold: 50.0,
            keep_days: 180,
        },

        // Keep production traces for 1 year for compliance
        RetentionExemption::Environment {
            environment: "production".to_string(),
            keep_days: 365,
        },

        // Keep enterprise customer traces for 2 years
        RetentionExemption::Project {
            project_id: "enterprise-customer-1".to_string(),
            keep_days: 730,
        },
    ],
    enabled: true,
};
```

### Example 3: Cost-Optimized

**Use case:** Minimize storage costs while keeping valuable data

```rust
let policy = RetentionPolicy {
    // Aggressive soft delete
    soft_delete_after_days: Some(7),

    // Quick hard delete
    hard_delete_after_days: 7,

    exemptions: vec![
        // Always keep bookmarked golden tests
        RetentionExemption::Bookmarked,

        // Keep high-cost traces for optimization (top 1%)
        RetentionExemption::HighCost {
            threshold: 10.0,
            keep_days: 90,
        },

        // Keep errors for 30 days (short debugging window)
        RetentionExemption::HasErrors { keep_days: 30 },
    ],
    enabled: true,
};
```

### Example 4: GDPR Compliance

**Use case:** European SaaS with strict data retention limits

```rust
let policy = RetentionPolicy {
    // GDPR recommends deleting personal data when no longer needed
    soft_delete_after_days: Some(30),

    // Hard delete after grace period
    hard_delete_after_days: 14,

    exemptions: vec![
        // Only keep explicitly bookmarked data
        RetentionExemption::Bookmarked,

        // Keep production errors for minimal debugging window
        RetentionExemption::HasErrors { keep_days: 60 },
    ],
    enabled: true,
};
```

**Plus manual GDPR deletion:**

```rust
// Handle GDPR "right to be forgotten" request
async fn gdpr_delete_user_data(db: &Database, user_id: &str) -> Result<()> {
    // Find all traces for user
    let traces = db.search_traces(
        None, None, None, None, None,
        Some(user_id.to_string()),
        None, None, None, None,
    ).await?;

    // Soft delete with GDPR reason
    for trace in traces {
        db.soft_delete_trace(
            &trace.id,
            "gdpr-request",
            DeletionReason::GdprCompliance,
        ).await?;
    }

    // Optionally hard delete immediately
    for trace in traces {
        db.hard_delete_trace(&trace.id).await?;
    }

    Ok(())
}
```

---

## API Reference

### Soft Delete

```rust
// Soft delete a trace
db.soft_delete_trace(
    trace_id: &str,
    deleted_by: &str,
    reason: DeletionReason,
).await?;

// Soft delete an observation
db.soft_delete_observation(
    observation_id: &str,
    deleted_by: &str,
    reason: DeletionReason,
).await?;
```

### Hard Delete

```rust
// Hard delete a trace (must be soft deleted first)
db.hard_delete_trace(trace_id: &str).await?;

// Hard delete an observation
db.hard_delete_observation(observation_id: &str).await?;
```

### Restore

```rust
// Restore a soft-deleted trace
db.restore_trace(trace_id: &str).await?;

// Restore a soft-deleted observation
db.restore_observation(observation_id: &str).await?;
```

### Query Deleted

```rust
// Get soft-deleted traces before a cutoff date
let deleted_traces = db.get_deleted_traces(
    deleted_before: DateTime<Utc>,
    limit: Option<i64>,
).await?;

// Get soft-deleted observations
let deleted_obs = db.get_deleted_observations(
    deleted_before: DateTime<Utc>,
    limit: Option<i64>,
).await?;
```

---

## Troubleshooting

### Issue: Retention job is slow

**Symptoms:** `execution_time_ms` > 60000 (1 minute)

**Solutions:**
1. Add database indexes on `deleted_at` and `timestamp` columns
2. Run retention during off-peak hours
3. Reduce batch size if processing millions of traces
4. Consider partitioning by date

### Issue: Too much data being deleted

**Symptoms:** `deletion_rate` > 50%

**Solutions:**
1. Increase `soft_delete_after_days`
2. Add more exemptions
3. Review trace tagging/bookmarking practices
4. Check if timestamps are correct

### Issue: Not enough data being deleted

**Symptoms:** Database size still growing

**Solutions:**
1. Verify retention is enabled: `policy.enabled = true`
2. Check exemptions aren't too broad
3. Verify retention job is running (check `executed_at`)
4. Confirm hard deletes are running

### Issue: Accidental deletion

**Symptoms:** Important trace was soft deleted

**Solution:** Restore it!

```rust
db.restore_trace(trace_id).await?;
```

**Prevention:**
- Bookmark important traces
- Use conservative retention periods initially
- Test policies in staging first

---

## Migration Guide

### Migrating Existing Deployment

1. **Add soft delete columns** (if using raw SQL):

```sql
-- DuckDB
ALTER TABLE traces ADD COLUMN deleted_at TIMESTAMP;
ALTER TABLE traces ADD COLUMN deleted_by VARCHAR;
ALTER TABLE traces ADD COLUMN deletion_reason VARCHAR;

-- ClickHouse
ALTER TABLE traces ADD COLUMN deleted_at String DEFAULT '';
ALTER TABLE traces ADD COLUMN deleted_by String DEFAULT '';
ALTER TABLE traces ADD COLUMN deletion_reason String DEFAULT '';
```

2. **Enable retention gradually**:

```rust
// Week 1: Dry run
let policy = RetentionPolicy { enabled: false, ..policy };

// Week 2: Soft delete only (no hard delete yet)
let policy = RetentionPolicy {
    enabled: true,
    soft_delete_after_days: Some(90),
    hard_delete_after_days: 9999, // Very long grace period
    ..policy
};

// Week 3: Full retention
let policy = RetentionPolicy {
    enabled: true,
    soft_delete_after_days: Some(90),
    hard_delete_after_days: 30,
    ..policy
};
```

3. **Monitor closely** during first month:

```rust
// Daily retention reports
let stats = executor.apply().await?;
log::info!("Retention: {}", stats.summary());

// Alert if unexpected
if stats.total_deletions() > expected_threshold {
    alert("Retention deleting more than expected");
}
```

---

## FAQ

**Q: Can I recover hard-deleted data?**
A: No, hard delete is permanent. Only soft-deleted data can be restored.

**Q: What happens if I soft delete twice?**
A: The operation is idempotent - no error, trace remains soft deleted.

**Q: Can I hard delete without soft delete first?**
A: Technically yes, but best practice is to soft delete first for safety.

**Q: How do I disable retention temporarily?**
A: Set `policy.enabled = false`

**Q: What's the performance impact?**
A: Minimal. Soft delete is just an UPDATE. Hard delete only affects already-deleted data.

**Q: Do retention policies apply to all databases?**
A: Yes - DuckDB, ClickHouse, and future databases all support retention.

---

## Additional Resources

- [Soft Delete Implementation](../src/storage/soft_delete.rs)
- [Retention Policy Code](../src/storage/retention.rs)
- [Database Traits](../src/storage/traits.rs)
- [Test Examples](../tests/soft_delete_test.rs)

---

**Last Updated:** 2025-11-13
**Version:** 1.0.0
**Maintainer:** LLMTrace Team
