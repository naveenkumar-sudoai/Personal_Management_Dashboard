//! Local calendar: month, week and day views with task due dates.

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{self, Align, Label, Layout, RichText, ScrollArea, Sense, Ui};
use pcc_life::CalendarOccurrence;
use pcc_tasks::Task;

use crate::app::PccApp;
use crate::state::CalendarViewMode;
use crate::theme::Palette;
use crate::ui;

#[derive(Default)]
struct CalendarActions {
    mode: Option<CalendarViewMode>,
    shift: i32,
    today: bool,
    select_date: Option<NaiveDate>,
    new_event: Option<NaiveDate>,
    open_event: Option<pcc_life::CalendarEvent>,
    open_task: Option<Task>,
}

impl PccApp {
    pub(crate) fn calendar_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let today = self.current_date;
        let mut actions = CalendarActions::default();
        let mut mode = self.calendar.mode;
        let current_range = self.calendar.mode.range(self.calendar.anchor);
        let occurrences: Vec<CalendarOccurrence> = self.calendar.occurrences.clone();
        let tasks: Vec<Task> = self.calendar.tasks.clone();
        let events_by_date = group_events(&occurrences);
        let tasks_by_date = group_tasks(&tasks);

        ScrollArea::vertical()
            .id_salt("calendar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Calendar")
                                .size(21.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(range_title(
                                self.calendar.mode,
                                self.calendar.anchor,
                                current_range,
                            ))
                            .size(11.5)
                            .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New event").clicked() {
                            actions.new_event = Some(self.calendar.anchor);
                        }
                    });
                });
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("◀").on_hover_text("Previous").clicked() {
                        actions.shift = -1;
                    }
                    if ui.small_button("Today").clicked() {
                        actions.today = true;
                    }
                    if ui.small_button("▶").on_hover_text("Next").clicked() {
                        actions.shift = 1;
                    }
                    ui.separator();
                    for option in [
                        CalendarViewMode::Month,
                        CalendarViewMode::Week,
                        CalendarViewMode::Day,
                    ] {
                        ui.selectable_value(&mut mode, option, option.label());
                    }
                });
                ui.add_space(10.0);

                match self.calendar.mode {
                    CalendarViewMode::Month => self.month_view(
                        ui,
                        &palette,
                        today,
                        &events_by_date,
                        &tasks_by_date,
                        &mut actions,
                    ),
                    CalendarViewMode::Week | CalendarViewMode::Day => self.agenda_view(
                        ui,
                        &palette,
                        today,
                        &events_by_date,
                        &tasks_by_date,
                        &mut actions,
                    ),
                }
            });

        if mode != self.calendar.mode {
            actions.mode = Some(mode);
        }
        if let Some(mode) = actions.mode {
            self.set_calendar_mode(mode);
        }
        if actions.today {
            self.calendar_today();
        }
        if actions.shift != 0 {
            self.calendar_shift(actions.shift);
        }
        if let Some(date) = actions.select_date {
            self.select_calendar_date(date);
        }
        if let Some(date) = actions.new_event {
            self.open_new_event(date);
        }
        if let Some(event) = actions.open_event {
            self.open_event_editor(&event);
        }
        if let Some(task) = actions.open_task {
            self.open_editor_for(&task);
        }
    }

    fn month_view(
        &self,
        ui: &mut Ui,
        palette: &Palette,
        today: NaiveDate,
        events: &BTreeMap<NaiveDate, Vec<CalendarOccurrence>>,
        tasks: &BTreeMap<NaiveDate, Vec<Task>>,
        actions: &mut CalendarActions,
    ) {
        let (range_start, _) = CalendarViewMode::Month.range(self.calendar.anchor);
        ui.columns(7, |columns| {
            for (index, label) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                .into_iter()
                .enumerate()
            {
                columns[index].vertical_centered(|ui| {
                    ui.label(
                        RichText::new(label)
                            .size(10.5)
                            .color(palette.muted)
                            .strong(),
                    );
                });
            }
        });
        ui.add_space(4.0);

        for week in 0..6 {
            ui.columns(7, |columns| {
                for (index, column) in columns.iter_mut().enumerate() {
                    let date = range_start + Duration::days(week * 7 + index as i64);
                    let selected = date == self.calendar.anchor;
                    let in_month = date.month() == self.calendar.anchor.month();
                    let day_events = events.get(&date).map(Vec::as_slice).unwrap_or(&[]);
                    let day_tasks = tasks.get(&date).map(Vec::as_slice).unwrap_or(&[]);
                    let frame = egui::Frame::new()
                        .fill(if selected {
                            palette.accent_soft
                        } else {
                            palette.card
                        })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if date == today {
                                palette.accent
                            } else {
                                palette.border
                            },
                        ))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(6, 6));
                    frame.show(column, |ui| {
                        ui.set_min_height(96.0);
                        ui.set_min_width(ui.available_width());
                        let number = date.day().to_string();
                        let color = if date == today {
                            palette.accent
                        } else if in_month {
                            palette.text
                        } else {
                            palette.muted
                        };
                        if ui
                            .add(
                                Label::new(RichText::new(number).size(12.0).color(color).strong())
                                    .sense(Sense::click()),
                            )
                            .on_hover_text("Select this day")
                            .clicked()
                        {
                            actions.select_date = Some(date);
                        }
                        for occurrence in day_events.iter().take(2) {
                            let label = event_label(occurrence);
                            if ui
                                .add(
                                    Label::new(RichText::new(label).size(9.8).color(palette.text))
                                        .sense(Sense::click())
                                        .truncate(),
                                )
                                .on_hover_text("Open event")
                                .clicked()
                            {
                                actions.open_event = Some(occurrence.event.clone());
                            }
                        }
                        for task in day_tasks.iter().take(1) {
                            if ui
                                .add(
                                    Label::new(
                                        RichText::new(format!("• {}", task.title))
                                            .size(9.8)
                                            .color(palette.accent),
                                    )
                                    .sense(Sense::click())
                                    .truncate(),
                                )
                                .on_hover_text("Task due this day · open task")
                                .clicked()
                            {
                                actions.open_task = Some(task.clone());
                            }
                        }
                        let hidden_events = day_events.len().saturating_sub(2);
                        let hidden_tasks = day_tasks.len().saturating_sub(1);
                        if hidden_events + hidden_tasks > 0 {
                            ui.label(
                                RichText::new(format!("+{} more", hidden_events + hidden_tasks))
                                    .size(9.0)
                                    .color(palette.muted),
                            );
                        }
                    });
                }
            });
            ui.add_space(6.0);
        }
    }

    fn agenda_view(
        &self,
        ui: &mut Ui,
        palette: &Palette,
        today: NaiveDate,
        events: &BTreeMap<NaiveDate, Vec<CalendarOccurrence>>,
        tasks: &BTreeMap<NaiveDate, Vec<Task>>,
        actions: &mut CalendarActions,
    ) {
        let (range_start, range_end) = self.calendar.mode.range(self.calendar.anchor);
        let mut date = range_start;
        while date <= range_end {
            let day_events = events.get(&date).map(Vec::as_slice).unwrap_or(&[]);
            let day_tasks = tasks.get(&date).map(Vec::as_slice).unwrap_or(&[]);
            ui::card(palette).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let title = date.format("%A, %d %B").to_string();
                    ui.label(
                        RichText::new(title)
                            .size(14.0)
                            .color(if date == today {
                                palette.accent
                            } else {
                                palette.text
                            })
                            .strong(),
                    );
                    if date == today {
                        ui::pill(ui, "Today", palette.accent, palette.elevated);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("+ Event").clicked() {
                            actions.new_event = Some(date);
                        }
                        if ui
                            .small_button("Open day")
                            .on_hover_text("Switch to a focused day view")
                            .clicked()
                        {
                            actions.select_date = Some(date);
                            actions.mode = Some(CalendarViewMode::Day);
                        }
                    });
                });
                ui.add_space(4.0);
                if day_events.is_empty() && day_tasks.is_empty() {
                    ui.label(
                        RichText::new("No events or tasks due.")
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                for occurrence in day_events {
                    if ui
                        .add(Label::new(event_label(occurrence)).sense(Sense::click()))
                        .on_hover_text("Open event")
                        .clicked()
                    {
                        actions.open_event = Some(occurrence.event.clone());
                    }
                    if !occurrence.event.location.trim().is_empty() {
                        ui.label(
                            RichText::new(format!("  {}", occurrence.event.location))
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                }
                for task in day_tasks {
                    if ui
                        .add(
                            Label::new(
                                RichText::new(format!("• Task: {}", task.title))
                                    .size(11.5)
                                    .color(palette.accent),
                            )
                            .sense(Sense::click()),
                        )
                        .on_hover_text("Open task")
                        .clicked()
                    {
                        actions.open_task = Some(task.clone());
                    }
                }
            });
            ui.add_space(8.0);
            date += Duration::days(1);
        }
    }
}

fn group_events(
    occurrences: &[CalendarOccurrence],
) -> BTreeMap<NaiveDate, Vec<CalendarOccurrence>> {
    let mut by_date: BTreeMap<NaiveDate, Vec<CalendarOccurrence>> = BTreeMap::new();
    for occurrence in occurrences {
        by_date
            .entry(occurrence.date)
            .or_default()
            .push(occurrence.clone());
    }
    by_date
}

fn group_tasks(tasks: &[Task]) -> BTreeMap<NaiveDate, Vec<Task>> {
    let mut by_date: BTreeMap<NaiveDate, Vec<Task>> = BTreeMap::new();
    for task in tasks {
        if let Some(date) = task.due_date {
            by_date.entry(date).or_default().push(task.clone());
        }
    }
    by_date
}

fn event_label(occurrence: &CalendarOccurrence) -> String {
    let time = occurrence
        .event
        .start_minute
        .map(|minute| format!("{:02}:{:02} ", minute / 60, minute % 60))
        .unwrap_or_default();
    let repeat = if occurrence.event.recurrence.is_recurring() {
        "↻ "
    } else {
        ""
    };
    let reminder = if occurrence.event.reminder_minutes_before.is_some() {
        "⏰ "
    } else {
        ""
    };
    format!("{time}{repeat}{reminder}{}", occurrence.event.title)
}

fn range_title(
    mode: CalendarViewMode,
    anchor: NaiveDate,
    (start, end): (NaiveDate, NaiveDate),
) -> String {
    match mode {
        CalendarViewMode::Month => anchor.format("%B %Y").to_string(),
        CalendarViewMode::Week => {
            if start.month() == end.month() {
                format!("{:02}–{}", start.day(), end.format("%d %B %Y"))
            } else {
                format!("{} – {}", start.format("%d %b"), end.format("%d %b %Y"))
            }
        }
        CalendarViewMode::Day => start.format("%A, %d %B %Y").to_string(),
    }
}
