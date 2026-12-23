//! Resolution of application-owned config, data, attachment and backup paths.
//!
//! Nothing outside these paths is written by the application. For development and
//! integration tests, `PCC_CONFIG_DIR` and `PCC_DATA_DIR` override the two roots;
//! both must be absolute paths. A dedicated application directory keeps runtime
//! data away from unrelated personal files.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::{PccError, Result};

/// Fully resolved paths used by the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    config_dir: PathBuf,
    data_dir: PathBuf,
}

impl AppPaths {
    /// Discover XDG-appropriate directories, honoring `PCC_CONFIG_DIR` and
    /// `PCC_DATA_DIR` when they are set.
    pub fn discover() -> Result<Self> {
        let project = ProjectDirs::from("dev", "PersonalCommandCenter", "personal-command-center")
            .ok_or_else(|| {
                PccError::config(
                    "Could not resolve the user configuration/data directories. \
                     Ensure HOME or the XDG directories are set.",
                )
            })?;

        let config_dir = match std::env::var_os("PCC_CONFIG_DIR") {
            Some(path) => absolute_override("PCC_CONFIG_DIR", PathBuf::from(path))?,
            None => project.config_dir().to_path_buf(),
        };
        let data_dir = match std::env::var_os("PCC_DATA_DIR") {
            Some(path) => absolute_override("PCC_DATA_DIR", PathBuf::from(path))?,
            None => project.data_dir().to_path_buf(),
        };

        Ok(Self::from_roots(config_dir, data_dir))
    }

    /// Construct paths from explicit roots. Primarily used by tests and tooling.
    pub fn from_roots(config_dir: impl Into<PathBuf>, data_dir: impl Into<PathBuf>) -> Self {
        Self {
            config_dir: config_dir.into(),
            data_dir: data_dir.into(),
        }
    }

    /// Root directory for user-edited configuration.
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Root directory for application-owned runtime data.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// The TOML configuration file.
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// The SQLite database.
    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("pcc.sqlite3")
    }

    /// Directory containing user-triggered and automatic database backups.
    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    /// Managed directory for future recipe photographs, manual PDFs and other
    /// attachments. Binary assets are kept outside SQLite.
    pub fn attachments_dir(&self) -> PathBuf {
        self.data_dir.join("attachments")
    }

    /// Eframe's window geometry and egui memory state.
    pub fn window_state_file(&self) -> PathBuf {
        self.data_dir.join("window-state.ron")
    }

    /// Downloads and verified update packages. This is application-owned cache
    /// data; user databases, settings and attachments are stored elsewhere.
    pub fn update_cache_dir(&self) -> PathBuf {
        self.data_dir.join("updates")
    }

    /// Markdown journal exports. This is application-owned user-facing output;
    /// it never overwrites the database or configuration.
    pub fn journal_export_dir(&self) -> PathBuf {
        self.data_dir.join("exports").join("journal")
    }

    /// Printable inventory label exports. These are generated output, not user records.
    pub fn inventory_label_export_dir(&self) -> PathBuf {
        self.data_dir.join("exports").join("inventory-labels")
    }

    /// Full local data exports. These are generated output, not user records.
    pub fn full_export_dir(&self) -> PathBuf {
        self.data_dir.join("exports").join("full")
    }

    /// Synthesized sound-effect cache. Safe to delete and regenerate.
    pub fn sounds_dir(&self) -> PathBuf {
        self.data_dir.join("sounds")
    }

    /// Create the directories the application owns. Safe to call repeatedly.
    pub fn ensure_directories(&self) -> Result<()> {
        for directory in [
            &self.config_dir,
            &self.data_dir,
            &self.backup_dir(),
            &self.attachments_dir(),
        ] {
            std::fs::create_dir_all(directory)
                .map_err(|error| PccError::io("create directory", directory.display(), error))?;
        }
        Ok(())
    }
}

fn absolute_override(variable: &str, path: PathBuf) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(PccError::config(format!(
            "{variable} must be an absolute path; received {}",
            path.display()
        )));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_paths_stay_inside_their_roots() {
        let paths = AppPaths::from_roots("/tmp/pcc-config", "/tmp/pcc-data");
        assert_eq!(
            paths.config_file(),
            Path::new("/tmp/pcc-config/config.toml")
        );
        assert!(paths.database_file().starts_with(paths.data_dir()));
        assert!(paths.backup_dir().starts_with(paths.data_dir()));
        assert!(paths.attachments_dir().starts_with(paths.data_dir()));
        assert!(paths.window_state_file().starts_with(paths.data_dir()));
        assert!(paths.update_cache_dir().starts_with(paths.data_dir()));
        assert!(paths.journal_export_dir().starts_with(paths.data_dir()));
        assert!(
            paths
                .inventory_label_export_dir()
                .starts_with(paths.data_dir())
        );
    }
}
