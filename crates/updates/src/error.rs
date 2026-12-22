//! Errors for release checks, verified downloads and installation.

use std::io;

use thiserror::Error;

/// Result alias for updater operations.
pub type Result<T> = std::result::Result<T, UpdateError>;

/// Errors that are surfaced to the user or recorded in tests.
#[derive(Debug, Error)]
pub enum UpdateError {
    /// The configured repository is not a supported GitHub URL.
    #[error("Unsupported update source: {0}")]
    UnsupportedSource(String),
    /// This build/platform does not support automatic installation.
    #[error("Automatic updates are not supported on this platform.")]
    UnsupportedPlatform,
    /// Network failure or non-success HTTP status.
    #[error("Update server request failed: {0}")]
    Network(String),
    /// The GitHub API returned an HTTP status error.
    #[error("GitHub returned HTTP {status}: {detail}")]
    Http {
        /// HTTP status code.
        status: u16,
        /// Short server/error detail.
        detail: String,
    },
    /// JSON or release metadata could not be parsed.
    #[error("Invalid release metadata: {0}")]
    InvalidRelease(String),
    /// The release is missing a required asset.
    #[error("The release is missing the required asset: {0}")]
    MissingAsset(String),
    /// The release does not contain a package that can be installed.
    #[error("This release does not include a package for this platform.")]
    PackageUnavailable,
    /// Downloading failed.
    #[error("Download failed: {0}")]
    Download(String),
    /// The checksum file was malformed or did not list the package.
    #[error("Invalid SHA256SUMS file: {0}")]
    ChecksumFile(String),
    /// A downloaded package did not match the expected checksum.
    #[error("Checksum verification failed for {filename}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        /// Asset file name.
        filename: String,
        /// Expected digest.
        expected: String,
        /// Actual digest.
        actual: String,
    },
    /// An archive failed validation or extraction.
    #[error("Unsafe or invalid archive: {0}")]
    Archive(String),
    /// The installation layout is invalid or changed.
    #[error("Installation layout error: {0}")]
    Layout(String),
    /// Automatic installation is deliberately unavailable.
    #[error("Automatic installation is unavailable: {0}")]
    NotInstallable(String),
    /// The requested update is not newer than the installed version.
    #[error("Update {available} is not newer than the installed version {current}.")]
    NotNewer {
        /// Installed version.
        current: String,
        /// Requested version.
        available: String,
    },
    /// Filesystem operation failed.
    #[error("I/O error while {context}: {source}")]
    Io {
        /// Human-readable operation context.
        context: String,
        /// Underlying source error.
        #[source]
        source: io::Error,
    },
}

impl UpdateError {
    /// Add context to a filesystem error.
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}
