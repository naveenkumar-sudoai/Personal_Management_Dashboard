//! Project completion wrap-up modal.

use eframe::egui::{self, Context, Id, RichText, TextEdit};
use pcc_life::ProjectWrapUp;

use crate::app::PccApp;
use crate::formatting;
use crate::theme::Palette;
use crate::ui;

/// Action returned by the wrap-up modal.
pub(crate) enum ProjectWrapUpAction {
    None,
    Close,
    SaveNote(String),
}

/// Modal state for a frozen project wrap-up.
pub(crate) struct ProjectWrapUpState {
    pub(crate) wrapup: ProjectWrapUp,
    pub(crate) note: String,
    pub(crate) error: Option<String>,
}

impl ProjectWrapUpState {
    pub(crate) fn new(wrapup: ProjectWrapUp) -> Self {
        Self {
            note: wrapup.note.clone(),
            wrapup,
            error: None,
        }
    }
}

impl PccApp {
    pub(crate) fn open_project_wrapup(&mut self, wrapup: ProjectWrapUp) {
        self.close_other_modals();
        self.project_wrapup = Some(ProjectWrapUpState::new(wrapup));
    }

    pub(crate) fn save_project_wrapup_note(&mut self, note: String) {
        let Some(state) = self.project_wrapup.as_ref() else {
            return;
        };
        let project_id = state.wrapup.project_id;
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .projects
                .set_wrapup_note(project_id, &note, crate::state::now_utc())
        };
        match result {
            Ok(wrapup) => {
                self.project_wrapup = Some(ProjectWrapUpState::new(wrapup));
                self.invalidate_data();
                self.toast(crate::state::ToastKind::Success, "Wrap-up note saved.");
            }
            Err(error) => {
                if let Some(state) = self.project_wrapup.as_mut() {
                    state.error = Some(error.to_string());
                }
            }
        }
    }
}

/// Show a completed project's frozen snapshot.
pub(crate) fn show(
    ctx: &Context,
    state: &mut ProjectWrapUpState,
    palette: &Palette,
) -> ProjectWrapUpAction {
    let mut action = ProjectWrapUpAction::None;
    let wrapup = state.wrapup.clone();
    egui::Modal::new(Id::unique("project_wrapup_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(680.0);
            if ui::modal_header(
                ui,
                palette,
                "Project complete",
                Some("A frozen snapshot — later session, task and milestone edits do not rewrite these stats."),
            )
            .clicked()
            {
                action = ProjectWrapUpAction::Close;
            }
            let max_height = (ctx.content_rect().height() - 180.0).max(320.0);
            egui::ScrollArea::vertical()
                .id_salt("project_wrapup_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&wrapup.project_name)
                            .size(18.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui::pill(
                            ui,
                            &format!("Completed {}", formatting::local_timestamp(wrapup.completed_at)),
                            palette.success,
                            palette.elevated,
                        );
                        if let Some(start) = wrapup.start_date {
                            ui::pill(
                                ui,
                                &format!("Started {}", start.format("%d %b %Y")),
                                palette.muted,
                                palette.elevated,
                            );
                        }
                        if let Some(target) = wrapup.target_date {
                            ui::pill(
                                ui,
                                &format!("Target {}", target.format("%d %b %Y")),
                                palette.muted,
                                palette.elevated,
                            );
                        }
                        if let Some(days) = wrapup.calendar_span_days() {
                            ui::pill(
                                ui,
                                &format!("{days} calendar day{}", if days == 1 { "" } else { "s" }),
                                palette.muted,
                                palette.elevated,
                            );
                        }
                    });
                    ui.add_space(10.0);
                    ui.columns(3, |columns| {
                        stat(
                            &mut columns[0],
                            palette,
                            "Total tracked",
                            &duration(wrapup.total_seconds),
                        );
                        stat(
                            &mut columns[1],
                            palette,
                            "Sessions",
                            &wrapup.session_count.to_string(),
                        );
                        stat(
                            &mut columns[2],
                            palette,
                            "Active days",
                            &wrapup.active_days.to_string(),
                        );
                    });
                    ui.add_space(6.0);
                    ui.columns(3, |columns| {
                        stat(
                            &mut columns[0],
                            palette,
                            "Average session",
                            &duration(wrapup.average_session_seconds()),
                        );
                        stat(
                            &mut columns[1],
                            palette,
                            "Longest session",
                            &duration(wrapup.longest_session_seconds),
                        );
                        stat(
                            &mut columns[2],
                            palette,
                            "Milestones",
                            &format!(
                                "{} / {}",
                                wrapup.milestones_completed, wrapup.milestones_total
                            ),
                        );
                    });
                    ui.add_space(6.0);
                    ui.columns(2, |columns| {
                        stat(
                            &mut columns[0],
                            palette,
                            "Linked tasks",
                            &format!(
                                "{} / {} complete ({}%)",
                                wrapup.tasks_completed,
                                wrapup.tasks_total,
                                wrapup.task_completion_percent()
                            ),
                        );
                        stat(
                            &mut columns[1],
                            palette,
                            "Worked",
                            &match (wrapup.first_session_at, wrapup.last_session_at) {
                                (Some(first), Some(last)) => format!(
                                    "{} → {}",
                                    formatting::local_timestamp(first),
                                    formatting::local_timestamp(last)
                                ),
                                _ => "No tracked sessions".to_owned(),
                            },
                        );
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Closing note");
                    ui.add(
                        TextEdit::multiline(&mut state.note)
                            .hint_text("What did you learn, ship or want to remember from this project?")
                            .desired_width(f32::INFINITY)
                            .desired_rows(4),
                    );
                    if let Some(error) = &state.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(error).size(11.0).color(palette.danger));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui::primary_button(ui, palette, "Save note").clicked() {
                            action = ProjectWrapUpAction::SaveNote(state.note.clone());
                        }
                        if ui::secondary_button(ui, "Copy summary").clicked() {
                            ui.ctx().copy_text(summary(&wrapup, &state.note));
                            ui::pill(ui, "Copied", palette.success, palette.elevated);
                        }
                        if ui::secondary_button(ui, "Close").clicked() {
                            action = ProjectWrapUpAction::Close;
                        }
                    });
                });
        });
    action
}

fn stat(ui: &mut egui::Ui, palette: &Palette, label: &str, value: &str) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(label).size(9.5).color(palette.faint));
        ui.label(RichText::new(value).size(13.0).color(palette.text).strong());
    });
}

fn duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{seconds}s")
    }
}

fn summary(wrapup: &ProjectWrapUp, note: &str) -> String {
    let mut text = format!(
        "Project wrap-up — {}\nCompleted: {}\nTotal tracked: {}\nSessions: {}\nActive days: {}\nAverage session: {}\nLongest session: {}\nMilestones: {}/{}\nLinked tasks: {}/{} complete ({}%)\n",
        wrapup.project_name,
        formatting::local_timestamp(wrapup.completed_at),
        duration(wrapup.total_seconds),
        wrapup.session_count,
        wrapup.active_days,
        duration(wrapup.average_session_seconds()),
        duration(wrapup.longest_session_seconds),
        wrapup.milestones_completed,
        wrapup.milestones_total,
        wrapup.tasks_completed,
        wrapup.tasks_total,
        wrapup.task_completion_percent(),
    );
    if let (Some(first), Some(last)) = (wrapup.first_session_at, wrapup.last_session_at) {
        text.push_str(&format!(
            "Worked: {} → {}\n",
            formatting::local_timestamp(first),
            formatting::local_timestamp(last)
        ));
    }
    if !note.trim().is_empty() {
        text.push_str(&format!("\nClosing note:\n{}\n", note.trim()));
    }
    text
}
