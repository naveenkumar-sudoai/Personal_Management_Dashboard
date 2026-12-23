//! Calendar range loading, navigation, CRUD and task-due projection.

use std::time::{Duration as StdDuration, Instant};

use chrono::{Datelike, Duration, Local, Months, NaiveDate};
use eframe::egui::Context;
use pcc_core::CALENDAR_MODULE;
use pcc_life::{CalendarEvent, CalendarEventDraft};
use pcc_tasks::{DueFilter, TaskFilter, TaskStatusFilter};

use crate::app::PccApp;
use crate::calendar_editor::EventEditorState;
use crate::confirm::ConfirmDialog;
use crate::sound::SoundEffect;
use crate::state::{CalendarViewMode, ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_calendar(&mut self) {
        let key = self.calendar.key(self.data_version);
        if self.calendar.loaded_key.as_ref() == Some(&key) {
            return;
        }
        let (range_start, range_end) = self.calendar.range();
        let result = if let Ok(workspace) = &self.workspace {
            (|| -> pcc_core::Result<_> {
                let occurrences = workspace
                    .calendar
                    .occurrences_between(range_start, range_end)?;
                let upcoming = workspace.calendar.occurrences_between(
                    self.current_date,
                    self.current_date + Duration::days(7),
                )?;
                let tasks = workspace.tasks.tasks(
                    &TaskFilter {
                        status: TaskStatusFilter::Open,
                        due: DueFilter::Any,
                        limit: None,
                        ..TaskFilter::default()
                    },
                    self.current_date,
                )?;
                Ok((
                    occurrences,
                    upcoming,
                    tasks
                        .into_iter()
                        .filter(|task| {
                            task.due_date
                                .is_some_and(|date| date >= range_start && date <= range_end)
                        })
                        .collect::<Vec<_>>(),
                ))
            })()
        } else {
            return;
        };
        match result {
            Ok((occurrences, upcoming, tasks)) => {
                self.calendar.occurrences = occurrences;
                self.calendar.upcoming = upcoming;
                self.calendar.tasks = tasks;
            }
            Err(error) => {
                self.toast(
                    ToastKind::Error,
                    format!("Could not load calendar: {error}"),
                );
            }
        }
        self.calendar.loaded_key = Some(key);
    }

    pub(crate) fn go_to_calendar(&mut self, date: Option<NaiveDate>) {
        if let Some(date) = date {
            self.calendar.anchor = date;
            self.calendar.loaded_key = None;
        }
        self.navigate_to(CALENDAR_MODULE);
    }

    pub(crate) fn set_calendar_mode(&mut self, mode: CalendarViewMode) {
        if self.calendar.mode != mode {
            self.calendar.mode = mode;
            self.calendar.loaded_key = None;
        }
    }

    pub(crate) fn select_calendar_date(&mut self, date: NaiveDate) {
        if self.calendar.anchor != date {
            self.calendar.anchor = date;
            self.calendar.loaded_key = None;
        }
    }

    pub(crate) fn calendar_today(&mut self) {
        self.calendar.anchor = self.current_date;
        self.calendar.loaded_key = None;
    }

    pub(crate) fn calendar_shift(&mut self, direction: i32) {
        let anchor = self.calendar.anchor;
        let next = match self.calendar.mode {
            CalendarViewMode::Month => {
                let first =
                    NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap_or(anchor);
                if direction < 0 {
                    first.checked_sub_months(Months::new(1)).unwrap_or(first)
                } else {
                    first.checked_add_months(Months::new(1)).unwrap_or(first)
                }
            }
            CalendarViewMode::Week => anchor + Duration::days(7 * i64::from(direction.signum())),
            CalendarViewMode::Day => anchor + Duration::days(i64::from(direction.signum())),
        };
        self.calendar.anchor = next;
        self.calendar.loaded_key = None;
    }

    pub(crate) fn open_new_event(&mut self, date: NaiveDate) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.confirm = None;
        self.event_editor = Some(EventEditorState::new(date));
    }

    pub(crate) fn open_event_editor(&mut self, event: &CalendarEvent) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.confirm = None;
        self.event_editor = Some(EventEditorState::from_event(event));
    }

    pub(crate) fn save_event_from_editor(&mut self, draft: CalendarEventDraft) {
        let event_id = self
            .event_editor
            .as_ref()
            .and_then(|editor| editor.event_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.event_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match event_id {
                Some(id) => workspace
                    .calendar
                    .update_event(id, draft, now_utc())
                    .map(|_| "Event updated."),
                None => workspace
                    .calendar
                    .create_event(draft, now_utc())
                    .map(|_| "Event added."),
            }
        };
        match result {
            Ok(message) => {
                if let Some(id) = event_id {
                    self.calendar
                        .reminded
                        .retain(|(event_id, _)| *event_id != id);
                }
                self.event_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.event_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_event(&mut self, event: &CalendarEvent) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.event_editor = None;
        self.confirm = Some(ConfirmDialog::delete_calendar_event(event));
    }

    pub(crate) fn check_calendar_reminders(&mut self, ctx: &Context) {
        let now = Instant::now();
        if let Some(last) = self.calendar.last_reminder_check {
            let elapsed = now.duration_since(last);
            if elapsed < StdDuration::from_secs(30) {
                ctx.request_repaint_after(StdDuration::from_secs(30) - elapsed);
                return;
            }
        }
        self.calendar.last_reminder_check = Some(now);
        let local_now = Local::now().naive_local();
        let today = self.current_date;
        self.calendar
            .reminded
            .retain(|(_, date)| *date >= today - Duration::days(1));
        let mut due = Vec::new();
        for occurrence in &self.calendar.upcoming {
            if occurrence.reminder_is_due(local_now)
                && !self
                    .calendar
                    .reminded
                    .contains(&(occurrence.event.id, occurrence.date))
            {
                due.push(occurrence.clone());
            }
        }
        if !due.is_empty() {
            let mut labels = Vec::new();
            for occurrence in &due {
                self.calendar
                    .reminded
                    .insert((occurrence.event.id, occurrence.date));
                let time = occurrence
                    .event
                    .start_minute
                    .map(|minute| format!("{:02}:{:02}", minute / 60, minute % 60))
                    .unwrap_or_default();
                let date = if occurrence.date == today {
                    "Today".to_owned()
                } else {
                    occurrence.date.format("%d %b").to_string()
                };
                labels.push(format!("{date} {time} {}", occurrence.event.title));
            }
            self.play_sound(SoundEffect::Reminder);
            let message = format!("Calendar reminder: {}", labels.join("; "));
            crate::reminder_actions::desktop_notification("Personal Command Center", &message);
            self.toast(ToastKind::Info, message);
        }
        ctx.request_repaint_after(StdDuration::from_secs(30));
    }

    pub(crate) fn delete_event(&mut self, id: pcc_life::CalendarEventId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.calendar.delete_event(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Event deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }
}
