//! Opt-in Linux/X11/Wayland XDG autostart integration.
//!
//! The service only ever touches its own desktop entry
//! (`personal-command-center.desktop`). It refuses to overwrite or delete an
//! unmanaged entry at that path. Enabling is an explicit user action from
//! Settings; the default configuration leaves this disabled.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use pcc_core::{PccError, Result};

/// File name of the application-owned autostart entry.
pub const AUTOSTART_FILE_NAME: &str = "personal-command-center.desktop";
/// Marker written into entries owned by this application.
const MANAGED_MARKER: &str = "X-PCC-Managed=true";

/// State of the application-owned autostart entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutostartStatus {
    /// No file exists at the application's entry path.
    Absent,
    /// An entry exists and carries our marker.
    Enabled,
    /// A file exists at our path, but it was not created by this application.
    Unmanaged,
}

/// Manages only the application's own XDG autostart entry.
#[derive(Clone, Debug)]
pub struct AutostartService {
    autostart_dir: PathBuf,
}

impl AutostartService {
    /// Locate the user's XDG autostart directory (`$XDG_CONFIG_HOME/autostart`).
    pub fn system() -> Result<Self> {
        let base_dirs = BaseDirs::new().ok_or_else(|| {
            PccError::integration(
                "Could not resolve the user's configuration directory for autostart.",
            )
        })?;
        Ok(Self {
            autostart_dir: base_dirs.config_dir().join("autostart"),
        })
    }

    /// Construct a service over an explicit autostart directory. Used by tests
    /// and future profile isolation.
    pub fn with_directory(autostart_dir: impl Into<PathBuf>) -> Self {
        Self {
            autostart_dir: autostart_dir.into(),
        }
    }

    /// Directory containing the managed entry.
    pub fn autostart_dir(&self) -> &Path {
        &self.autostart_dir
    }

    /// Path of the application-owned entry.
    pub fn entry_path(&self) -> PathBuf {
        self.autostart_dir.join(AUTOSTART_FILE_NAME)
    }

    /// Read the current state without modifying anything.
    pub fn status(&self) -> Result<AutostartStatus> {
        let path = self.entry_path();
        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(AutostartStatus::Absent);
            }
            Err(error) => {
                return Err(PccError::io("read autostart entry", path.display(), error));
            }
        };
        if is_managed(&contents) {
            Ok(AutostartStatus::Enabled)
        } else {
            Ok(AutostartStatus::Unmanaged)
        }
    }

    /// Whether the application-owned entry is enabled.
    pub fn is_enabled(&self) -> Result<bool> {
        Ok(self.status()? == AutostartStatus::Enabled)
    }

    /// Create or update the application-owned entry.
    ///
    /// Calling this method is an explicit user action. An unmanaged file at the
    /// same path is left untouched and reported as a conflict.
    pub fn enable(&self, executable: &Path) -> Result<()> {
        if !executable.is_absolute() {
            return Err(PccError::validation(
                "The launch-at-login command must use an absolute executable path.",
            ));
        }

        let existing = self.entry_path();
        if existing.exists() {
            let contents = fs::read_to_string(&existing)
                .map_err(|error| PccError::io("read autostart entry", existing.display(), error))?;
            if !is_managed(&contents) {
                return Err(PccError::conflict(format!(
                    "An autostart entry already exists at {} and is not managed by Personal Command \
                     Center. It was left untouched.",
                    existing.display()
                )));
            }
        }

        fs::create_dir_all(&self.autostart_dir).map_err(|error| {
            PccError::io(
                "create autostart directory",
                self.autostart_dir.display(),
                error,
            )
        })?;

        let contents = desktop_entry(executable);
        let temporary = self
            .autostart_dir
            .join(format!(".{AUTOSTART_FILE_NAME}.tmp-{}", std::process::id()));
        let mut file = File::create(&temporary).map_err(|error| {
            PccError::io(
                "create autostart temporary file",
                temporary.display(),
                error,
            )
        })?;
        set_readable_permissions(&file, &temporary)?;
        file.write_all(contents.as_bytes())
            .map_err(|error| PccError::io("write autostart entry", temporary.display(), error))?;
        file.sync_all()
            .map_err(|error| PccError::io("flush autostart entry", temporary.display(), error))?;
        drop(file);

        if let Err(error) = fs::rename(&temporary, &existing) {
            let _ = fs::remove_file(&temporary);
            return Err(PccError::io(
                "install autostart entry",
                existing.display(),
                error,
            ));
        }
        Ok(())
    }

    /// Update an already-enabled managed entry to a new executable path.
    ///
    /// This is used when an installed, versioned application has a stable
    /// launcher: an autostart entry created by an older version must not keep
    /// pointing at `versions/<old-version>/...`. Absent and unmanaged entries
    /// are never created or modified. Returns whether the file was rewritten.
    pub fn refresh_managed_executable(&self, executable: &Path) -> Result<bool> {
        if !executable.is_absolute() {
            return Err(PccError::validation(
                "The launch-at-login command must use an absolute executable path.",
            ));
        }
        if self.status()? != AutostartStatus::Enabled {
            return Ok(false);
        }
        let existing = fs::read_to_string(self.entry_path()).map_err(|error| {
            PccError::io("read autostart entry", self.entry_path().display(), error)
        })?;
        if existing == desktop_entry(executable) {
            return Ok(false);
        }
        self.enable(executable)?;
        Ok(true)
    }

    /// Remove the application-owned entry. Unmanaged files are left untouched.
    pub fn disable(&self) -> Result<()> {
        let path = self.entry_path();
        match self.status()? {
            AutostartStatus::Absent => Ok(()),
            AutostartStatus::Unmanaged => Err(PccError::conflict(format!(
                "The file at {} is not managed by Personal Command Center. It was left untouched.",
                path.display()
            ))),
            AutostartStatus::Enabled => fs::remove_file(&path)
                .map_err(|error| PccError::io("remove autostart entry", path.display(), error)),
        }
    }

    /// Copyable Hyprland startup snippet. It is a string only; the application
    /// never edits the user's Hyprland configuration.
    pub fn hyprland_snippet(executable: &Path) -> String {
        format!("exec-once = \"{}\"", escape_shell(executable))
    }
}

fn is_managed(contents: &str) -> bool {
    contents.lines().any(|line| line.trim() == MANAGED_MARKER)
}

fn desktop_entry(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=Personal Command Center\n\
         Comment=Local-first personal command center\n\
         Exec=\"{}\"\n\
         Terminal=false\n\
         Categories=Utility;\n\
         StartupNotify=true\n\
         Hidden=false\n\
         X-GNOME-Autostart-enabled=true\n\
         {MANAGED_MARKER}\n",
        escape_desktop_exec(executable)
    )
}

fn escape_desktop_exec(executable: &Path) -> String {
    let value = executable.to_string_lossy();
    let mut escaped = String::with_capacity(value.len() + 2);
    for character in value.chars() {
        match character {
            '"' | '`' | '$' | '\\' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '%' => escaped.push_str("%%"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn escape_shell(executable: &Path) -> String {
    let value = executable.to_string_lossy();
    let mut escaped = String::with_capacity(value.len() + 2);
    for character in value.chars() {
        match character {
            '"' | '$' | '`' | '\\' => {
                escaped.push('\\');
                escaped.push(character);
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(unix)]
fn set_readable_permissions(file: &File, path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    file.set_permissions(fs::Permissions::from_mode(0o644))
        .map_err(|error| PccError::io("set autostart permissions", path.display(), error))
}

#[cfg(not(unix))]
fn set_readable_permissions(_file: &File, _path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn temp_directory(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create test directory");
        root
    }

    #[test]
    fn enable_creates_only_the_owned_entry_and_disable_removes_it() {
        let root = temp_directory("autostart-enable");
        let service = AutostartService::with_directory(&root);
        let executable = Path::new("/opt/Personal Command Center/personal-command-center");

        assert_eq!(service.status().expect("status"), AutostartStatus::Absent);
        service.enable(executable).expect("enable");
        assert_eq!(service.status().expect("status"), AutostartStatus::Enabled);
        let contents = fs::read_to_string(service.entry_path()).expect("read entry");
        assert!(contents.contains("Name=Personal Command Center"));
        assert!(contents.contains("X-PCC-Managed=true"));
        assert!(contents.contains("Exec=\"/opt/Personal Command Center/personal-command-center\""));
        assert!(
            contents.contains("Hidden=false\n"),
            "GNOME autostart entries should be visible"
        );

        // Updating our own entry is allowed.
        service
            .enable(Path::new("/opt/pcc"))
            .expect("update owned entry");
        assert!(
            fs::read_to_string(service.entry_path())
                .expect("read updated entry")
                .contains("Exec=\"/opt/pcc\"")
        );

        service.disable().expect("disable");
        assert_eq!(service.status().expect("status"), AutostartStatus::Absent);
        assert!(!service.entry_path().exists());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refresh_moves_a_managed_entry_to_the_stable_launcher_once() {
        let root = temp_directory("autostart-refresh");
        let service = AutostartService::with_directory(&root);
        let old = Path::new("/home/user/.local/opt/pcc/versions/0.1.0/bin/personal-command-center");
        let stable = Path::new("/home/user/.local/opt/pcc/current/bin/personal-command-center");

        // Absent entries must not be created by a refresh.
        assert!(
            !service
                .refresh_managed_executable(stable)
                .expect("refresh absent")
        );

        service.enable(old).expect("enable old path");
        let contents = fs::read_to_string(service.entry_path()).expect("read entry");
        assert!(contents.contains("versions/0.1.0"));
        assert!(
            service
                .refresh_managed_executable(stable)
                .expect("refresh entry")
        );
        let contents = fs::read_to_string(service.entry_path()).expect("read refreshed entry");
        assert!(contents.contains("current/bin/personal-command-center"));
        assert!(!contents.contains("versions/0.1.0"));
        assert!(
            !service
                .refresh_managed_executable(stable)
                .expect("refresh again")
        );
        assert_eq!(service.status().expect("status"), AutostartStatus::Enabled);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_unmanaged_entry_is_never_overwritten_or_deleted() {
        let root = temp_directory("autostart-protect");
        let service = AutostartService::with_directory(&root);
        fs::create_dir_all(&root).expect("create directory");
        let original = "[Desktop Entry]\nName=Something Else\nExec=/bin/true\n";
        fs::write(service.entry_path(), original).expect("write foreign entry");

        assert_eq!(
            service.status().expect("status"),
            AutostartStatus::Unmanaged
        );
        let enable_error = service
            .enable(Path::new("/opt/pcc"))
            .expect_err("must refuse to overwrite foreign entry");
        assert!(
            enable_error.to_string().contains("not managed"),
            "{enable_error}"
        );
        assert_eq!(
            fs::read_to_string(service.entry_path()).expect("read foreign entry"),
            original
        );

        let disable_error = service
            .disable()
            .expect_err("must refuse to delete foreign entry");
        assert!(
            disable_error.to_string().contains("not managed"),
            "{disable_error}"
        );
        assert_eq!(
            fs::read_to_string(service.entry_path()).expect("read foreign entry"),
            original
        );
        assert!(
            !service
                .refresh_managed_executable(Path::new("/opt/pcc"))
                .expect("refresh must not modify foreign entry")
        );
        assert_eq!(
            fs::read_to_string(service.entry_path()).expect("read foreign entry"),
            original
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn relative_executables_are_rejected() {
        let root = temp_directory("autostart-relative");
        let service = AutostartService::with_directory(&root);
        let error = service
            .enable(Path::new("relative/pcc"))
            .expect_err("relative executable must fail");
        assert!(error.is_validation(), "{error}");
        assert_eq!(service.status().expect("status"), AutostartStatus::Absent);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn hyprland_snippet_is_instructions_only() {
        let snippet = AutostartService::hyprland_snippet(Path::new("/opt/pcc"));
        assert_eq!(snippet, "exec-once = \"/opt/pcc\"");
    }
}
