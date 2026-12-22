//! Release asset naming for the platform running this build.

use semver::Version;

/// File that lists SHA-256 digests for release assets.
pub const CHECKSUM_ASSET_NAME: &str = "SHA256SUMS";

/// Package archive prefix.
pub const PACKAGE_ASSET_PREFIX: &str = "pcc-";

/// Package archive suffix.
pub const PACKAGE_ASSET_SUFFIX: &str = ".tar.gz";

/// Target triple used in release asset names, if this build is supported.
///
/// The release workflow currently builds Linux GNU x86_64. The function also
/// recognises aarch64 GNU Linux so future release jobs can opt in without an
/// updater code change. Other targets deliberately return `None`.
pub fn target_triple() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_env = "gnu")) {
        match std::env::consts::ARCH {
            "x86_64" => Some("x86_64-unknown-linux-gnu"),
            "aarch64" => Some("aarch64-unknown-linux-gnu"),
            _ => None,
        }
    } else {
        None
    }
}

/// Asset name for a version package.
pub fn package_asset_name(version: &Version, target: &str) -> String {
    format!("{PACKAGE_ASSET_PREFIX}{version}-{target}{PACKAGE_ASSET_SUFFIX}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_are_stable() {
        let version = Version::new(0, 2, 0);
        assert_eq!(
            package_asset_name(&version, "x86_64-unknown-linux-gnu"),
            "pcc-0.2.0-x86_64-unknown-linux-gnu.tar.gz"
        );
        assert_eq!(CHECKSUM_ASSET_NAME, "SHA256SUMS");
    }

    #[test]
    fn running_platform_is_recognised_when_supported() {
        if cfg!(all(target_os = "linux", target_env = "gnu"))
            && matches!(std::env::consts::ARCH, "x86_64" | "aarch64")
        {
            assert!(target_triple().is_some());
        }
    }
}
