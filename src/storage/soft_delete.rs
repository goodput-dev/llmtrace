//! Soft delete implementation helpers
//!
//! Provides utilities for soft delete operations across all storage backends.

use crate::error::Error;
use crate::models::DeletionReason;
use chrono::{DateTime, Utc};

/// Convert DeletionReason to string for storage
pub fn deletion_reason_to_string(reason: &DeletionReason) -> String {
    match reason {
        DeletionReason::UserRequested => "USER_REQUESTED".to_string(),
        DeletionReason::GdprCompliance => "GDPR_COMPLIANCE".to_string(),
        DeletionReason::RetentionPolicy => "RETENTION_POLICY".to_string(),
        DeletionReason::AdminAction => "ADMIN_ACTION".to_string(),
        DeletionReason::ProjectDeleted => "PROJECT_DELETED".to_string(),
        DeletionReason::Other(s) => format!("OTHER:{}", s),
    }
}

/// Parse DeletionReason from string
pub fn deletion_reason_from_string(s: &str) -> Result<DeletionReason, Error> {
    match s {
        "USER_REQUESTED" => Ok(DeletionReason::UserRequested),
        "GDPR_COMPLIANCE" => Ok(DeletionReason::GdprCompliance),
        "RETENTION_POLICY" => Ok(DeletionReason::RetentionPolicy),
        "ADMIN_ACTION" => Ok(DeletionReason::AdminAction),
        "PROJECT_DELETED" => Ok(DeletionReason::ProjectDeleted),
        s if s.starts_with("OTHER:") => Ok(DeletionReason::Other(
            s.strip_prefix("OTHER:").unwrap().to_string(),
        )),
        _ => Err(Error::General(format!("Invalid deletion reason: {}", s))),
    }
}

/// Format timestamp for database storage
pub fn format_timestamp(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339()
}

/// Parse timestamp from database storage
pub fn parse_timestamp(s: &str) -> Result<DateTime<Utc>, Error> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| Error::General(format!("Failed to parse timestamp: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deletion_reason_roundtrip() {
        let reason = DeletionReason::GdprCompliance;
        let s = deletion_reason_to_string(&reason);
        let parsed = deletion_reason_from_string(&s).unwrap();
        assert!(matches!(parsed, DeletionReason::GdprCompliance));
    }

    #[test]
    fn test_deletion_reason_other() {
        let reason = DeletionReason::Other("test reason".to_string());
        let s = deletion_reason_to_string(&reason);
        assert_eq!(s, "OTHER:test reason");

        let parsed = deletion_reason_from_string(&s).unwrap();
        match parsed {
            DeletionReason::Other(msg) => assert_eq!(msg, "test reason"),
            _ => panic!("Expected Other variant"),
        }
    }

    #[test]
    fn test_timestamp_roundtrip() {
        let now = Utc::now();
        let s = format_timestamp(now);
        let parsed = parse_timestamp(&s).unwrap();

        // Allow for microsecond precision differences
        let diff = (now.timestamp_millis() - parsed.timestamp_millis()).abs();
        assert!(diff < 1);
    }
}
