//! Settings card for explicit, verified application updates.

use chrono::{DateTime, Local};
use eframe::egui::{self, RichText, ScrollArea, Ui};
use pcc_updates::target_triple;

use super::settings_card;
use crate::app::PccApp;
use crate::backup::format_bytes;
use crate::confirm::ConfirmDialog;
use crate::theme::Palette;
use crate::ui;
use crate::update::{UpdatePhase, current_version, update_source};

impl PccApp {
    pub(super) fn settings_updates(&mut self, ui: &mut Ui, palette: &Palette) {
        let ctx = ui.ctx().clone();
        let mut check_requested = false;
        let mut download_requested = false;
        let mut install_version = None;
        let mut rollback_requested = false;
        let source = update_source();
        let current = current_version();
        let target = target_triple();
        let previous_version = self
            .install_layout
            .as_ref()
            .and_then(|layout| layout.previous_version());

        settings_card(
            ui,
            palette,
            "↻",
            "Updates",
            "Explicit, checksum-verified updates from this project's GitHub Releases. PCC never downloads or installs an update silently.",
            |ui| {
                ui.label(
                    RichText::new(format!("Current version: {current}"))
                        .size(12.0)
                        .color(palette.text)
                        .strong(),
                );
                if let Some(layout) = &self.install_layout {
                    ui.label(
                        RichText::new(format!(
                            "Installed under {} · previous versions are retained",
                            layout.root().display()
                        ))
                        .size(11.0)
                        .color(palette.muted),
                    );
                    if let Some(previous) = layout.previous_version() {
                        ui.label(
                            RichText::new(format!(
                                "Recovery copy: version {previous} is retained in {}",
                                layout.versions_dir().display()
                            ))
                            .size(11.0)
                            .color(palette.muted),
                        );
                    }
                } else {
                    ui.add_space(4.0);
                    super::warning_box(
                        ui,
                        palette,
                        "Development or source build",
                        "This executable is not a user-level release installation, so automatic \
                         replacement is disabled here. Build a release package with \
                         ./scripts/package-linux.sh and install it with the included install.sh. \
                         This prevents cargo builds and source trees from being overwritten.",
                    );
                }

                match &source {
                    Ok(source) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Release source:")
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                            ui.hyperlink_to(
                                source.label(),
                                format!("{}/releases", source.repository_url()),
                            );
                        });
                    }
                    Err(error) => {
                        super::warning_box(ui, palette, "No usable update source", error);
                    }
                }
                if target.is_none() {
                    ui.label(
                        RichText::new(
                            "This build has no supported Linux release package target; checks can \
                             still display release notes, but in-app installation is unavailable.",
                        )
                        .size(11.0)
                        .color(palette.warning),
                    );
                }

                ui.add_space(8.0);
                let state = &self.update_state;
                let busy = state.phase.is_busy() || self.update_job.is_some();
                let has_layout = self.install_layout.is_some();
                let package_ready = state.release.as_ref().is_some_and(|release| {
                    release.archive.is_some() && release.checksums.is_some()
                });

                match state.phase {
                    UpdatePhase::Idle => {
                        ui.label(
                            RichText::new(
                                "No update check has been requested in this session. Use the \
                                 button below; no startup request is made.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    }
                    UpdatePhase::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Checking GitHub Releases…")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                        });
                    }
                    UpdatePhase::NoReleases => {
                        ui.label(
                            RichText::new(
                                "The repository has no published GitHub releases yet. The release \
                                 workflow is configured; publishing a vX.Y.Z tag will make the \
                                 first downloadable release available here.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    }
                    UpdatePhase::UpToDate => {
                        ui.label(
                            RichText::new(format!(
                                "You are running the latest published release ({}).",
                                state
                                    .latest_version
                                    .as_ref()
                                    .map(ToString::to_string)
                                    .unwrap_or_else(|| current.to_string())
                            ))
                            .size(12.0)
                            .color(palette.success),
                        );
                    }
                    UpdatePhase::Available => {
                        if let Some(release) = &state.release {
                            ui.label(
                                RichText::new(format!("Version {} is available.", release.version))
                                    .size(12.5)
                                    .color(palette.text)
                                    .strong(),
                            );
                        }
                    }
                    UpdatePhase::Downloading => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Downloading update package…")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                        });
                        if let Some(progress) = state.progress
                            && let Some(total) = progress.total
                        {
                            let fraction = if total == 0 {
                                0.0
                            } else {
                                progress.downloaded as f32 / total as f32
                            };
                            ui.add(
                                egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
                                    .show_percentage()
                                    .desired_width(360.0),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} of {}",
                                    format_bytes(progress.downloaded),
                                    format_bytes(total)
                                ))
                                .size(10.5)
                                .color(palette.muted),
                            );
                        }
                    }
                    UpdatePhase::ReadyToInstall => {
                        if let Some(downloaded) = &state.downloaded {
                            ui.label(
                                RichText::new(format!(
                                    "Version {} downloaded; SHA-256 verified ({}).",
                                    downloaded.release.version,
                                    &downloaded.sha256[..downloaded.sha256.len().min(16)]
                                ))
                                .size(11.5)
                                .color(palette.success),
                            );
                            ui.label(
                                RichText::new(
                                    "Installation will keep the current version for recovery \
                                     and restart PCC after the atomic version switch. Your \
                                     databases, settings and attachments are untouched.",
                                )
                                .size(11.5)
                                .color(palette.muted),
                            );
                        }
                    }
                    UpdatePhase::Installing => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(
                                    "Installing the verified update and switching versions…",
                                )
                                .size(12.0)
                                .color(palette.muted),
                            );
                        });
                    }
                    UpdatePhase::RollingBack => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Restoring the retained previous version…")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                        });
                    }
                    UpdatePhase::Installed => {
                        let version = state
                            .installed_version
                            .as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_else(|| "the new version".to_owned());
                        ui.label(
                            RichText::new(format!("Version {version} is installed."))
                                .size(12.0)
                                .color(palette.success),
                        );
                    }
                    UpdatePhase::Error => {}
                }

                if let Some(error) = &state.error {
                    super::warning_box(ui, palette, "Update problem", error);
                }

                if let Some(release) = &state.release {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Release {}", release.tag))
                                .size(12.5)
                                .color(palette.text)
                                .strong(),
                        );
                        if let Some(published_at) = &release.published_at {
                            ui.label(
                                RichText::new(release_date(published_at))
                                    .size(11.0)
                                    .color(palette.muted),
                            );
                        }
                    });
                    if !release.notes.trim().is_empty() {
                        ui.add_space(4.0);
                        ui.collapsing("Release notes", |ui| {
                            ScrollArea::vertical()
                                .id_salt("update_release_notes")
                                .max_height(190.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(truncate_notes(&release.notes))
                                            .size(11.5)
                                            .color(palette.text),
                                    );
                                });
                        });
                    }
                    if let Some(archive) = &release.archive {
                        ui.label(
                            RichText::new(format!(
                                "Asset: {} ({})",
                                archive.name,
                                format_bytes(archive.size)
                            ))
                            .size(11.0)
                            .color(palette.muted),
                        );
                        if release.checksums.is_none() {
                            ui.label(
                                RichText::new(
                                    "This release has no SHA256SUMS asset, so automatic \
                                     installation is disabled.",
                                )
                                .size(11.0)
                                .color(palette.warning),
                            );
                        }
                    } else {
                        ui.label(
                            RichText::new(
                                "This release has no matching package for this platform.",
                            )
                            .size(11.0)
                            .color(palette.warning),
                        );
                    }
                    if !release.html_url.is_empty() {
                        ui.hyperlink_to("View release on GitHub", &release.html_url);
                    }
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let can_check = !busy
                        && matches!(
                            state.phase,
                            UpdatePhase::Idle
                                | UpdatePhase::NoReleases
                                | UpdatePhase::UpToDate
                                | UpdatePhase::Available
                                | UpdatePhase::Error
                        );
                    if can_check && ui::secondary_button(ui, "Check for updates").clicked() {
                        check_requested = true;
                    }
                    if state.phase == UpdatePhase::Available
                        && package_ready
                        && has_layout
                        && !busy
                        && ui::primary_button(ui, palette, "Download update").clicked()
                    {
                        download_requested = true;
                    }
                    if state.phase == UpdatePhase::Error
                        && state.downloaded.is_none()
                        && package_ready
                        && has_layout
                        && !busy
                        && ui::secondary_button(ui, "Download update").clicked()
                    {
                        download_requested = true;
                    }
                    if (state.phase == UpdatePhase::ReadyToInstall
                        || (state.phase == UpdatePhase::Error && state.downloaded.is_some()))
                        && has_layout
                        && !busy
                        && let Some(downloaded) = &state.downloaded
                        && ui::primary_button(ui, palette, "Install update").clicked()
                    {
                        install_version = Some(downloaded.release.version.clone());
                    }
                    if let Some(previous) = &previous_version
                        && has_layout
                        && !busy
                        && state.downloaded.is_none()
                        && matches!(
                            state.phase,
                            UpdatePhase::Idle
                                | UpdatePhase::NoReleases
                                | UpdatePhase::UpToDate
                                | UpdatePhase::Available
                                | UpdatePhase::Error
                        )
                        && ui::secondary_button(ui, &format!("Restore {previous}")).clicked()
                    {
                        rollback_requested = true;
                    }
                });
                if state.phase == UpdatePhase::Available && !has_layout {
                    ui.label(
                        RichText::new(
                            "Automatic download and installation are disabled for this build. \
                             Install a release package first; updates will then be managed here.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                }
            },
        );

        if check_requested {
            self.start_update_check(&ctx);
        }
        if download_requested {
            self.start_update_download(&ctx);
        }
        if let Some(version) = install_version {
            self.confirm = Some(ConfirmDialog::install_update(&version));
        }
        if rollback_requested && let Some(previous) = previous_version {
            self.confirm = Some(ConfirmDialog::rollback_update(&current, &previous));
        }
    }
}

fn release_date(raw: &str) -> String {
    DateTime::parse_from_rfc3339(raw)
        .map(|date| date.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| raw.to_owned())
}

fn truncate_notes(notes: &str) -> String {
    const LIMIT: usize = 12_000;
    if notes.chars().count() <= LIMIT {
        return notes.to_owned();
    }
    let mut shortened: String = notes.chars().take(LIMIT).collect();
    shortened.push_str("\n\n… release notes shortened; view the GitHub release for the rest.");
    shortened
}
