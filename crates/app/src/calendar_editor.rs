//! Calendar event creation/editing modal.

use chrono::NaiveDate;
use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};
use pcc_life::{CalendarEvent, CalendarEventDraft, CalendarEventId, CalendarRecurrence};

use crate::theme::Palette;
use crate::ui;

/// Result of rendering the event editor.
pub(crate) enum EventEditorAction {
    /// Keep the editor open.
    None,
    /// Discard and close.
    Cancel,
    /// Save the validated draft.
    Save(CalendarEventDraft),
    /// Request deletion of the base event/series.
    Delete,
}

/// Editable event form state.
pub(crate) struct EventEditorState {
    pub(crate) event_id: Option<CalendarEventId>,
    pub(crate) draft: CalendarEventDraft,
    pub(crate) date_text: String,
    pub(crate) start_text: String,
    pub(crate) end_text: String,
    pub(crate) recurrence_end_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
}

impl EventEditorState {
    /// Start a new event on a date.
    pub(crate) fn new(date: NaiveDate) -> Self {
        Self {
            event_id: None,
            draft: CalendarEventDraft::new(date),
            date_text: date.format("%Y-%m-%d").to_string(),
            start_text: String::new(),
            end_text: String::new(),
            recurrence_end_text: String::new(),
            error: None,
            focus_title: true,
        }
    }

    /// Start editing an existing event.
    pub(crate) fn from_event(event: &CalendarEvent) -> Self {
        Self {
            event_id: Some(event.id),
            draft: CalendarEventDraft {
                title: event.title.clone(),
                notes: event.notes.clone(),
                location: event.location.clone(),
                event_date: event.event_date,
                start_minute: event.start_minute,
                end_minute: event.end_minute,
                recurrence: event.recurrence,
                recurrence_end_date: event.recurrence_end_date,
                reminder_minutes_before: event.reminder_minutes_before,
            },
            date_text: event.event_date.format("%Y-%m-%d").to_string(),
            start_text: event.start_minute.map(format_minute).unwrap_or_default(),
            end_text: event.end_minute.map(format_minute).unwrap_or_default(),
            recurrence_end_text: event
                .recurrence_end_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_title: false,
        }
    }

    fn build_draft(&self) -> Result<CalendarEventDraft, String> {
        let date = parse_date(&self.date_text)?.ok_or("An event needs a date.")?;
        let start = parse_time(&self.start_text)?;
        let end = parse_time(&self.end_text)?;
        if start.is_some() != end.is_some() {
            return Err(
                "Set both start and end times, or leave both empty for an all-day event."
                    .to_owned(),
            );
        }
        let recurrence_end = parse_date(&self.recurrence_end_text)?;
        let mut draft = self.draft.clone();
        draft.event_date = date;
        draft.start_minute = start;
        draft.end_minute = end;
        draft.recurrence_end_date = recurrence_end;
        if start.is_none() {
            draft.reminder_minutes_before = None;
        }
        Ok(draft)
    }
}

fn parse_date(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a date in YYYY-MM-DD format, or clear the field.".to_owned())
}

fn parse_time(value: &str) -> Result<Option<u16>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let Some((hours, minutes)) = value.split_once(':') else {
        return Err("Use a time in HH:MM 24-hour format, or leave the field empty.".to_owned());
    };
    let hours: u16 = hours
        .parse()
        .map_err(|_| "Use a time in HH:MM 24-hour format.".to_owned())?;
    let minutes: u16 = minutes
        .parse()
        .map_err(|_| "Use a time in HH:MM 24-hour format.".to_owned())?;
    if minutes >= 60 || hours > 24 || (hours == 24 && minutes > 0) {
        return Err("Use a valid 24-hour time between 00:00 and 24:00.".to_owned());
    }
    Ok(Some(hours * 60 + minutes))
}

fn format_minute(value: u16) -> String {
    format!("{:02}:{:02}", value / 60, value % 60)
}

/// Render the event modal and return the requested action.
pub(crate) fn show(
    ctx: &Context,
    state: &mut EventEditorState,
    palette: &Palette,
) -> EventEditorAction {
    let mut action = EventEditorAction::None;
    let modal = egui::Modal::new(Id::unique("calendar_event_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(680.0);
            let title = if state.event_id.is_some() {
                "Edit event"
            } else {
                "New event"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some(
                    "Local calendar only. Tasks with due dates appear automatically beside events.",
                ),
            )
            .clicked()
            {
                action = EventEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(260.0);
            egui::ScrollArea::vertical()
                .id_salt("calendar_event_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Title");
                    let title_response = ui.add(
                        TextEdit::singleline(&mut state.draft.title)
                            .hint_text("What is happening?")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_title {
                        title_response.request_focus();
                        state.focus_title = false;
                    }

                    ui.add_space(8.0);
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Date (YYYY-MM-DD)");
                            ui.add(
                                TextEdit::singleline(&mut state.date_text)
                                    .hint_text("YYYY-MM-DD")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Start (HH:MM)");
                            ui.add(
                                TextEdit::singleline(&mut state.start_text)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "End (HH:MM)");
                            ui.add(
                                TextEdit::singleline(&mut state.end_text)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });
                    ui.label(
                        RichText::new("Leave both time fields empty for an all-day event.")
                            .size(10.5)
                            .color(palette.muted),
                    );

                    ui.add_space(8.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Reminder");
                            let timed = !state.start_text.trim().is_empty()
                                && !state.end_text.trim().is_empty();
                            if timed {
                                egui::ComboBox::from_id_salt("calendar_event_reminder")
                                    .selected_text(reminder_label(
                                        state.draft.reminder_minutes_before,
                                    ))
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut state.draft.reminder_minutes_before,
                                            None,
                                            "No reminder",
                                        );
                                        for (minutes, label) in REMINDER_OPTIONS {
                                            ui.selectable_value(
                                                &mut state.draft.reminder_minutes_before,
                                                Some(minutes),
                                                label,
                                            );
                                        }
                                    });
                            } else {
                                ui.label(
                                    RichText::new("Add both times to enable an in-app reminder.")
                                        .size(10.5)
                                        .color(palette.muted),
                                );
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Location");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.location)
                            .hint_text("Optional")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Repeat");
                            egui::ComboBox::from_id_salt("calendar_event_recurrence")
                                .selected_text(state.draft.recurrence.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for recurrence in CalendarRecurrence::ALL {
                                        ui.selectable_value(
                                            &mut state.draft.recurrence,
                                            recurrence,
                                            recurrence.label(),
                                        );
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Repeat until (optional)");
                            ui.add_enabled(
                                state.draft.recurrence.is_recurring(),
                                TextEdit::singleline(&mut state.recurrence_end_text)
                                    .hint_text("YYYY-MM-DD")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });

                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Notes");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .hint_text("Agenda, links, preparation…")
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(error) = &state.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save event").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = EventEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = EventEditorAction::Cancel;
                }
                if state.event_id.is_some()
                    && ui
                        .button(RichText::new("Delete event").color(palette.danger))
                        .clicked()
                {
                    action = EventEditorAction::Delete;
                }
                ui.label(
                    RichText::new("Dates and times use this device's local timezone.")
                        .size(10.5)
                        .color(palette.muted),
                );
            });
        });

    if matches!(action, EventEditorAction::None) && modal.should_close() {
        action = EventEditorAction::Cancel;
    }
    action
}

const REMINDER_OPTIONS: [(u16, &str); 9] = [
    (0, "At start"),
    (5, "5 minutes before"),
    (10, "10 minutes before"),
    (15, "15 minutes before"),
    (30, "30 minutes before"),
    (60, "1 hour before"),
    (120, "2 hours before"),
    (1_440, "1 day before"),
    (10_080, "7 days before"),
];

fn reminder_label(value: Option<u16>) -> String {
    let Some(value) = value else {
        return "No reminder".to_owned();
    };
    REMINDER_OPTIONS
        .iter()
        .find(|(minutes, _)| *minutes == value)
        .map(|(_, label)| (*label).to_owned())
        .unwrap_or_else(|| format!("{value} minutes before"))
}
