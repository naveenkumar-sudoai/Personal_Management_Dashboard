//! Home dashboard with configurable, data-backed widgets.

use chrono::{DateTime, Timelike, Utc};
use eframe::egui::{self, Align, Key, Label, Layout, RichText, ScrollArea, Sense, Ui};
use pcc_core::{
    INVENTORY_MODULE, JOURNAL_MODULE, KITCHEN_MODULE, PLANNING_MODULE, PROJECTS_MODULE,
    SETTINGS_MODULE, WELLNESS_MODULE, WidgetSize,
};
use pcc_tasks::{Task, TaskId};

use crate::app::PccApp;
use crate::formatting;
use crate::state::{KitchenTab, PlanningView, TaskSummary};
use crate::theme::Palette;
use crate::ui;

struct RecentActivity {
    when: DateTime<Utc>,
    icon: &'static str,
    label: String,
    module: &'static str,
}

impl PccApp {
    pub(crate) fn home_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let widgets: Vec<(String, WidgetSize)> = self
            .config
            .enabled_available_widgets()
            .into_iter()
            .map(|preference| (preference.id.clone(), preference.size))
            .collect();

        ScrollArea::vertical()
            .id_salt("home_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut customize = false;
                let hour = chrono::Local::now().hour();
                let greeting = match hour {
                    0..=11 => "Good morning",
                    12..=16 => "Good afternoon",
                    _ => "Good evening",
                };

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(greeting)
                                .size(25.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Your day, at a glance.")
                                .size(12.5)
                                .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::secondary_button(ui, "Customize dashboard").clicked() {
                            customize = true;
                        }
                    });
                });

                ui.add_space(14.0);

                if widgets.is_empty() {
                    egui::Frame::new()
                        .fill(palette.card)
                        .stroke(egui::Stroke::new(1.0, palette.border))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(18, 18))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui::empty_state(
                                ui,
                                &palette,
                                "▦",
                                "Your dashboard is empty",
                                "Enable a widget in Settings to bring useful information back to Home.",
                            );
                        });
                    if ui::secondary_button(ui, "Open dashboard settings").clicked() {
                        customize = true;
                    }
                } else {
                    self.render_dashboard_widgets(ui, &widgets, &palette);
                }

                ui.add_space(18.0);

                if customize {
                    self.navigate_to(SETTINGS_MODULE);
                }
            });
    }

    fn render_dashboard_widgets(
        &mut self,
        ui: &mut Ui,
        widgets: &[(String, WidgetSize)],
        palette: &Palette,
    ) {
        let narrow = ui.available_width() < 820.0;
        let mut index = 0;
        while index < widgets.len() {
            let (id, size) = &widgets[index];
            if narrow || *size == WidgetSize::Full {
                self.render_dashboard_widget(ui, id, palette);
                index += 1;
            } else {
                let first = id.clone();
                let second = widgets
                    .get(index + 1)
                    .filter(|(_, second_size)| *second_size == WidgetSize::Half)
                    .map(|(second_id, _)| second_id.clone());
                ui.columns(2, |columns| {
                    self.render_dashboard_widget(&mut columns[0], &first, palette);
                    if let Some(second) = &second {
                        self.render_dashboard_widget(&mut columns[1], second, palette);
                    }
                });
                index += if second.is_some() { 2 } else { 1 };
            }
            ui.add_space(12.0);
        }
    }

    fn render_dashboard_widget(&mut self, ui: &mut Ui, widget_id: &str, palette: &Palette) {
        match widget_id {
            "quick_capture" => self.home_quick_capture(ui, palette),
            "today_tasks" => self.home_today_tasks(ui, palette),
            "upcoming_tasks" => self.home_upcoming_tasks(ui, palette),
            "task_summary" => {
                let summary = self.summary.clone();
                self.home_task_summary(ui, palette, &summary);
            }
            "goal_progress" => self.home_goal_progress(ui, palette),
            "upcoming_events" => self.home_upcoming_events(ui, palette),
            "journal_entry" => self.home_journal_entry(ui, palette),
            "active_projects" => self.home_active_projects(ui, palette),
            "daily_routines" => self.home_wellness(ui, palette),
            "wellness_ritual" => self.home_wellness_ritual(ui, palette),
            "active_timer" => self.home_active_timer(ui, palette),
            "meal_plan" => self.home_meal_plan(ui, palette),
            "stock_alerts" => self.home_stock_alerts(ui, palette),
            "recent_activity" => self.home_recent_activity(ui, palette),
            _ => {}
        }
    }

    fn home_quick_capture(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut submit = false;
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            card_header(ui, palette, "✎", "Quick capture", None);
            ui.label(
                RichText::new("Capture a task into Inbox. You can add dates and details later.")
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let button_width = 112.0;
                let field_width = (ui.available_width() - button_width - 8.0).max(160.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.home.quick_capture)
                        .hint_text("What needs doing?")
                        .desired_width(field_width),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    submit = true;
                }
                if ui::primary_button(ui, palette, "Add to Inbox").clicked() {
                    submit = true;
                }
            });
        });
        if submit {
            self.quick_capture();
        }
    }

    fn home_today_tasks(&mut self, ui: &mut Ui, palette: &Palette) {
        let tasks = self.summary.today_tasks.clone();
        let overdue = self.summary.counts.overdue;
        let mut open_task: Option<Task> = None;
        let mut toggle: Option<TaskId> = None;
        let mut open_overdue = false;
        let mut open_today = false;
        let mut new_task = false;

        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "◉", "Today's tasks", Some("View all")) {
                open_today = true;
            }
            if tasks.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Nothing is due today. That is a good place to be.")
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ Add a task")
                                .size(12.0)
                                .color(palette.accent),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    new_task = true;
                }
            } else {
                for task in &tasks {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::task_checkbox(ui, false, palette).clicked() {
                            toggle = Some(task.id);
                        }
                        let response = ui
                            .add(
                                Label::new(
                                    RichText::new(&task.title).size(13.0).color(palette.text),
                                )
                                .sense(Sense::click())
                                .truncate(),
                            )
                            .on_hover_text("Open task");
                        if response.clicked() {
                            open_task = Some(task.clone());
                        }
                    });
                }
            }
            if overdue > 0 {
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{overdue} overdue task{} · review",
                                if overdue == 1 { "" } else { "s" }
                            ))
                            .size(11.5)
                            .color(palette.warning),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    open_overdue = true;
                }
            }
        });

        if let Some(task) = open_task {
            self.open_editor_for(&task);
        }
        if let Some(task_id) = toggle {
            self.set_task_completed(task_id, true);
        }
        if open_today {
            self.go_to_planning(PlanningView::Today);
        }
        if open_overdue {
            self.go_to_planning(PlanningView::Overdue);
        }
        if new_task {
            self.open_new_task();
        }
    }

    fn home_upcoming_tasks(&mut self, ui: &mut Ui, palette: &Palette) {
        let tasks = self.summary.upcoming_tasks.clone();
        let today = self.current_date;
        let mut open_task: Option<Task> = None;
        let mut toggle: Option<TaskId> = None;
        let mut open_upcoming = false;

        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "→", "Upcoming", Some("View all")) {
                open_upcoming = true;
            }
            if tasks.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("No future dated tasks yet.")
                        .size(12.0)
                        .color(palette.muted),
                );
            } else {
                for task in &tasks {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui::task_checkbox(ui, false, palette).clicked() {
                            toggle = Some(task.id);
                        }
                        let title = ui
                            .add(
                                Label::new(
                                    RichText::new(&task.title).size(12.5).color(palette.text),
                                )
                                .sense(Sense::click())
                                .truncate(),
                            )
                            .on_hover_text("Open task");
                        if title.clicked() {
                            open_task = Some(task.clone());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(due_date) = task.due_date {
                                let (label, _) = formatting::due_text(due_date, today);
                                ui.label(RichText::new(label).size(10.5).color(palette.muted));
                            }
                        });
                    });
                }
            }
        });

        if let Some(task) = open_task {
            self.open_editor_for(&task);
        }
        if let Some(task_id) = toggle {
            self.set_task_completed(task_id, true);
        }
        if open_upcoming {
            self.go_to_planning(PlanningView::Upcoming);
        }
    }

    fn home_goal_progress(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_goals = false;
        let goals: Vec<_> = self
            .goal_state
            .goals
            .iter()
            .filter(|goal| goal.status == pcc_life::GoalStatus::Active)
            .take(4)
            .cloned()
            .collect();
        let progress = self.goal_state.progress.clone();
        let today = self.current_date;
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "◎", "Goal progress", Some("View goals")) {
                open_goals = true;
            }
            if goals.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("No active goals yet. Create one in Planning → Goals.")
                        .size(12.0)
                        .color(palette.muted),
                );
            } else {
                for goal in &goals {
                    let goal_progress = progress.get(&goal.id).copied().unwrap_or_default();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&goal.title)
                                .size(12.5)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(target) = goal.target_date {
                                let (label, overdue) = formatting::due_text(target, today);
                                ui.label(
                                    RichText::new(format!("Target {label}")).size(10.5).color(
                                        if overdue {
                                            palette.warning
                                        } else {
                                            palette.muted
                                        },
                                    ),
                                );
                            }
                        });
                    });
                    ui.add_space(3.0);
                    ui.add(
                        egui::ProgressBar::new(goal_progress.percent() as f32 / 100.0)
                            .show_percentage()
                            .desired_width(260.0)
                            .fill(palette.accent),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{}/{} milestones · {}/{} linked tasks",
                            goal_progress.milestone_completed,
                            goal_progress.milestone_total,
                            goal_progress.task_completed,
                            goal_progress.task_total
                        ))
                        .size(10.5)
                        .color(palette.muted),
                    );
                }
            }
        });
        if open_goals {
            self.go_to_goals();
        }
    }

    fn home_upcoming_events(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_calendar = false;
        let mut open_event = None;
        let today = self.current_date;
        let events: Vec<_> = self.calendar.upcoming.iter().take(4).cloned().collect();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "▦", "Upcoming events", Some("View calendar")) {
                open_calendar = true;
            }
            if events.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("No events in the next week. Create one in Calendar.")
                        .size(12.0)
                        .color(palette.muted),
                );
            } else {
                for occurrence in &events {
                    let (day_label, _) = formatting::due_text(occurrence.date, today);
                    let time = occurrence
                        .event
                        .start_minute
                        .map(|minute| format!("{:02}:{:02} ", minute / 60, minute % 60))
                        .unwrap_or_default();
                    ui.add_space(6.0);
                    let reminder = if occurrence.event.reminder_minutes_before.is_some() {
                        "⏰ "
                    } else {
                        ""
                    };
                    let label = format!("{day_label} · {time}{reminder}{}", occurrence.event.title);
                    if ui
                        .add(
                            Label::new(RichText::new(label).size(12.0).color(palette.text))
                                .sense(Sense::click())
                                .truncate(),
                        )
                        .on_hover_text("Open event")
                        .clicked()
                    {
                        open_event = Some(occurrence.event.clone());
                    }
                }
            }
        });
        if open_calendar {
            self.go_to_calendar(Some(today));
        }
        if let Some(event) = open_event {
            self.open_event_editor(&event);
        }
    }

    fn home_journal_entry(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open = false;
        let today = self.current_date;
        let entry = self
            .journal
            .entries
            .iter()
            .find(|entry| entry.entry_date == today)
            .cloned();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "✎", "Journal", Some("Open journal")) {
                open = true;
            }
            match entry {
                Some(entry) if !entry.title.trim().is_empty() || !entry.body.trim().is_empty() => {
                    ui.add_space(6.0);
                    if !entry.title.trim().is_empty() {
                        ui.label(
                            RichText::new(entry.title.trim())
                                .size(13.0)
                                .color(palette.text)
                                .strong(),
                        );
                    }
                    let preview: String = entry
                        .body
                        .lines()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or("")
                        .chars()
                        .take(160)
                        .collect();
                    if !preview.is_empty() {
                        ui.label(RichText::new(preview).size(11.5).color(palette.muted));
                    }
                }
                _ => {
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("Today's journal is still blank. Capture the day.")
                            .size(12.0)
                            .color(palette.muted),
                    );
                }
            }
        });
        if open {
            self.go_to_journal(today);
        }
    }

    fn home_active_projects(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_projects = false;
        let mut open_project = None;
        let projects: Vec<_> = self
            .projects
            .projects
            .iter()
            .filter(|project| project.status == pcc_life::ProjectStatus::Active)
            .take(4)
            .cloned()
            .collect();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "◈", "Active projects", Some("View projects")) {
                open_projects = true;
            }
            if projects.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("No active projects. Create one in Projects.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            for project in &projects {
                ui.add_space(6.0);
                let title = format!(
                    "{} · {}/{} milestones",
                    project.name,
                    project.completed_milestones(),
                    project.milestones.len()
                );
                if ui
                    .add(
                        Label::new(RichText::new(title).size(12.0).color(palette.text))
                            .sense(Sense::click())
                            .truncate(),
                    )
                    .on_hover_text("Open project")
                    .clicked()
                {
                    open_project = Some(project.id);
                }
                if let Some(target) = project.target_date {
                    ui.label(
                        RichText::new(format!("Target {}", target.format("%d %b %Y")))
                            .size(10.5)
                            .color(palette.muted),
                    );
                }
            }
        });
        if open_projects {
            self.go_to_projects(None);
        }
        if let Some(project) = open_project {
            self.go_to_projects(Some(project));
        }
    }

    fn home_wellness(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_wellness = false;
        let mut toggle = None;
        let today = self.current_date;
        let routines: Vec<_> = self
            .wellness
            .routines
            .iter()
            .filter(|routine| routine.is_due(today))
            .take(4)
            .cloned()
            .collect();
        let logs = self.wellness.today_logs.clone();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "♡", "Wellness", Some("View routines")) {
                open_wellness = true;
            }
            if routines.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("No routines scheduled for today.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            for routine in &routines {
                let mut completed = logs.iter().any(|log| log.routine_id == routine.id);
                ui.add_space(4.0);
                if ui
                    .checkbox(&mut completed, RichText::new(&routine.name).size(12.0))
                    .changed()
                {
                    toggle = Some((routine.id, completed));
                }
            }
        });
        if open_wellness {
            self.navigate_to(pcc_core::WELLNESS_MODULE);
        }
        if let Some((routine_id, completed)) = toggle {
            self.set_routine_completed_today(routine_id, completed);
        }
    }

    fn home_active_timer(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_projects = false;
        let mut open_project = None;
        let mut stop = None;
        let mut resume = false;
        let mut discard = false;
        let session = self.projects.active_session.clone();
        let paused = self.projects.paused_timer.clone();
        if session.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "◷", "Active timer", Some("View projects")) {
                open_projects = true;
            }
            match session {
                Some(session) => {
                    let project = self
                        .projects
                        .projects
                        .iter()
                        .find(|project| project.id == session.project_id);
                    let name = project
                        .map(|project| project.name.as_str())
                        .unwrap_or("Deleted project");
                    let elapsed = chrono::Utc::now()
                        .signed_duration_since(session.started_at)
                        .num_seconds()
                        .max(0);
                    let hours = elapsed / 3600;
                    let minutes = (elapsed % 3600) / 60;
                    let seconds = elapsed % 60;
                    ui.add_space(5.0);
                    if ui
                        .add(
                            Label::new(RichText::new(name).size(13.0).color(palette.text).strong())
                                .sense(Sense::click()),
                        )
                        .on_hover_text("Open project")
                        .clicked()
                    {
                        open_project = Some(session.project_id);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{hours:02}:{minutes:02}:{seconds:02}"))
                                .size(18.0)
                                .color(palette.accent)
                                .strong()
                                .monospace(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Stop timer").clicked() {
                                stop = Some(session.id);
                            }
                        });
                    });
                }
                None => match paused {
                    Some(paused) => {
                        let project = self
                            .projects
                            .projects
                            .iter()
                            .find(|project| project.id == paused.project_id);
                        let name = project
                            .map(|project| project.name.as_str())
                            .unwrap_or("Deleted project");
                        ui.add_space(5.0);
                        if ui
                            .add(
                                Label::new(
                                    RichText::new(name).size(13.0).color(palette.text).strong(),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_text("Open project")
                            .clicked()
                        {
                            open_project = Some(paused.project_id);
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Paused · {}",
                                    paused
                                        .paused_at
                                        .with_timezone(&chrono::Local)
                                        .format("%d %b, %H:%M")
                                ))
                                .size(12.0)
                                .color(palette.warning),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Discard").clicked() {
                                    discard = true;
                                }
                                if ui.small_button("Resume").clicked() {
                                    resume = true;
                                }
                            });
                        });
                    }
                    None => {
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new("No timer running. Start one from a project.")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    }
                },
            }
        });
        if open_projects {
            self.go_to_projects(None);
        }
        if let Some(project) = open_project {
            self.go_to_projects(Some(project));
        }
        if let Some(session_id) = stop {
            self.stop_project_timer(session_id);
        }
        if resume {
            self.resume_project_timer();
        }
        if discard {
            self.discard_paused_project_timer();
        }
    }

    fn home_wellness_ritual(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_wellness = false;
        let routines = self.wellness.routines.clone();
        let logs = self.wellness.recent_logs.clone();
        let today = self.current_date;
        let dates: Vec<_> = (0..7)
            .rev()
            .map(|offset| today - chrono::Duration::days(offset))
            .collect();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "♡", "Wellness rhythm", Some("View routines")) {
                open_wellness = true;
            }
            if !routines.iter().any(|routine| !routine.archived) {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("Add a routine to start a seven-day rhythm.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for date in &dates {
                    let due: Vec<_> = routines
                        .iter()
                        .filter(|routine| routine.is_due(*date))
                        .map(|routine| routine.id)
                        .collect();
                    let done = logs
                        .iter()
                        .filter(|log| log.log_date == *date && due.contains(&log.routine_id))
                        .count();
                    let ratio = if due.is_empty() {
                        0.0
                    } else {
                        done as f32 / due.len() as f32
                    };
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(date.format("%a").to_string())
                                .size(10.5)
                                .color(palette.muted),
                        );
                        ui.add(
                            egui::ProgressBar::new(ratio)
                                .desired_width(30.0)
                                .show_percentage(),
                        );
                        ui.label(
                            RichText::new(format!("{done}/{}", due.len()))
                                .size(10.0)
                                .color(if due.is_empty() {
                                    palette.muted
                                } else if done == due.len() {
                                    palette.success
                                } else {
                                    palette.text
                                }),
                        );
                    });
                }
            });
        });
        if open_wellness {
            self.navigate_to(WELLNESS_MODULE);
        }
    }

    fn home_recent_activity(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_module: Option<&'static str> = None;
        let mut entries: Vec<RecentActivity> = Vec::new();
        for task in &self.summary.recent_completed_tasks {
            entries.push(RecentActivity {
                when: task.completed_at.unwrap_or(task.updated_at),
                icon: "✓",
                label: format!("Completed: {}", task.title),
                module: PLANNING_MODULE,
            });
        }
        for goal in &self.goal_state.goals {
            let label = if goal.completed_at.is_some() {
                format!("Completed goal: {}", goal.title)
            } else {
                format!("Goal updated: {}", goal.title)
            };
            entries.push(RecentActivity {
                when: goal.completed_at.unwrap_or(goal.updated_at),
                icon: "◎",
                label,
                module: PLANNING_MODULE,
            });
        }
        for entry in &self.journal.entries {
            let title = if entry.title.trim().is_empty() {
                entry.entry_date.format("%d %b %Y").to_string()
            } else {
                entry.title.trim().to_owned()
            };
            entries.push(RecentActivity {
                when: entry.updated_at,
                icon: "✎",
                label: format!("Journal: {title}"),
                module: JOURNAL_MODULE,
            });
        }
        for project in &self.projects.projects {
            entries.push(RecentActivity {
                when: project.updated_at,
                icon: "◈",
                label: format!("Project: {}", project.name),
                module: PROJECTS_MODULE,
            });
        }
        for ingredient in &self.kitchen.ingredients {
            entries.push(RecentActivity {
                when: ingredient.updated_at,
                icon: "◉",
                label: format!("Ingredient: {}", ingredient.name),
                module: KITCHEN_MODULE,
            });
        }
        for recipe in &self.kitchen.recipes {
            entries.push(RecentActivity {
                when: recipe.updated_at,
                icon: "◉",
                label: format!("Recipe: {}", recipe.name),
                module: KITCHEN_MODULE,
            });
        }
        for supplement in &self.kitchen.supplements {
            entries.push(RecentActivity {
                when: supplement.updated_at,
                icon: "◉",
                label: format!("Supplement: {}", supplement.name),
                module: KITCHEN_MODULE,
            });
        }
        for item in &self.inventory.items {
            entries.push(RecentActivity {
                when: item.updated_at,
                icon: "▣",
                label: format!("Inventory: {}", item.name),
                module: INVENTORY_MODULE,
            });
        }
        for log in &self.wellness.recent_logs {
            if let Some(routine) = self
                .wellness
                .routines
                .iter()
                .find(|routine| routine.id == log.routine_id)
            {
                entries.push(RecentActivity {
                    when: log.completed_at,
                    icon: "♡",
                    label: format!("Routine: {}", routine.name),
                    module: WELLNESS_MODULE,
                });
            }
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.when));
        entries.truncate(8);
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            card_header(ui, palette, "≡", "Recent activity", None);
            if entries.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("No local activity yet.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            for entry in entries {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(entry.icon).size(12.0).color(palette.accent));
                    if ui
                        .add(
                            Label::new(RichText::new(entry.label).size(12.0).color(palette.text))
                                .sense(Sense::click())
                                .truncate(),
                        )
                        .clicked()
                    {
                        open_module = Some(entry.module);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(
                                entry
                                    .when
                                    .with_timezone(&chrono::Local)
                                    .format("%d %b %H:%M")
                                    .to_string(),
                            )
                            .size(10.0)
                            .color(palette.muted),
                        );
                    });
                });
            }
        });
        if let Some(module) = open_module {
            self.navigate_to(module);
        }
    }

    fn home_meal_plan(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open = false;
        let entries = self.kitchen.today_meal_entries.clone();
        let slots = self.kitchen.meal_slots.clone();
        let recipes = self.kitchen.recipes.clone();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "◉", "Meal plan", Some("Open kitchen")) {
                open = true;
            }
            if entries.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("Nothing planned for today.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            let mut rows: Vec<_> = entries
                .iter()
                .filter_map(|entry| {
                    let recipe = recipes.iter().find(|recipe| recipe.id == entry.recipe_id)?;
                    let slot = slots.iter().find(|slot| slot.id == entry.slot_id)?;
                    Some(format!("{} · {}", slot.name, recipe.name))
                })
                .collect();
            rows.sort();
            for row in rows.into_iter().take(5) {
                ui.add_space(4.0);
                ui.label(RichText::new(row).size(12.0).color(palette.text));
            }
        });
        if open {
            self.go_to_kitchen(KitchenTab::MealPlan);
        }
    }

    fn home_stock_alerts(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open = false;
        let today = self.current_date;
        let low: Vec<_> = self
            .kitchen
            .ingredients
            .iter()
            .filter(|ingredient| {
                ingredient.is_low_stock()
                    || ingredient.is_expired(today)
                    || ingredient.is_expiring_soon(today, 7)
            })
            .take(5)
            .cloned()
            .collect();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "!", "Ingredient alerts", Some("View pantry")) {
                open = true;
            }
            if low.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("No low-stock or expiring ingredients.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            }
            for ingredient in low {
                let mut flags = Vec::new();
                if ingredient.is_low_stock() {
                    flags.push("low stock");
                }
                if ingredient.is_expired(today) {
                    flags.push("expired");
                } else if ingredient.is_expiring_soon(today, 7) {
                    flags.push("expires soon");
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{} · {} {} · {}",
                        ingredient.name,
                        ingredient.stock_quantity,
                        ingredient.stock_unit,
                        flags.join(", ")
                    ))
                    .size(12.0)
                    .color(if ingredient.is_expired(today) {
                        palette.danger
                    } else {
                        palette.warning
                    }),
                );
            }
        });
        if open {
            self.go_to_kitchen(KitchenTab::Pantry);
        }
    }

    fn home_task_summary(&mut self, ui: &mut Ui, palette: &Palette, summary: &TaskSummary) {
        let mut open_planning = false;
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "▤", "Task overview", Some("Open Planning")) {
                open_planning = true;
            }
            ui.add_space(10.0);
            ui.columns(4, |columns| {
                stat(&mut columns[0], "Open", summary.counts.open, palette.text);
                stat(
                    &mut columns[1],
                    "Due today",
                    summary.counts.due_today,
                    palette.accent,
                );
                stat(
                    &mut columns[2],
                    "Overdue",
                    summary.counts.overdue,
                    if summary.counts.overdue > 0 {
                        palette.danger
                    } else {
                        palette.muted
                    },
                );
                stat(
                    &mut columns[3],
                    "Completed",
                    summary.counts.completed,
                    palette.muted,
                );
            });
        });
        if open_planning {
            self.go_to_planning(PlanningView::AllOpen);
        }
    }
}

fn card_header(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    title: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui::card_title(ui, palette, icon, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(action) = action
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{action} →"))
                                .size(11.5)
                                .color(palette.accent),
                        )
                        .frame(false),
                    )
                    .clicked()
            {
                clicked = true;
            }
        });
    });
    clicked
}

fn stat(ui: &mut Ui, label: &str, value: u32, color: egui::Color32) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(value.to_string())
                .size(22.0)
                .color(color)
                .strong(),
        );
        ui.label(
            RichText::new(label)
                .size(10.5)
                .color(ui.visuals().weak_text_color()),
        );
    });
}
