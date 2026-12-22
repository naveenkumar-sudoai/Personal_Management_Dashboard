//! Shared error type for all Personal Command Center crates.
//!
//! Errors are deliberately human-readable. Crates add context at the boundary where
//! an operation fails, and the UI may display the message without losing the
//! underlying cause in development logs.

use thiserror::Error;

/// Result alias used throughout the workspace.
pub type Result<T> = std::result::Result<T, PccError>;

/// Errors surfaced across the application.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PccError {
    /// A configuration file could not be read, parsed or written.
    #[error("Configuration error: {0}")]
    Config(String),
    /// SQLite rejected an operation or returned malformed data.
    #[error("Database error: {0}")]
    Database(String),
    /// User-supplied data failed validation.
    #[error("{0}")]
    Validation(String),
    /// A requested record does not exist.
    #[error("Not found: {0}")]
    NotFound(String),
    /// An operation conflicts with existing data or an in-progress action.
    #[error("{0}")]
    Conflict(String),
    /// A filesystem operation failed.
    #[error("File system error: {0}")]
    Io(String),
    /// An optional integration failed.
    #[error("Integration error: {0}")]
    Integration(String),
    /// An invariant was violated. This should be treated as a bug.
    #[error("Internal error: {0}")]
    Internal(String),
}

impl PccError {
    /// Construct a configuration error.
    pub fn config(message: impl Into<String>) -> Self {
        Self::Config(message.into())
    }

    /// Construct a validation error.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }

    /// Construct a not-found error.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    /// Construct a conflict error.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(message.into())
    }

    /// Construct a file system error from an operation and path.
    pub fn io(action: &str, path: impl std::fmt::Display, source: impl std::fmt::Display) -> Self {
        Self::Io(format!("{action} {}: {source}", path))
    }

    /// Construct an integration error.
    pub fn integration(message: impl Into<String>) -> Self {
        Self::Integration(message.into())
    }

    /// Construct an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    /// Whether this is an expected user-input problem rather than a system fault.
    pub fn is_validation(&self) -> bool {
        matches!(self, Self::Validation(_))
    }
}
