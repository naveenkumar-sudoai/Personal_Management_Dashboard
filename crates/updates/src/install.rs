//! Installed-layout detection and atomic, versioned replacement.
//!
//! A user installation has this shape:
//!
//! ```text
//! <root>/versions/<version>/bin/personal-command-center
//! <root>/current -> versions/<version>
//! <root>/previous -> versions/<older-version>
//! ```
//!
//! Updating writes a complete new version directory first, then swaps the
//! `current` symlink atomically. The old version directory is retained. User
//! data is never under `<root>`.

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use semver::Version;
use sha2::{Digest, Sha256};
use tar::Archive;
use uuid::Uuid;

use crate::error::{Result, UpdateError};

use crate::target::PACKAGE_ASSET_PREFIX;

const BINARY_NAME: &str = "personal-command-center";
const MAX_ARCHIVE_ENTRIES: usize = 512;
const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

/// Detected user-level installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallLayout {
    root: PathBuf,
    version_dir: PathBuf,
    executable: PathBuf,
    version: Version,
}

/// Result of a successful install or rollback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallOutcome {
    /// Version now selected by `current`.
    pub version: Version,
    /// Version retained as `previous`, when one exists.
    pub previous_version: Option<Version>,
    /// Stable executable path through `current`.
    pub executable: PathBuf,
    /// Directory containing the newly selected version.
    pub version_dir: PathBuf,
}

impl InstallLayout {
    /// Detect the current executable's versioned layout.
    ///
    /// Returns `None` for `cargo run`, target/debug and target/release builds,
    /// which must not self-update.
    pub fn detect_current(expected_version: &Version) -> Option<Self> {
        let executable = std::env::current_exe().ok()?;
        Self::detect_from(&executable, expected_version)
    }

    /// Detect a layout from an explicit executable path. Used by tests.
    pub fn detect_from(executable: &Path, expected_version: &Version) -> Option<Self> {
        Self::detect_from_impl(executable, expected_version)
    }

    /// Installation root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Running version.
    pub fn version(&self) -> &Version {
        &self.version
    }

    /// Running executable inside the version directory.
    pub fn executable(&self) -> &Path {
        &self.executable
    }

    /// Stable executable path through `current`.
    pub fn current_executable(&self) -> PathBuf {
        self.root.join("current").join("bin").join(BINARY_NAME)
    }

    /// Directory containing the running version.
    pub fn version_dir(&self) -> &Path {
        &self.version_dir
    }

    /// Root `versions` directory.
    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    /// `current` symlink path.
    pub fn current_link(&self) -> PathBuf {
        self.root.join("current")
    }

    /// `previous` symlink path.
    pub fn previous_link(&self) -> PathBuf {
        self.root.join("previous")
    }

    /// Version retained by the `previous` symlink, if it is valid.
    pub fn previous_version(&self) -> Option<Version> {
        let target = fs::read_link(self.previous_link()).ok()?;
        let resolved = if target.is_absolute() {
            target
        } else {
            self.root.join(target)
        };
        let canonical = fs::canonicalize(resolved).ok()?;
        let versions_dir = fs::canonicalize(self.versions_dir()).ok()?;
        if !canonical.starts_with(versions_dir) || !canonical.is_dir() {
            return None;
        }
        let version = Version::parse(canonical.file_name()?.to_str()?).ok()?;
        let executable = canonical.join("bin").join(BINARY_NAME);
        executable.is_file().then_some(version)
    }

    /// Fail if `current` no longer points at the running version.
    pub fn validate_unchanged(&self) -> Result<()> {
        let current = fs::canonicalize(self.current_link())
            .map_err(|error| UpdateError::io("resolve current installation link", error))?;
        let running = fs::canonicalize(&self.version_dir)
            .map_err(|error| UpdateError::io("resolve installed version directory", error))?;
        if current != running {
            return Err(UpdateError::Layout(
                "the installed version changed while the update was in progress".to_owned(),
            ));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn detect_from_impl(executable: &Path, expected_version: &Version) -> Option<Self> {
        let executable = fs::canonicalize(executable).ok()?;
        if executable.file_name()?.to_str()? != BINARY_NAME {
            return None;
        }
        let bin_dir = executable.parent()?;
        if bin_dir.file_name()?.to_str()? != "bin" {
            return None;
        }
        let version_dir = bin_dir.parent()?;
        if Version::parse(version_dir.file_name()?.to_str()?).ok()? != *expected_version {
            return None;
        }
        let versions_dir = version_dir.parent()?;
        if versions_dir.file_name()?.to_str()? != "versions" {
            return None;
        }
        let root = versions_dir.parent()?;
        let current_link = root.join("current");
        let link_type = fs::symlink_metadata(&current_link).ok()?.file_type();
        if !link_type.is_symlink() {
            return None;
        }
        let current = fs::canonicalize(current_link).ok()?;
        let version_dir = fs::canonicalize(version_dir).ok()?;
        if current != version_dir {
            return None;
        }
        Some(Self {
            root: root.to_path_buf(),
            version_dir,
            executable,
            version: expected_version.clone(),
        })
    }

    #[cfg(not(unix))]
    fn detect_from_impl(_executable: &Path, _expected_version: &Version) -> Option<Self> {
        None
    }
}

/// Extract and install a verified package, replace `current`, and retain the
/// previous version.
pub fn install_package(
    archive_path: &Path,
    expected_sha256: &str,
    expected_version: &Version,
    layout: &InstallLayout,
) -> Result<InstallOutcome> {
    install_package_impl(archive_path, expected_sha256, expected_version, layout)
}

/// Atomically swap `current` back to `previous`, retaining the replaced version
/// as the new `previous`.
pub fn rollback_to_previous(layout: &InstallLayout) -> Result<InstallOutcome> {
    rollback_to_previous_impl(layout)
}

#[cfg(unix)]
fn install_package_impl(
    archive_path: &Path,
    expected_sha256: &str,
    expected_version: &Version,
    layout: &InstallLayout,
) -> Result<InstallOutcome> {
    if *expected_version <= layout.version {
        return Err(UpdateError::NotNewer {
            current: layout.version.to_string(),
            available: expected_version.to_string(),
        });
    }
    layout.validate_unchanged()?;
    let actual_sha256 = sha256_file(archive_path)?;
    if actual_sha256 != expected_sha256.to_ascii_lowercase() {
        return Err(UpdateError::ChecksumMismatch {
            filename: archive_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("update package")
                .to_owned(),
            expected: expected_sha256.to_ascii_lowercase(),
            actual: actual_sha256,
        });
    }

    let versions_dir = layout.versions_dir();
    let version_dir = versions_dir.join(expected_version.to_string());
    if version_dir.exists() {
        return Err(UpdateError::Layout(format!(
            "version directory already exists: {}",
            version_dir.display()
        )));
    }
    let staging = versions_dir.join(format!(".staging-{}-{}", expected_version, Uuid::new_v4()));
    fs::create_dir(&staging)
        .map_err(|error| UpdateError::io("create update staging directory", error))?;
    let staging_guard = TemporaryDirectory::new(staging.clone());

    extract_package(archive_path, &staging, expected_version)?;
    let expected_top = staging.join(format!("{PACKAGE_ASSET_PREFIX}{expected_version}"));
    validate_extracted_package(&expected_top, expected_version)?;
    normalize_permissions(&expected_top, expected_version)?;

    fs::rename(&expected_top, &version_dir)
        .map_err(|error| UpdateError::io("move verified version into place", error))?;
    drop(staging_guard);

    let old_current_target = fs::read_link(layout.current_link())
        .map_err(|error| UpdateError::io("read current installation link", error))?;
    let previous_version = version_from_target(&layout.root, &old_current_target).ok();
    let new_target = PathBuf::from("versions").join(expected_version.to_string());

    if let Err(error) = replace_symlink(&layout.previous_link(), &old_current_target) {
        let _ = fs::remove_dir_all(&version_dir);
        return Err(error);
    }
    if let Err(error) = replace_symlink(&layout.current_link(), &new_target) {
        let _ = fs::remove_dir_all(&version_dir);
        return Err(error);
    }
    sync_directory(&layout.root);

    Ok(InstallOutcome {
        version: expected_version.clone(),
        previous_version,
        executable: layout.current_executable(),
        version_dir,
    })
}

#[cfg(not(unix))]
fn install_package_impl(
    _archive_path: &Path,
    _expected_sha256: &str,
    _expected_version: &Version,
    _layout: &InstallLayout,
) -> Result<InstallOutcome> {
    Err(UpdateError::UnsupportedPlatform)
}

#[cfg(unix)]
fn rollback_to_previous_impl(layout: &InstallLayout) -> Result<InstallOutcome> {
    layout.validate_unchanged()?;
    let previous_target = fs::read_link(layout.previous_link())
        .map_err(|error| UpdateError::io("read previous installation link", error))?;
    let previous_version = version_from_target(&layout.root, &previous_target)?;
    let previous_dir = resolve_target(&layout.root, &previous_target)?;
    if !previous_dir.join("bin").join(BINARY_NAME).is_file() {
        return Err(UpdateError::Layout(
            "the retained previous version has no executable".to_owned(),
        ));
    }
    if previous_version == layout.version {
        return Err(UpdateError::Layout(
            "the previous version is the currently running version".to_owned(),
        ));
    }
    let current_target = fs::read_link(layout.current_link())
        .map_err(|error| UpdateError::io("read current installation link", error))?;
    replace_symlink(&layout.previous_link(), &current_target)?;
    replace_symlink(&layout.current_link(), &previous_target)?;
    sync_directory(&layout.root);
    Ok(InstallOutcome {
        version: previous_version,
        previous_version: Some(layout.version.clone()),
        executable: layout.current_executable(),
        version_dir: previous_dir,
    })
}

#[cfg(not(unix))]
fn rollback_to_previous_impl(_layout: &InstallLayout) -> Result<InstallOutcome> {
    Err(UpdateError::UnsupportedPlatform)
}

#[cfg(unix)]
fn extract_package(archive_path: &Path, staging: &Path, version: &Version) -> Result<()> {
    let file =
        File::open(archive_path).map_err(|error| UpdateError::io("open update package", error))?;
    let decoder = GzDecoder::new(BufReader::new(file));
    let mut archive = Archive::new(decoder);
    let expected_top = format!("{PACKAGE_ASSET_PREFIX}{version}");
    let mut entries = archive
        .entries()
        .map_err(|error| UpdateError::io("read update archive", error))?;
    let mut entry_count = 0_usize;
    let mut total_size = 0_u64;

    for entry in &mut entries {
        entry_count += 1;
        if entry_count > MAX_ARCHIVE_ENTRIES {
            return Err(UpdateError::Archive(format!(
                "archive contains more than {MAX_ARCHIVE_ENTRIES} entries"
            )));
        }
        let mut entry =
            entry.map_err(|error| UpdateError::io("read update archive entry", error))?;
        let path = entry
            .path()
            .map_err(|error| UpdateError::io("read update archive path", error))?
            .into_owned();
        validate_entry_path(&path, &expected_top)?;
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err(UpdateError::Archive(format!(
                "unsupported entry type for {}",
                path.display()
            )));
        }
        total_size = total_size.saturating_add(entry.header().size().unwrap_or(0));
        if total_size > MAX_EXTRACTED_BYTES {
            return Err(UpdateError::Archive(
                "archive exceeds the extracted-size safety limit".to_owned(),
            ));
        }
        entry.set_preserve_permissions(false);
        entry.set_preserve_mtime(false);
        let unpacked = entry
            .unpack_in(staging)
            .map_err(|error| UpdateError::io("extract update archive", error))?;
        if !unpacked {
            return Err(UpdateError::Archive(format!(
                "archive entry would escape the staging directory: {}",
                path.display()
            )));
        }
    }

    let top_entries: Vec<_> = fs::read_dir(staging)
        .map_err(|error| UpdateError::io("inspect extracted update", error))?
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|error| UpdateError::io("inspect extracted update", error))?;
    if top_entries.len() != 1 || top_entries[0].file_name().to_str() != Some(expected_top.as_str())
    {
        return Err(UpdateError::Archive(
            "archive must contain exactly one top-level version directory".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn extract_package(_archive_path: &Path, _staging: &Path, _version: &Version) -> Result<()> {
    Err(UpdateError::UnsupportedPlatform)
}

fn validate_entry_path(path: &Path, expected_top: &str) -> Result<()> {
    let mut components = path.components();
    match components.next() {
        Some(Component::Normal(component)) if component.to_str() == Some(expected_top) => {}
        _ => {
            return Err(UpdateError::Archive(format!(
                "archive entry is outside the expected {expected_top} directory: {}",
                path.display()
            )));
        }
    }
    if components.any(|component| !matches!(component, Component::Normal(_))) {
        return Err(UpdateError::Archive(format!(
            "archive entry has an unsupported path component: {}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_extracted_package(top: &Path, expected_version: &Version) -> Result<()> {
    let top_metadata = fs::symlink_metadata(top)
        .map_err(|error| UpdateError::io("inspect extracted version directory", error))?;
    if !top_metadata.is_dir() {
        return Err(UpdateError::Archive(
            "extracted top-level entry is not a directory".to_owned(),
        ));
    }
    let version_file = fs::read_to_string(top.join("VERSION"))
        .map_err(|error| UpdateError::io("read packaged VERSION", error))?;
    if version_file.trim() != expected_version.to_string() {
        return Err(UpdateError::Archive(format!(
            "package VERSION file does not match release version {expected_version}"
        )));
    }
    let executable = top.join("bin").join(BINARY_NAME);
    if !executable.is_file() {
        return Err(UpdateError::Archive(
            "package does not contain bin/personal-command-center".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn normalize_permissions(top: &Path, expected_version: &Version) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let expected_top = format!("{PACKAGE_ASSET_PREFIX}{expected_version}");
    let mut stack = vec![top.to_path_buf()];
    while let Some(directory) = stack.pop() {
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o755))
            .map_err(|error| UpdateError::io("set directory permissions", error))?;
        let entries = fs::read_dir(&directory)
            .map_err(|error| UpdateError::io("walk extracted package", error))?;
        for entry in entries {
            let entry = entry.map_err(|error| UpdateError::io("walk extracted package", error))?;
            let file_type = entry
                .file_type()
                .map_err(|error| UpdateError::io("inspect extracted entry", error))?;
            let path = entry.path();
            if file_type.is_dir() {
                stack.push(path);
            } else if file_type.is_file() {
                let is_binary = path == top.join("bin").join(BINARY_NAME);
                let is_script = path.extension().is_some_and(|extension| extension == "sh");
                let mode = if is_binary || is_script { 0o755 } else { 0o644 };
                fs::set_permissions(&path, fs::Permissions::from_mode(mode))
                    .map_err(|error| UpdateError::io("set file permissions", error))?;
            } else {
                return Err(UpdateError::Archive(format!(
                    "unexpected extracted entry outside {expected_top}: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn normalize_permissions(_top: &Path, _expected_version: &Version) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn replace_symlink(link: &Path, target: &Path) -> Result<()> {
    use std::os::unix::fs::symlink;

    let parent = link
        .parent()
        .ok_or_else(|| UpdateError::Layout("installation link has no parent".to_owned()))?;
    let file_name = link
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| UpdateError::Layout("installation link has no name".to_owned()))?;
    let temporary = parent.join(format!(".{file_name}.tmp-{}", Uuid::new_v4()));
    symlink(target, &temporary)
        .map_err(|error| UpdateError::io("create installation temporary symlink", error))?;
    if let Err(error) = fs::rename(&temporary, link) {
        let _ = fs::remove_file(&temporary);
        return Err(UpdateError::io("replace installation symlink", error));
    }
    Ok(())
}

#[cfg(unix)]
fn resolve_target(root: &Path, target: &Path) -> Result<PathBuf> {
    let resolved = if target.is_absolute() {
        target.to_path_buf()
    } else {
        root.join(target)
    };
    fs::canonicalize(resolved)
        .map_err(|error| UpdateError::io("resolve retained version directory", error))
}

#[cfg(unix)]
fn version_from_target(root: &Path, target: &Path) -> Result<Version> {
    let resolved = resolve_target(root, target)?;
    let versions_dir = fs::canonicalize(root.join("versions"))
        .map_err(|error| UpdateError::io("resolve versions directory", error))?;
    if !resolved.starts_with(&versions_dir) {
        return Err(UpdateError::Layout(
            "installation link points outside the versions directory".to_owned(),
        ));
    }
    let name = resolved
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| UpdateError::Layout("installed version directory has no name".to_owned()))?;
    Version::parse(name).map_err(|error| {
        UpdateError::Layout(format!(
            "installed version directory {name:?} is invalid: {error}"
        ))
    })
}

fn sha256_file(path: &Path) -> Result<String> {
    let file = File::open(path)
        .map_err(|error| UpdateError::io("open update package for hashing", error))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| UpdateError::io("read update package for hashing", error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sync_directory(path: &Path) {
    if let Ok(directory) = File::open(path) {
        let _ = directory.sync_all();
    }
}

struct TemporaryDirectory {
    path: PathBuf,
}

impl TemporaryDirectory {
    fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp")
            });
        let root = base.join(format!("pcc-updates-{name}-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create test root");
        fs::canonicalize(root).expect("canonical test root")
    }

    #[cfg(unix)]
    fn make_layout(root: &Path, version: Version) -> InstallLayout {
        let version_dir = root.join("versions").join(version.to_string());
        let bin_dir = version_dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        fs::write(bin_dir.join(BINARY_NAME), b"old").expect("write executable");
        let current = root.join("current");
        fs::create_dir_all(root).expect("create root");
        std::os::unix::fs::symlink(
            PathBuf::from("versions").join(version.to_string()),
            &current,
        )
        .expect("create current link");
        InstallLayout {
            root: root.to_path_buf(),
            version_dir,
            executable: bin_dir.join(BINARY_NAME),
            version,
        }
    }

    #[test]
    fn archive_entries_must_stay_below_the_package_root() {
        let top = "pcc-0.2.0";
        assert!(
            validate_entry_path(Path::new("pcc-0.2.0/bin/personal-command-center"), top).is_ok()
        );
        assert!(validate_entry_path(Path::new("pcc-0.2.0/../evil"), top).is_err());
        assert!(validate_entry_path(Path::new("../pcc-0.2.0/evil"), top).is_err());
        assert!(validate_entry_path(Path::new("other/evil"), top).is_err());
        assert!(validate_entry_path(Path::new("/pcc-0.2.0/evil"), top).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn layout_detection_rejects_source_builds() {
        let root = temp_root("detect-source");
        let exe = root.join("target/debug").join(BINARY_NAME);
        fs::create_dir_all(exe.parent().expect("parent")).expect("create dirs");
        fs::write(&exe, b"binary").expect("write executable");
        assert!(InstallLayout::detect_from(&exe, &Version::new(0, 1, 0)).is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn layout_detection_requires_matching_current_link() {
        let root = temp_root("detect-layout");
        let version = Version::new(0, 1, 0);
        let layout = make_layout(&root, version.clone());
        assert_eq!(
            InstallLayout::detect_from(&layout.executable, &version).expect("detected"),
            layout
        );
        assert!(InstallLayout::detect_from(&layout.executable, &Version::new(0, 2, 0)).is_none());
        let _ = fs::remove_dir_all(root);
    }
}
