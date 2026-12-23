//! Reminder editor modal.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike, Weekday};
use eframe::egui::{self, Context, DragValue, Id, RichText, TextEdit};
use pcc_core::MODULES;
use pcc_life::{Reminder, ReminderDraft, ReminderSchedule};

use crate::theme::Palette;
use crate::ui;

/// Action returned by the reminder editor modal.
pub(crate) enum ReminderEditorAction {
    None,
    Cancel,
    Save(ReminderDraft),
}

/// Editing state for a reminder.
pub(crate) struct ReminderEditorState {
    pub(crate) reminder_id: Option<pcc_life::ReminderId>,
    pub(crate) draft: ReminderDraft,
    pub(crate) once_date: String,
    pub(crate) time_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
}

impl ReminderEditorState {
    /// Start a new daily reminder.
    pub(crate) fn new(today: NaiveDate) -> Self {
        Self {
            reminder_id: None,
            draft: ReminderDraft::new(),
            once_date: today.to_string(),
            time_text: "08:00".to_owned(),
            error: None,
            focus_title: true,
        }
    }

    /// Start editing an existing reminder.
    pub(crate) fn from_reminder(reminder: &Reminder, today: NaiveDate) -> Self {
        Self {
            reminder_id: Some(reminder.id),
            draft: ReminderDraft {
                title: reminder.title.clone(),
                notes: reminder.notes.clone(),
                schedule: reminder.schedule.clone(),
                time_minute: reminder.time_minute,
                enabled: reminder.enabled,
                target_module: reminder.target_module.clone(),
            },
            once_date: match &reminder.schedule {
                ReminderSchedule::Once { date } => date.to_string(),
                _ => today.to_string(),
            },
            time_text: reminder.time_label(),
            error: None,
            focus_title: false,
        }
    }

    fn build_draft(&self) -> Result<ReminderDraft, String> {
        let time = NaiveTime::parse_from_str(self.time_text.trim(), "%H:%M")
            .map_err(|_| "Time must use 24-hour HH:MM, for example 08:30.".to_owned())?;
        let time_minute = u16::try_from(time.hour() * 60 + time.minute())
            .map_err(|_| "The reminder time is invalid.".to_owned())?;
        let mut draft = self.draft.clone();
        draft.time_minute = time_minute;
        draft.schedule = match &draft.schedule {
            ReminderSchedule::Once { .. } => ReminderSchedule::Once {
                date: NaiveDate::parse_from_str(self.once_date.trim(), "%Y-%m-%d")
                    .map_err(|_| "The one-time date must use YYYY-MM-DD.".to_owned())?,
            },
            ReminderSchedule::Daily => ReminderSchedule::Daily,
            ReminderSchedule::Weekly { weekdays } => ReminderSchedule::Weekly {
                weekdays: weekdays.clone(),
            },
            ReminderSchedule::Monthly { day } => ReminderSchedule::Monthly { day: *day },
        };
        if let ReminderSchedule::Weekly { weekdays } = &draft.schedule
            && weekdays.is_empty()
        {
            return Err("Choose at least one weekday for a weekly reminder.".to_owned());
        }
        Ok(draft)
    }
}

/// Show the reminder editor modal.
pub(crate) fn show(
    ctx: &Context,
    state: &mut ReminderEditorState,
    palette: &Palette,
    today: NaiveDate,
) -> ReminderEditorAction {
    let mut action = ReminderEditorAction::None;
    egui::Modal::new(Id::unique("reminder_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            let title = if state.reminder_id.is_some() {
                "Edit reminder"
            } else {
                "New reminder"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("Reminders fire while Personal Command Center is running."),
            )
            .clicked()
            {
                action = ReminderEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(300.0);
            egui::ScrollArea::vertical()
                .id_salt("reminder_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Title");
                    let title = ui.add(
                        TextEdit::singleline(&mut state.draft.title)
                            .hint_text("Did you do yoga?")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_title {
                        title.request_focus();
                        state.focus_title = false;
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Notes");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .hint_text(
                                "Optional context, routine name or link to the target module.",
                            )
                            .desired_width(f32::INFINITY)
                            .desired_rows(3),
                    );
                    ui.add_space(10.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Repeat");
                            let current_kind = state.draft.schedule.kind();
                            let mut chosen = current_kind;
                            egui::ComboBox::from_id_salt("reminder_editor_kind")
                                .selected_text(match current_kind {
                                    "once" => "Once",
                                    "daily" => "Daily",
                                    "weekly" => "Weekly",
                                    _ => "Monthly",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut chosen, "once", "Once");
                                    ui.selectable_value(&mut chosen, "daily", "Daily");
                                    ui.selectable_value(&mut chosen, "weekly", "Weekly");
                                    ui.selectable_value(&mut chosen, "monthly", "Monthly");
                                });
                            if chosen != current_kind {
                                state.draft.schedule = match chosen {
                                    "once" => ReminderSchedule::Once { date: today },
                                    "daily" => ReminderSchedule::Daily,
                                    "weekly" => ReminderSchedule::Weekly {
                                        weekdays: vec![today.weekday()],
                                    },
                                    _ => ReminderSchedule::Monthly {
                                        day: today.day() as u8,
                                    },
                                };
                            }
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Time (24h)");
                            ui.add(
                                TextEdit::singleline(&mut state.time_text)
                                    .hint_text("HH:MM")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    match &mut state.draft.schedule {
                        ReminderSchedule::Once { .. } => {
                            ui::field_label(ui, palette, "Date");
                            ui.add(
                                TextEdit::singleline(&mut state.once_date)
                                    .hint_text("YYYY-MM-DD")
                                    .desired_width(180.0),
                            );
                        }
                        ReminderSchedule::Daily => {
                            ui.label(RichText::new("Every day").size(11.0).color(palette.muted));
                        }
                        ReminderSchedule::Weekly { weekdays } => {
                            ui::field_label(ui, palette, "Weekdays");
                            ui.horizontal_wrapped(|ui| {
                                for day in [
                                    Weekday::Mon,
                                    Weekday::Tue,
                                    Weekday::Wed,
                                    Weekday::Thu,
                                    Weekday::Fri,
                                    Weekday::Sat,
                                    Weekday::Sun,
                                ] {
                                    let mut selected = weekdays.contains(&day);
                                    if ui.checkbox(&mut selected, weekday_label(day)).changed() {
                                        if selected {
                                            weekdays.push(day);
                                        } else {
                                            weekdays.retain(|item| *item != day);
                                        }
                                    }
                                }
                            });
                        }
                        ReminderSchedule::Monthly { day } => {
                            ui::field_label(ui, palette, "Day of month");
                            ui.add(DragValue::new(day).range(1..=31));
                        }
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Open target when I click Open");
                    egui::ComboBox::from_id_salt("reminder_editor_target")
                        .selected_text(
                            state
                                .draft
                                .target_module
                                .as_deref()
                                .and_then(pcc_core::module)
                                .map(|module| module.name)
                                .unwrap_or("No target"),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.draft.target_module, None, "No target");
                            for module in MODULES {
                                ui.selectable_value(
                                    &mut state.draft.target_module,
                                    Some(module.id.to_owned()),
                                    module.name,
                                );
                            }
                        });
                    ui.add_space(8.0);
                    ui.checkbox(&mut state.draft.enabled, "Notifications enabled");
                    if let Some(error) = &state.error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(error).size(11.0).color(palette.danger));
                    }
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui::primary_button(ui, palette, "Save reminder").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = ReminderEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = ReminderEditorAction::Cancel;
                }
            });
        });
    action
}

fn weekday_label(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}
