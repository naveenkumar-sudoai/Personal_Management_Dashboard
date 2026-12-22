//! Release discovery, verified downloads and safe user-level installation for
//! Personal Command Center.
//!
//! The crate is UI-independent so update safety can be tested without a window.
//! It never accesses user databases, configuration or attachments.

#![forbid(unsafe_code)]

mod error;
mod github;
mod install;
mod target;

pub use error::{Result, UpdateError};
pub use github::{
    AvailableRelease, DownloadProgress, DownloadedUpdate, GitHubReleaseSource, ReleaseAsset,
    UpdateCheck,
};
pub use install::{InstallLayout, InstallOutcome, install_package, rollback_to_previous};
pub use target::{CHECKSUM_ASSET_NAME, package_asset_name, target_triple};
