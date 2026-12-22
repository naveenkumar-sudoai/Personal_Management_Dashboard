//! Background update checks, downloads and installation for the desktop app.
//!
//! Network and filesystem work runs on dedicated threads. The UI only receives
//! small state events through an `mpsc` channel. Installation is always
//! explicit: a release must be checked, downloaded and checksum-verified, and
//! the user must confirm the install dialog before any executable is replaced.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui::{Context, ViewportCommand};
use pcc_updates::{
    AvailableRelease, DownloadProgress, DownloadedUpdate, GitHubReleaseSource, InstallOutcome,
    UpdateCheck, target_triple,
};
use semver::Version;

use crate::app::PccApp;
use crate::state::ToastKind;

/// Current application version compiled into the binary.
pub(crate) fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo package version is valid SemVer")
}

/// Release source derived from the actual repository metadata in Cargo.toml.
pub(crate) fn update_source() -> std::result::Result<GitHubReleaseSource, String> {
    GitHubReleaseSource::from_repository_url(env!("CARGO_PKG_REPOSITORY"))
        .map_err(|error| error.to_string())
}

/// User-visible update workflow phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UpdatePhase {
    /// No web check has been requested in this session.
    #[default]
    Idle,
    /// A release query is in flight.
    Checking,
    /// The repository has no published release yet.
    NoReleases,
    /// The installed version is the latest published release.
    UpToDate,
    /// A newer release is available.
    Available,
    /// The verified asset is downloading.
    Downloading,
    /// A checksum-verified package is ready for approval.
    ReadyToInstall,
    /// The package is being installed in the background.
    Installing,
    /// The retained previous version is being selected.
    RollingBack,
    /// The update was installed.
    Installed,
    /// The last operation failed.
    Error,
}

impl UpdatePhase {
    /// Whether a background worker owns the state.
    pub(crate) fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading | Self::Installing | Self::RollingBack
        )
    }
}

/// Update UI state. It is intentionally session-only.
pub(crate) struct UpdateState {
    pub(crate) phase: UpdatePhase,
    pub(crate) latest_version: Option<Version>,
    pub(crate) release: Option<AvailableRelease>,
    pub(crate) downloaded: Option<DownloadedUpdate>,
    pub(crate) progress: Option<DownloadProgress>,
    pub(crate) error: Option<String>,
    pub(crate) installed_version: Option<Version>,
    pub(crate) last_checked_at: Option<Instant>,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            latest_version: None,
            release: None,
            downloaded: None,
            progress: None,
            error: None,
            installed_version: None,
            last_checked_at: None,
        }
    }
}

/// Background update worker.
pub(crate) struct UpdateJob {
    pub(crate) receiver: Receiver<UpdateEvent>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Messages sent by an update worker.
pub(crate) enum UpdateEvent {
    CheckFinished(std::result::Result<UpdateCheck, String>),
    DownloadProgress(DownloadProgress),
    DownloadFinished(std::result::Result<DownloadedUpdate, String>),
    InstallFinished(std::result::Result<InstallOutcome, String>),
    RollbackFinished(std::result::Result<InstallOutcome, String>),
}

impl PccApp {
    /// Request an explicit update check. No check happens on startup.
    pub(crate) fn start_update_check(&mut self, ctx: &Context) {
        if self.update_job.is_some() {
            return;
        }
        self.update_state.phase = UpdatePhase::Checking;
        self.update_state.latest_version = None;
        self.update_state.release = None;
        self.update_state.downloaded = None;
        self.update_state.progress = None;
        self.update_state.error = None;
        self.update_state.installed_version = None;
        self.update_state.last_checked_at = None;

        let source = match update_source() {
            Ok(source) => source,
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.error = Some(format!("No usable update source: {error}"));
                return;
            }
        };
        let version = current_version();
        let target = target_triple().map(str::to_owned);
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();

        match thread::Builder::new()
            .name("pcc-update-check".to_owned())
            .spawn(move || {
                let result = source
                    .check_for_update(&version, target.as_deref())
                    .map_err(|error| error.to_string());
                let _ = sender.send(UpdateEvent::CheckFinished(result));
                repaint.request_repaint();
            }) {
            Ok(handle) => {
                self.update_job = Some(UpdateJob {
                    receiver,
                    handle: Some(handle),
                });
            }
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.error =
                    Some(format!("Could not start the update-check worker: {error}"));
            }
        }
        ctx.request_repaint();
    }

    /// Download and checksum-verify the currently offered package.
    pub(crate) fn start_update_download(&mut self, ctx: &Context) {
        if self.update_job.is_some() {
            return;
        }
        if self.install_layout.is_none() {
            self.update_state.phase = UpdatePhase::Error;
            self.update_state.error = Some(
                "Automatic installation is disabled for development and source builds. \
                 Install a release package before using in-app updates."
                    .to_owned(),
            );
            self.toast(
                ToastKind::Info,
                "In-app updates require an installed release build.",
            );
            return;
        }
        let Some(release) = self.update_state.release.clone() else {
            return;
        };
        let source = match update_source() {
            Ok(source) => source,
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.error = Some(format!("No usable update source: {error}"));
                return;
            }
        };
        let cache_dir = self.paths.update_cache_dir();
        self.update_state.phase = UpdatePhase::Downloading;
        self.update_state.progress = Some(DownloadProgress {
            downloaded: 0,
            total: release.archive.as_ref().map(|asset| asset.size),
        });
        self.update_state.downloaded = None;
        self.update_state.error = None;

        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        match thread::Builder::new()
            .name("pcc-update-download".to_owned())
            .spawn(move || {
                let progress_sender = sender.clone();
                let progress_repaint = repaint.clone();
                let result = source
                    .download_update(&release, &cache_dir, |progress| {
                        let _ = progress_sender.send(UpdateEvent::DownloadProgress(progress));
                        progress_repaint.request_repaint();
                    })
                    .map_err(|error| error.to_string());
                let _ = sender.send(UpdateEvent::DownloadFinished(result));
                repaint.request_repaint();
            }) {
            Ok(handle) => {
                self.update_job = Some(UpdateJob {
                    receiver,
                    handle: Some(handle),
                });
            }
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.progress = None;
                self.update_state.error = Some(format!(
                    "Could not start the update-download worker: {error}"
                ));
            }
        }
        ctx.request_repaint();
    }

    /// Install the already downloaded and verified package.
    pub(crate) fn start_update_install(&mut self, ctx: &Context) {
        if self.update_job.is_some() {
            return;
        }
        let Some(downloaded) = self.update_state.downloaded.clone() else {
            return;
        };
        let Some(layout) = self.install_layout.clone() else {
            self.update_state.phase = UpdatePhase::Error;
            self.update_state.error = Some(
                "Automatic installation is disabled for development and source builds.".to_owned(),
            );
            return;
        };
        self.update_state.phase = UpdatePhase::Installing;
        self.update_state.error = None;

        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        match thread::Builder::new()
            .name("pcc-update-install".to_owned())
            .spawn(move || {
                let result = pcc_updates::install_package(
                    &downloaded.archive_path,
                    &downloaded.sha256,
                    &downloaded.release.version,
                    &layout,
                )
                .map_err(|error| error.to_string());
                let _ = sender.send(UpdateEvent::InstallFinished(result));
                repaint.request_repaint();
            }) {
            Ok(handle) => {
                self.update_job = Some(UpdateJob {
                    receiver,
                    handle: Some(handle),
                });
            }
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.error =
                    Some(format!("Could not start the update installer: {error}"));
            }
        }
        ctx.request_repaint();
    }

    /// Switch `current` back to the retained previous version.
    pub(crate) fn start_update_rollback(&mut self, ctx: &Context) {
        if self.update_job.is_some() {
            return;
        }
        let Some(layout) = self.install_layout.clone() else {
            self.update_state.phase = UpdatePhase::Error;
            self.update_state.error = Some(
                "Restoring a previous version is only available for installed release builds."
                    .to_owned(),
            );
            return;
        };
        if layout.previous_version().is_none() {
            self.update_state.phase = UpdatePhase::Error;
            self.update_state.error = Some("No retained previous version is available.".to_owned());
            return;
        }
        self.update_state.phase = UpdatePhase::RollingBack;
        self.update_state.error = None;

        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        match thread::Builder::new()
            .name("pcc-update-rollback".to_owned())
            .spawn(move || {
                let result =
                    pcc_updates::rollback_to_previous(&layout).map_err(|error| error.to_string());
                let _ = sender.send(UpdateEvent::RollbackFinished(result));
                repaint.request_repaint();
            }) {
            Ok(handle) => {
                self.update_job = Some(UpdateJob {
                    receiver,
                    handle: Some(handle),
                });
            }
            Err(error) => {
                self.update_state.phase = UpdatePhase::Error;
                self.update_state.error =
                    Some(format!("Could not start the rollback worker: {error}"));
            }
        }
        ctx.request_repaint();
    }

    /// Drain update-worker messages and perform the user-visible state change.
    pub(crate) fn poll_update_job(&mut self, ctx: &Context) {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(job) = &self.update_job {
            loop {
                match job.receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        let mut restart_path = None;
        for event in events {
            match event {
                UpdateEvent::CheckFinished(result) => {
                    self.update_state.last_checked_at = Some(Instant::now());
                    match result {
                        Ok(UpdateCheck::NoReleases) => {
                            self.update_state.phase = UpdatePhase::NoReleases;
                            self.update_state.release = None;
                            self.update_state.latest_version = None;
                            self.update_state.error = None;
                        }
                        Ok(UpdateCheck::UpToDate { latest }) => {
                            self.update_state.phase = UpdatePhase::UpToDate;
                            self.update_state.latest_version = Some(latest);
                            self.update_state.release = None;
                            self.update_state.error = None;
                        }
                        Ok(UpdateCheck::Available(release)) => {
                            self.update_state.latest_version = Some(release.version.clone());
                            self.update_state.release = Some(*release);
                            self.update_state.phase = UpdatePhase::Available;
                            self.update_state.error = None;
                        }
                        Err(error) => {
                            self.update_state.phase = UpdatePhase::Error;
                            self.update_state.release = None;
                            self.update_state.latest_version = None;
                            self.update_state.error =
                                Some(format!("Could not check for updates: {error}"));
                        }
                    }
                }
                UpdateEvent::DownloadProgress(progress) => {
                    if self.update_state.phase == UpdatePhase::Downloading {
                        self.update_state.progress = Some(progress);
                    }
                }
                UpdateEvent::DownloadFinished(result) => {
                    self.update_state.progress = None;
                    match result {
                        Ok(downloaded) => {
                            self.update_state.phase = UpdatePhase::ReadyToInstall;
                            self.update_state.downloaded = Some(downloaded);
                            self.update_state.error = None;
                        }
                        Err(error) => {
                            self.update_state.phase = UpdatePhase::Error;
                            self.update_state.error =
                                Some(format!("Could not download the update: {error}"));
                        }
                    }
                }
                UpdateEvent::InstallFinished(result) => match result {
                    Ok(outcome) => {
                        self.update_state.phase = UpdatePhase::Installed;
                        self.update_state.installed_version = Some(outcome.version);
                        self.update_state.error = None;
                        restart_path = Some(outcome.executable);
                    }
                    Err(error) => {
                        self.update_state.phase = UpdatePhase::Error;
                        self.update_state.error =
                            Some(format!("The update could not be installed: {error}"));
                    }
                },
                UpdateEvent::RollbackFinished(result) => match result {
                    Ok(outcome) => {
                        self.update_state.phase = UpdatePhase::Installed;
                        self.update_state.installed_version = Some(outcome.version);
                        self.update_state.error = None;
                        restart_path = Some(outcome.executable);
                    }
                    Err(error) => {
                        self.update_state.phase = UpdatePhase::Error;
                        self.update_state.error = Some(format!(
                            "The previous version could not be restored: {error}"
                        ));
                    }
                },
            }
        }

        if disconnected && self.update_state.phase.is_busy() {
            self.update_state.phase = UpdatePhase::Error;
            self.update_state.error = Some(
                "The update worker stopped without completing. Nothing was replaced.".to_owned(),
            );
        }

        if !self.update_state.phase.is_busy() {
            if let Some(job) = self.update_job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            if let Some(executable) = restart_path {
                match spawn_restart(&executable) {
                    Ok(()) => {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    Err(error) => {
                        self.update_state.phase = UpdatePhase::Installed;
                        self.update_state.error = Some(format!(
                            "The version switch is complete, but the automatic restart could not \
                             start: {error}. Quit and launch Personal Command Center again."
                        ));
                    }
                }
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

fn spawn_restart(executable: &Path) -> std::io::Result<()> {
    spawn_restart_after(std::process::id(), executable)
}

fn spawn_restart_after(pid: u32, executable: &Path) -> std::io::Result<()> {
    // The current process still owns the SQLite database. Wait for it to exit
    // before starting the new binary so two instances never overlap startup
    // maintenance. Arguments are passed positionally, not interpolated.
    const WAIT_AND_EXEC: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec "$2""#;
    Command::new("sh")
        .arg("-c")
        .arg(WAIT_AND_EXEC)
        .arg("pcc-restart")
        .arg(pid.to_string())
        .arg(executable)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::Instant;

    #[test]
    fn restart_helper_waits_for_old_pid_then_launches_replacement() {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp")
            });
        let root = base.join(format!("pcc-restart-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create restart test directory");
        let marker = root.join("started");
        let script = root.join("replacement.sh");
        fs::write(
            &script,
            format!("#!/bin/sh\nprintf started > '{}'\n", marker.display()),
        )
        .expect("write replacement script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
            .expect("make replacement executable");

        let mut old_process = Command::new("sleep")
            .arg("0.3")
            .spawn()
            .expect("start old process");
        spawn_restart_after(old_process.id(), &script).expect("start restart helper");
        old_process.wait().expect("wait for old process");

        let deadline = Instant::now() + Duration::from_secs(5);
        while !marker.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(
            marker.exists(),
            "replacement was not launched after old pid exit"
        );
        let _ = fs::remove_dir_all(root);
    }
}
