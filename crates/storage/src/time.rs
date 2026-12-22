//! UTC timestamp formatting shared by the storage layer and migrations.

use chrono::{DateTime, SecondsFormat, Utc};
use pcc_core::{PccError, Result};

/// Format a UTC timestamp in the canonical storage format.
pub(crate) fn format_timestamp(value: &DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Parse a timestamp written by [`format_timestamp`].
pub(crate) fn parse_timestamp(value: &str, field: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|parsed| parsed.with_timezone(&Utc))
        .map_err(|error| PccError::Database(format!("Invalid {field} timestamp: {error}")))
}
