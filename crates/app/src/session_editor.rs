//! Manual correction modal for completed project work sessions.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};
use pcc_life::{ProjectId, ProjectSession, ProjectSessionId};

use crate::theme::Palette;
use crate::ui;

pub(crate) enum SessionEditorAction {
    None,
    Cancel,
    Save {
        project_id: ProjectId,
        session_id: ProjectSessionId,
        started_at: DateTime<Utc>,
        ended_at: DateTime<Utc>,
        note: String,
    },
}

pub(crate) struct SessionEditorState {
    pub(crate) project_id: ProjectId,
    pub(crate) session_id: ProjectSessionId,
    pub(crate) start_text: String,
    pub(crate) end_text: String,
    pub(crate) note: String,
    pub(crate) error: Option<String>,
}

impl SessionEditorState {
    pub(crate) fn from_session(session: &ProjectSession) -> Self {
        let started = session.started_at.with_timezone(&Local);
        let ended = session
            .ended_at
            .map(|timestamp| timestamp.with_timezone(&Local));
        Self {
            project_id: session.project_id,
            session_id: session.id,
            start_text: started.format("%Y-%m-%d %H:%M").to_string(),
            end_text: ended
                .map(|timestamp| timestamp.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_default(),
            note: session.note.clone(),
            error: None,
        }
    }

    fn build(&self) -> Result<(DateTime<Utc>, DateTime<Utc>, String), String> {
        let start = parse_local(&self.start_text)?;
        let end = parse_local(&self.end_text)?;
        if end < start {
            return Err("The session cannot end before it starts.".to_owned());
        }
        Ok((start, end, self.note.trim().to_owned()))
    }
}

fn parse_local(value: &str) -> Result<DateTime<Utc>, String> {
    let naive = NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M")
        .map_err(|_| "Use local time in YYYY-MM-DD HH:MM format.".to_owned())?;
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .ok_or_else(|| "That local time does not exist in this timezone.".to_owned())
}

pub(crate) fn show(
    ctx: &Context,
    state: &mut SessionEditorState,
    palette: &Palette,
) -> SessionEditorAction {
    let mut action = SessionEditorAction::None;
    let modal = egui::Modal::new(Id::unique("project_session_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            if ui::modal_header(
                ui,
                palette,
                "Correct work session",
                Some("Times are local. The stored session is kept in UTC and is recalculated when you save."),
            )
            .clicked()
            {
                action = SessionEditorAction::Cancel;
            }
            ui.add_space(6.0);
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| {
                    ui::field_label(ui, palette, "Start (YYYY-MM-DD HH:MM)");
                    ui.add(
                        TextEdit::singleline(&mut state.start_text)
                            .hint_text("2026-12-23 09:00")
                            .desired_width(f32::INFINITY),
                    );
                });
                columns[1].vertical(|ui| {
                    ui::field_label(ui, palette, "End (YYYY-MM-DD HH:MM)");
                    ui.add(
                        TextEdit::singleline(&mut state.end_text)
                            .hint_text("2026-12-23 10:00")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Note");
            ui.add(
                TextEdit::multiline(&mut state.note)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save session").clicked() {
                    match state.build() {
                        Ok((started_at, ended_at, note)) => {
                            state.error = None;
                            action = SessionEditorAction::Save {
                                project_id: state.project_id,
                                session_id: state.session_id,
                                started_at,
                                ended_at,
                                note,
                            };
                        }
                        Err(message) => state.error = Some(message),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = SessionEditorAction::Cancel;
                }
            });
        });
    if matches!(action, SessionEditorAction::None) && modal.should_close() {
        action = SessionEditorAction::Cancel;
    }
    action
}

#[cfg(test)]
mod tests {
    use pcc_life::{ProjectId, ProjectSessionId};

    use super::*;

    #[test]
    fn parses_local_datetime_and_rejects_reversed_ranges() {
        assert!(parse_local("2026-12-23 09:00").is_ok());
        assert!(parse_local("not a time").is_err());
        let state = SessionEditorState {
            project_id: ProjectId::new(),
            session_id: ProjectSessionId::new(),
            start_text: "2026-12-23 10:00".to_owned(),
            end_text: "2026-12-23 09:00".to_owned(),
            note: String::new(),
            error: None,
        };
        assert!(state.build().is_err());
    }
}
