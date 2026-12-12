//! Parquet utilities for efficient columnar storage
//!
//! This module provides utilities for writing and reading traces/observations
//! in Parquet format with optimal compression and partitioning.

use crate::error::Error;
use crate::models::{DeletionReason, Observation, Trace};
use arrow::array::{ArrayRef, StringArray, TimestampMicrosecondArray, UInt8Array};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use std::sync::Arc;

/// Configuration for Parquet writer
#[derive(Debug, Clone)]
pub struct ParquetConfig {
    /// Compression algorithm (ZSTD recommended)
    pub compression: Compression,
    /// Maximum row group size (rows)
    pub max_row_group_size: usize,
    /// Data page size limit (bytes)
    pub data_page_size: usize,
    /// Enable dictionary encoding
    pub dictionary_enabled: bool,
    /// Enable statistics
    pub statistics_enabled: bool,
}

impl Default for ParquetConfig {
    fn default() -> Self {
        Self {
            compression: Compression::ZSTD(parquet::basic::ZstdLevel::default()),
            max_row_group_size: 1_000_000, // 1M rows per row group
            data_page_size: 1024 * 1024,   // 1MB pages
            dictionary_enabled: true,
            statistics_enabled: true,
        }
    }
}

impl ParquetConfig {
    /// Create WriterProperties from config
    pub fn to_writer_properties(&self) -> WriterProperties {
        WriterProperties::builder()
            .set_compression(self.compression)
            .set_dictionary_enabled(self.dictionary_enabled)
            .set_statistics_enabled(if self.statistics_enabled {
                EnabledStatistics::Page
            } else {
                EnabledStatistics::None
            })
            .set_max_row_group_size(self.max_row_group_size)
            .set_data_page_size_limit(self.data_page_size)
            .set_write_batch_size(8192)
            .build()
    }
}

/// Schema for Trace Parquet files
pub fn trace_schema() -> Schema {
    Schema::new(vec![
        Field::new("id", DataType::Utf8, false),
        Field::new("name", DataType::Utf8, true),
        Field::new(
            "timestamp",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("environment", DataType::Utf8, true),
        Field::new("tags", DataType::Utf8, true), // JSON-encoded array
        Field::new("bookmarked", DataType::UInt8, true),
        Field::new("public", DataType::UInt8, true),
        Field::new("release", DataType::Utf8, true),
        Field::new("version", DataType::Utf8, true),
        Field::new("input", DataType::Utf8, true), // JSON or S3 reference
        Field::new("output", DataType::Utf8, true), // JSON or S3 reference
        Field::new("metadata", DataType::Utf8, true), // JSON
        Field::new(
            "created_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new(
            "updated_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("session_id", DataType::Utf8, true),
        Field::new("user_id", DataType::Utf8, true),
        Field::new("project_id", DataType::Utf8, true),
        // Soft delete fields
        Field::new(
            "deleted_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("deleted_by", DataType::Utf8, true),
        Field::new("deletion_reason", DataType::Utf8, true),
    ])
}

/// Schema for Observation Parquet files
pub fn observation_schema() -> Schema {
    Schema::new(vec![
        Field::new("id", DataType::Utf8, false),
        Field::new("trace_id", DataType::Utf8, true),
        Field::new("project_id", DataType::Utf8, false),
        Field::new("environment", DataType::Utf8, false),
        Field::new("observation_type", DataType::Utf8, false),
        Field::new(
            "start_time",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            false,
        ),
        Field::new(
            "end_time",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("name", DataType::Utf8, true),
        Field::new("metadata", DataType::Utf8, true),
        Field::new("parent_observation_id", DataType::Utf8, true),
        Field::new("level", DataType::Utf8, false),
        Field::new("status_message", DataType::Utf8, true),
        Field::new("version", DataType::Utf8, true),
        Field::new(
            "created_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            false,
        ),
        Field::new(
            "updated_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            false,
        ),
        Field::new("model", DataType::Utf8, true),
        Field::new("internal_model_id", DataType::Utf8, true),
        Field::new("model_parameters", DataType::Utf8, true),
        Field::new("input", DataType::Utf8, true),
        Field::new("output", DataType::Utf8, true),
        Field::new(
            "completion_start_time",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("prompt_id", DataType::Utf8, true),
        Field::new("prompt_name", DataType::Utf8, true),
        Field::new("prompt_version", DataType::Int64, true),
        Field::new("latency", DataType::Float64, true),
        Field::new("time_to_first_token", DataType::Float64, true),
        Field::new("usage_details", DataType::Utf8, true),
        Field::new("cost_details", DataType::Utf8, true),
        Field::new("provided_cost_details", DataType::Utf8, true),
        Field::new("input_cost", DataType::Float64, true),
        Field::new("output_cost", DataType::Float64, true),
        Field::new("total_cost", DataType::Float64, true),
        Field::new("input_usage", DataType::Int64, false),
        Field::new("output_usage", DataType::Int64, false),
        Field::new("total_usage", DataType::Int64, false),
        // Soft delete fields
        Field::new(
            "deleted_at",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            true,
        ),
        Field::new("deleted_by", DataType::Utf8, true),
        Field::new("deletion_reason", DataType::Utf8, true),
    ])
}

/// Convert traces to Arrow RecordBatch
pub fn traces_to_record_batch(traces: &[Trace]) -> Result<RecordBatch, Error> {
    let schema = Arc::new(trace_schema());

    // Build arrays for each column
    let ids: ArrayRef = Arc::new(StringArray::from(
        traces.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
    ));

    let names: ArrayRef = Arc::new(StringArray::from(
        traces.iter().map(|t| t.name.as_deref()).collect::<Vec<_>>(),
    ));

    let timestamps: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        traces
            .iter()
            .map(|t| t.timestamp.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let environments: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.environment.as_deref())
            .collect::<Vec<_>>(),
    ));

    let tags: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| {
                t.tags
                    .as_ref()
                    .and_then(|tags| serde_json::to_string(tags).ok())
            })
            .collect::<Vec<_>>(),
    ));

    let bookmarked: ArrayRef = Arc::new(UInt8Array::from(
        traces
            .iter()
            .map(|t| t.bookmarked.map(|b| if b { 1u8 } else { 0u8 }))
            .collect::<Vec<_>>(),
    ));

    let public: ArrayRef = Arc::new(UInt8Array::from(
        traces
            .iter()
            .map(|t| t.public.map(|p| if p { 1u8 } else { 0u8 }))
            .collect::<Vec<_>>(),
    ));

    let release: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.release.as_deref())
            .collect::<Vec<_>>(),
    ));

    let version: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.version.as_deref())
            .collect::<Vec<_>>(),
    ));

    let input: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.input.as_ref().and_then(|v| serde_json::to_string(v).ok()))
            .collect::<Vec<_>>(),
    ));

    let output: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| {
                t.output
                    .as_ref()
                    .and_then(|v| serde_json::to_string(v).ok())
            })
            .collect::<Vec<_>>(),
    ));

    let metadata: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| {
                t.metadata
                    .as_ref()
                    .and_then(|m| serde_json::to_string(m).ok())
            })
            .collect::<Vec<_>>(),
    ));

    let created_at: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        traces
            .iter()
            .map(|t| t.created_at.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let updated_at: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        traces
            .iter()
            .map(|t| t.updated_at.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let session_id: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.session_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let user_id: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.user_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let project_id: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.project_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    // Soft delete fields
    let deleted_at: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        traces
            .iter()
            .map(|t| t.deleted_at.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let deleted_by: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.deleted_by.as_deref())
            .collect::<Vec<_>>(),
    ));

    let deletion_reason: ArrayRef = Arc::new(StringArray::from(
        traces
            .iter()
            .map(|t| t.deletion_reason.as_ref().map(deletion_reason_to_string))
            .collect::<Vec<_>>(),
    ));

    RecordBatch::try_new(
        schema,
        vec![
            ids,
            names,
            timestamps,
            environments,
            tags,
            bookmarked,
            public,
            release,
            version,
            input,
            output,
            metadata,
            created_at,
            updated_at,
            session_id,
            user_id,
            project_id,
            deleted_at,
            deleted_by,
            deletion_reason,
        ],
    )
    .map_err(|e| Error::General(format!("Failed to create RecordBatch: {}", e)))
}

/// Helper to convert DeletionReason to string
fn deletion_reason_to_string(reason: &DeletionReason) -> String {
    match reason {
        DeletionReason::UserRequested => "USER_REQUESTED".to_string(),
        DeletionReason::GdprCompliance => "GDPR_COMPLIANCE".to_string(),
        DeletionReason::RetentionPolicy => "RETENTION_POLICY".to_string(),
        DeletionReason::AdminAction => "ADMIN_ACTION".to_string(),
        DeletionReason::ProjectDeleted => "PROJECT_DELETED".to_string(),
        DeletionReason::Other(s) => format!("OTHER:{}", s),
    }
}

/// Convert observations to Arrow RecordBatch
pub fn observations_to_record_batch(observations: &[Observation]) -> Result<RecordBatch, Error> {
    let schema = Arc::new(observation_schema());

    let ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.id.as_str())
            .collect::<Vec<_>>(),
    ));

    let trace_ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.trace_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let project_ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.project_id.as_str())
            .collect::<Vec<_>>(),
    ));

    let environments: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.environment.as_str())
            .collect::<Vec<_>>(),
    ));

    let observation_types: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.observation_type.to_string())
            .collect::<Vec<_>>(),
    ));

    let start_times: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.start_time.timestamp_micros())
            .collect::<Vec<_>>(),
    ));

    let end_times: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.end_time.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let names: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.name.as_deref())
            .collect::<Vec<_>>(),
    ));

    let metadata: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                if o.metadata.is_empty() {
                    None
                } else {
                    serde_json::to_string(&o.metadata).ok()
                }
            })
            .collect::<Vec<_>>(),
    ));

    let parent_ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.parent_observation_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let levels: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| format!("{:?}", o.level))
            .collect::<Vec<_>>(),
    ));

    let status_messages: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.status_message.as_deref())
            .collect::<Vec<_>>(),
    ));

    let versions: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.version.as_deref())
            .collect::<Vec<_>>(),
    ));

    let created_ats: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.created_at.timestamp_micros())
            .collect::<Vec<_>>(),
    ));

    let updated_ats: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.updated_at.timestamp_micros())
            .collect::<Vec<_>>(),
    ));

    let models: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.model.as_deref())
            .collect::<Vec<_>>(),
    ));

    let internal_model_ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.internal_model_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let model_parameters: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                o.model_parameters
                    .as_ref()
                    .and_then(|v| serde_json::to_string(v).ok())
            })
            .collect::<Vec<_>>(),
    ));

    let inputs: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.input.as_ref().and_then(|v| serde_json::to_string(v).ok()))
            .collect::<Vec<_>>(),
    ));

    let outputs: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                o.output
                    .as_ref()
                    .and_then(|v| serde_json::to_string(v).ok())
            })
            .collect::<Vec<_>>(),
    ));

    let completion_start_times: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.completion_start_time.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let prompt_ids: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.prompt_id.as_deref())
            .collect::<Vec<_>>(),
    ));

    let prompt_names: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.prompt_name.as_deref())
            .collect::<Vec<_>>(),
    ));

    let prompt_versions: ArrayRef = Arc::new(arrow::array::Int64Array::from(
        observations
            .iter()
            .map(|o| o.prompt_version.map(|v| v as i64))
            .collect::<Vec<_>>(),
    ));

    let latencies: ArrayRef = Arc::new(arrow::array::Float64Array::from(
        observations.iter().map(|o| o.latency).collect::<Vec<_>>(),
    ));

    let time_to_first_tokens: ArrayRef = Arc::new(arrow::array::Float64Array::from(
        observations
            .iter()
            .map(|o| o.time_to_first_token)
            .collect::<Vec<_>>(),
    ));

    let usage_details: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                if o.usage_details.is_empty() {
                    None
                } else {
                    serde_json::to_string(&o.usage_details).ok()
                }
            })
            .collect::<Vec<_>>(),
    ));

    let cost_details: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                if o.cost_details.is_empty() {
                    None
                } else {
                    serde_json::to_string(&o.cost_details).ok()
                }
            })
            .collect::<Vec<_>>(),
    ));

    let provided_cost_details: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| {
                if o.provided_cost_details.is_empty() {
                    None
                } else {
                    serde_json::to_string(&o.provided_cost_details).ok()
                }
            })
            .collect::<Vec<_>>(),
    ));

    let input_costs: ArrayRef = Arc::new(arrow::array::Float64Array::from(
        observations
            .iter()
            .map(|o| o.input_cost)
            .collect::<Vec<_>>(),
    ));

    let output_costs: ArrayRef = Arc::new(arrow::array::Float64Array::from(
        observations
            .iter()
            .map(|o| o.output_cost)
            .collect::<Vec<_>>(),
    ));

    let total_costs: ArrayRef = Arc::new(arrow::array::Float64Array::from(
        observations
            .iter()
            .map(|o| o.total_cost)
            .collect::<Vec<_>>(),
    ));

    let input_usages: ArrayRef = Arc::new(arrow::array::Int64Array::from(
        observations
            .iter()
            .map(|o| o.input_usage)
            .collect::<Vec<_>>(),
    ));

    let output_usages: ArrayRef = Arc::new(arrow::array::Int64Array::from(
        observations
            .iter()
            .map(|o| o.output_usage)
            .collect::<Vec<_>>(),
    ));

    let total_usages: ArrayRef = Arc::new(arrow::array::Int64Array::from(
        observations
            .iter()
            .map(|o| o.total_usage)
            .collect::<Vec<_>>(),
    ));

    let deleted_ats: ArrayRef = Arc::new(TimestampMicrosecondArray::from(
        observations
            .iter()
            .map(|o| o.deleted_at.map(|dt| dt.timestamp_micros()))
            .collect::<Vec<_>>(),
    ));

    let deleted_bys: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.deleted_by.as_deref())
            .collect::<Vec<_>>(),
    ));

    let deletion_reasons: ArrayRef = Arc::new(StringArray::from(
        observations
            .iter()
            .map(|o| o.deletion_reason.as_ref().map(deletion_reason_to_string))
            .collect::<Vec<_>>(),
    ));

    RecordBatch::try_new(
        schema,
        vec![
            ids,
            trace_ids,
            project_ids,
            environments,
            observation_types,
            start_times,
            end_times,
            names,
            metadata,
            parent_ids,
            levels,
            status_messages,
            versions,
            created_ats,
            updated_ats,
            models,
            internal_model_ids,
            model_parameters,
            inputs,
            outputs,
            completion_start_times,
            prompt_ids,
            prompt_names,
            prompt_versions,
            latencies,
            time_to_first_tokens,
            usage_details,
            cost_details,
            provided_cost_details,
            input_costs,
            output_costs,
            total_costs,
            input_usages,
            output_usages,
            total_usages,
            deleted_ats,
            deleted_bys,
            deletion_reasons,
        ],
    )
    .map_err(|e| Error::General(format!("Failed to create observation RecordBatch: {}", e)))
}

/// Parquet writer for observations
pub struct ParquetObservationWriter<W: std::io::Write + Send> {
    writer: ArrowWriter<W>,
    buffer: Vec<Observation>,
    buffer_size: usize,
}

impl<W: std::io::Write + Send> ParquetObservationWriter<W> {
    /// Create a new observation Parquet writer
    pub fn new(writer: W, config: ParquetConfig, buffer_size: usize) -> Result<Self, Error> {
        let schema = Arc::new(observation_schema());
        let props = config.to_writer_properties();
        let arrow_writer = ArrowWriter::try_new(writer, schema, Some(props))
            .map_err(|e| Error::General(format!("Failed to create ArrowWriter: {}", e)))?;

        Ok(Self {
            writer: arrow_writer,
            buffer: Vec::with_capacity(buffer_size),
            buffer_size,
        })
    }

    /// Add an observation to the buffer
    pub fn write(&mut self, observation: Observation) -> Result<(), Error> {
        self.buffer.push(observation);

        if self.buffer.len() >= self.buffer_size {
            self.flush()?;
        }

        Ok(())
    }

    /// Flush buffered observations to Parquet
    pub fn flush(&mut self) -> Result<(), Error> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        let batch = observations_to_record_batch(&self.buffer)?;
        self.writer
            .write(&batch)
            .map_err(|e| Error::General(format!("Failed to write observation batch: {}", e)))?;

        self.buffer.clear();
        Ok(())
    }

    /// Close the writer (flushes remaining data)
    pub fn close(mut self) -> Result<(), Error> {
        self.flush()?;
        self.writer
            .close()
            .map_err(|e| Error::General(format!("Failed to close observation writer: {}", e)))?;
        Ok(())
    }
}

/// Parquet writer for buffered writing
pub struct ParquetTraceWriter<W: std::io::Write + Send> {
    writer: ArrowWriter<W>,
    buffer: Vec<Trace>,
    buffer_size: usize,
}

impl<W: std::io::Write + Send> ParquetTraceWriter<W> {
    /// Create a new Parquet writer
    pub fn new(writer: W, config: ParquetConfig, buffer_size: usize) -> Result<Self, Error> {
        let schema = Arc::new(trace_schema());
        let props = config.to_writer_properties();
        let arrow_writer = ArrowWriter::try_new(writer, schema, Some(props))
            .map_err(|e| Error::General(format!("Failed to create ArrowWriter: {}", e)))?;

        Ok(Self {
            writer: arrow_writer,
            buffer: Vec::with_capacity(buffer_size),
            buffer_size,
        })
    }

    /// Add a trace to the buffer
    pub fn write(&mut self, trace: Trace) -> Result<(), Error> {
        self.buffer.push(trace);

        // Flush if buffer is full
        if self.buffer.len() >= self.buffer_size {
            self.flush()?;
        }

        Ok(())
    }

    /// Flush buffered traces to Parquet
    pub fn flush(&mut self) -> Result<(), Error> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        let batch = traces_to_record_batch(&self.buffer)?;
        self.writer
            .write(&batch)
            .map_err(|e| Error::General(format!("Failed to write batch: {}", e)))?;

        self.buffer.clear();
        Ok(())
    }

    /// Close the writer (flushes remaining data)
    pub fn close(mut self) -> Result<(), Error> {
        self.flush()?;
        self.writer
            .close()
            .map_err(|e| Error::General(format!("Failed to close writer: {}", e)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parquet_config_default() {
        let config = ParquetConfig::default();
        assert_eq!(config.max_row_group_size, 1_000_000);
        assert!(config.dictionary_enabled);
        assert!(config.statistics_enabled);
    }

    #[test]
    fn test_trace_schema() {
        let schema = trace_schema();
        assert_eq!(schema.fields().len(), 20); // Including soft delete fields
        assert_eq!(schema.field(0).name(), "id");
        assert_eq!(schema.field(17).name(), "deleted_at");
    }

    #[test]
    fn test_observation_schema() {
        let schema = observation_schema();
        assert!(schema.fields().len() > 30);
        assert_eq!(schema.field(0).name(), "id");
    }

    #[test]
    fn test_deletion_reason_to_string() {
        assert_eq!(
            deletion_reason_to_string(&DeletionReason::GdprCompliance),
            "GDPR_COMPLIANCE"
        );
        assert_eq!(
            deletion_reason_to_string(&DeletionReason::Other("test".to_string())),
            "OTHER:test"
        );
    }
}
