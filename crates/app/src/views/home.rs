//! Home dashboard with configurable, data-backed widgets.

use chrono::{DateTime, Utc};
use eframe::egui::{
    self, Align, CornerRadius, FontFamily, Frame, Key, Label, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Ui,
};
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
    category: &'static str,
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
                if widgets.is_empty() {
                    ui::hover_card(ui, &palette, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("No widgets enabled")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                            if ui::chip_button(ui, &palette, "Customize").clicked() {
                                customize = true;
                            }
                        });
                    });
                } else {
                    self.command_focus_strip(ui, &palette, &widgets, &mut customize);
                    ui.add_space(12.0);
                    self.render_bento_home(ui, &widgets, &palette);
                }

                ui.add_space(18.0);
                if customize {
                    self.navigate_to(SETTINGS_MODULE);
                }
            });
    }

    fn command_focus_strip(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        widgets: &[(String, WidgetSize)],
        customize: &mut bool,
    ) {
        let enabled = |id: &str| widgets.iter().any(|(candidate, _)| candidate == id);
        let summary_enabled = enabled("task_summary");
        let today_enabled = enabled("today_tasks");
        let upcoming_enabled = enabled("upcoming_tasks");
        let first_today = today_enabled
            .then(|| self.summary.today_tasks.first().cloned())
            .flatten();
        let first_upcoming = upcoming_enabled
            .then(|| self.summary.upcoming_tasks.first().cloned())
            .flatten();
        let counts = self.summary.counts;
        let today = self.current_date;

        let mut toggle: Option<TaskId> = None;
        let mut open_task: Option<Task> = None;

        let strip = Frame::new()
            .fill(palette.card)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let width = ui.available_width();
                let right_width = (width * 0.42).clamp(220.0, 330.0);
                let left_width = (width - right_width - 10.0).max(180.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_width, 40.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui::icons::icon_badge(ui, palette, "focus", 24.0);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.set_width((left_width - 36.0).max(100.0));
                                ui.label(
                                    RichText::new("COMMAND FOCUS")
                                        .size(8.5)
                                        .color(palette.faint)
                                        .family(FontFamily::Monospace)
                                        .strong(),
                                );
                                if let Some(task) = &first_today {
                                    ui.horizontal(|ui| {
                                        if ui::task_checkbox(ui, false, palette).clicked() {
                                            toggle = Some(task.id);
                                        }
                                        let response = ui
                                            .add(
                                                Label::new(
                                                    RichText::new(&task.title)
                                                        .size(12.0)
                                                        .color(palette.text),
                                                )
                                                .sense(Sense::click())
                                                .truncate(),
                                            )
                                            .on_hover_text("Open task");
                                        if response.clicked() {
                                            open_task = Some(task.clone());
                                        }
                                    });
                                } else if let Some(task) = &first_upcoming {
                                    let mut due = String::new();
                                    if let Some(date) = task.due_date {
                                        due = format!(" · {}", formatting::due_text(date, today).0);
                                    }
                                    ui.label(
                                        RichText::new(format!("Next · {}{}", task.title, due))
                                            .size(12.0)
                                            .color(palette.text),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new("No task focused")
                                            .size(12.0)
                                            .color(palette.muted),
                                    );
                                }
                            });
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(right_width, 40.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if ui::text_link(ui, palette, "Customize").clicked() {
                                *customize = true;
                            }
                            if summary_enabled {
                                let overdue = counts.overdue > 0;
                                ui.label(
                                    RichText::new(format!(
                                        "Open {}  ·  Due {}  ·  Overdue {}",
                                        counts.open, counts.due_today, counts.overdue
                                    ))
                                    .size(9.5)
                                    .color(if overdue {
                                        palette.amber
                                    } else {
                                        palette.faint
                                    })
                                    .family(FontFamily::Monospace),
                                );
                            }
                        },
                    );
                });
            });
        ui::paint_card_highlight(ui, strip.response.rect, palette);
        if let Some(task_id) = toggle {
            self.set_task_completed(task_id, true);
        }
        if let Some(task) = open_task {
            self.open_editor_for(&task);
        }
    }

    fn render_bento_home(
        &mut self,
        ui: &mut Ui,
        widgets: &[(String, WidgetSize)],
        palette: &Palette,
    ) {
        let enabled = |id: &str| widgets.iter().any(|(candidate, _)| candidate == id);
        let size_of = |id: &str| {
            widgets
                .iter()
                .find(|(candidate, _)| candidate == id)
                .map(|(_, size)| *size)
        };
        let order = |ids: &[&'static str]| -> Vec<&'static str> {
            widgets
                .iter()
                .filter_map(|(id, _)| {
                    ids.iter()
                        .find(|candidate| **candidate == id.as_str())
                        .copied()
                })
                .collect()
        };

        // Primary bento row: a large active-project hero with timer/journal stacked beside it.
        let hero_right: Vec<&str> = ["active_timer", "journal_entry"]
            .into_iter()
            .filter(|id| enabled(id))
            .collect();
        if enabled("active_projects") && !hero_right.is_empty() {
            let total = ui.available_width();
            if total < 820.0 {
                self.home_active_projects(ui, palette);
                ui.add_space(12.0);
                for id in &hero_right {
                    self.render_dashboard_widget(ui, id, palette);
                    ui.add_space(12.0);
                }
            } else {
                let gap = 12.0;
                let left_width = ((total - gap) * 0.64).max(340.0);
                let right_width = (total - gap - left_width).max(240.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.vertical(|ui| {
                        ui.set_width(left_width);
                        self.home_active_projects(ui, palette);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(right_width);
                        for (index, id) in hero_right.iter().enumerate() {
                            if index > 0 {
                                ui.add_space(12.0);
                            }
                            self.render_dashboard_widget(ui, id, palette);
                        }
                    });
                });
                ui.add_space(12.0);
            }
        } else if enabled("active_projects") {
            self.home_active_projects(ui, palette);
            ui.add_space(12.0);
        } else if !hero_right.is_empty() {
            self.render_widget_row(ui, palette, &hero_right);
            ui.add_space(12.0);
        }

        // Secondary compact row: goal progress and the next events.
        let secondary = order(&["goal_progress", "upcoming_events"]);
        if !secondary.is_empty() {
            if secondary
                .iter()
                .any(|id| size_of(id) == Some(WidgetSize::Full))
            {
                for id in &secondary {
                    self.render_dashboard_widget(ui, id, palette);
                    ui.add_space(12.0);
                }
            } else {
                self.render_widget_row(ui, palette, &secondary);
                ui.add_space(12.0);
            }
        }

        // Life modules: four dense metric tiles when space allows, otherwise 2x2/stacked.
        let life = order(&[
            "daily_routines",
            "wellness_ritual",
            "meal_plan",
            "stock_alerts",
        ]);
        if !life.is_empty() {
            if life.iter().any(|id| size_of(id) == Some(WidgetSize::Full)) {
                for id in &life {
                    self.render_dashboard_widget(ui, id, palette);
                    ui.add_space(12.0);
                }
            } else if ui.available_width() >= 880.0 {
                ui.columns(life.len(), |columns| {
                    for (index, id) in life.iter().enumerate() {
                        self.render_dashboard_widget(&mut columns[index], id, palette);
                    }
                });
                ui.add_space(12.0);
            } else {
                for chunk in life.chunks(2) {
                    if chunk.len() == 2 {
                        ui.columns(2, |columns| {
                            self.render_dashboard_widget(&mut columns[0], chunk[0], palette);
                            self.render_dashboard_widget(&mut columns[1], chunk[1], palette);
                        });
                    } else {
                        self.render_dashboard_widget(ui, chunk[0], palette);
                    }
                    ui.add_space(12.0);
                }
            }
        }

        // Bottom strip: quick capture beside a compact recent-activity table.
        let bottom_left = enabled("quick_capture");
        let bottom_right = enabled("recent_activity");
        if bottom_left && bottom_right {
            let total = ui.available_width();
            if total < 760.0 {
                self.home_quick_capture(ui, palette);
                ui.add_space(12.0);
                self.home_recent_activity(ui, palette);
            } else {
                let gap = 12.0;
                let left_width = ((total - gap) * 0.32).max(240.0);
                let right_width = (total - gap - left_width).max(360.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.vertical(|ui| {
                        ui.set_width(left_width);
                        self.home_quick_capture(ui, palette);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(right_width);
                        self.home_recent_activity(ui, palette);
                    });
                });
            }
        } else if bottom_left {
            self.home_quick_capture(ui, palette);
        } else if bottom_right {
            self.home_recent_activity(ui, palette);
        }
    }

    fn render_widget_row(&mut self, ui: &mut Ui, palette: &Palette, ids: &[&'static str]) {
        match ids {
            [only] => self.render_dashboard_widget(ui, only, palette),
            [left, right] => {
                ui.columns(2, |columns| {
                    self.render_dashboard_widget(&mut columns[0], left, palette);
                    self.render_dashboard_widget(&mut columns[1], right, palette);
                });
            }
            _ => {
                for id in ids {
                    self.render_dashboard_widget(ui, id, palette);
                }
            }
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
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            card_header(ui, palette, "capture", "Quick capture", None);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let button_width = 58.0;
                let field_width = (ui.available_width() - button_width - 8.0).max(120.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.home.quick_capture)
                        .hint_text("Capture a task…")
                        .desired_width(field_width),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    submit = true;
                }
                if ui::chip_button(ui, palette, "+ Add").clicked() {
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

        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "tasks", "Today's tasks", Some("View all")) {
                open_today = true;
            }
            if tasks.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No tasks due today")
                            .size(11.5)
                            .color(palette.muted),
                    );
                    if ui::chip_button(ui, palette, "+ Add task").clicked() {
                        new_task = true;
                    }
                });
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
                let label = format!("{} overdue", overdue);
                if ui::chip_button(ui, palette, &label).clicked() {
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
        let mut open_new_task = false;

        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "→", "Upcoming", Some("View all")) {
                open_upcoming = true;
            }
            if tasks.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No upcoming tasks")
                            .size(11.5)
                            .color(palette.muted),
                    );
                    if ui::chip_button(ui, palette, "+ Add task").clicked() {
                        open_new_task = true;
                    }
                });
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
        if open_new_task {
            self.open_new_task();
        }
    }

    fn home_goal_progress(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_goals = false;
        let mut new_goal = false;
        let goals: Vec<_> = self
            .goal_state
            .goals
            .iter()
            .filter(|goal| goal.status == pcc_life::GoalStatus::Active)
            .take(1)
            .cloned()
            .collect();
        let active_count = self
            .goal_state
            .goals
            .iter()
            .filter(|goal| goal.status == pcc_life::GoalStatus::Active)
            .count();
        let progress = self.goal_state.progress.clone();
        let today = self.current_date;
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "goal", "Goal progress", Some("View goals")) {
                open_goals = true;
            }
            if let Some(goal) = goals.first() {
                let goal_progress = progress.get(&goal.id).copied().unwrap_or_default();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&goal.title)
                            .size(12.5)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if active_count > 1 {
                            ui::pill(
                                ui,
                                &format!("+{} active", active_count - 1),
                                palette.muted,
                                palette.elevated,
                            );
                        }
                        if let Some(target) = goal.target_date {
                            let (label, overdue) = formatting::due_text(target, today);
                            ui::pill(
                                ui,
                                &format!("Target · {label}"),
                                if overdue {
                                    palette.warning
                                } else {
                                    palette.muted
                                },
                                palette.elevated,
                            );
                        }
                    });
                });
                ui.add_space(6.0);
                ui::slim_progress(
                    ui,
                    palette,
                    goal_progress.percent() as f32 / 100.0,
                    palette.amber,
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui::pill(
                        ui,
                        &format!(
                            "{}/{} milestones",
                            goal_progress.milestone_completed, goal_progress.milestone_total
                        ),
                        palette.muted,
                        palette.elevated,
                    );
                    ui::pill(
                        ui,
                        &format!(
                            "{}/{} linked",
                            goal_progress.task_completed, goal_progress.task_total
                        ),
                        palette.muted,
                        palette.elevated,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::chip_button(ui, palette, "+ Set goal").clicked() {
                            new_goal = true;
                        }
                    });
                });
            } else {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui::pill(ui, "0 active", palette.muted, palette.elevated);
                    if ui::chip_button(ui, palette, "+ Set goal").clicked() {
                        new_goal = true;
                    }
                });
            }
        });
        if open_goals {
            self.go_to_goals();
        }
        if new_goal {
            self.open_new_goal();
        }
    }

    fn home_upcoming_events(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_calendar = false;
        let mut open_event = None;
        let mut new_event = false;
        let today = self.current_date;
        let events: Vec<_> = self.calendar.upcoming.iter().take(4).cloned().collect();
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(
                ui,
                palette,
                "calendar",
                "Upcoming events",
                Some("View calendar"),
            ) {
                open_calendar = true;
            }
            if let Some(occurrence) = events.first() {
                let (day_label, _) = formatting::due_text(occurrence.date, today);
                let time = occurrence
                    .event
                    .start_minute
                    .map(|minute| format!("{:02}:{:02} ", minute / 60, minute % 60))
                    .unwrap_or_default();
                let reminder = if occurrence.event.reminder_minutes_before.is_some() {
                    "⏰ "
                } else {
                    ""
                };
                ui.add_space(6.0);
                ui.horizontal(|ui| {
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if events.len() > 1 {
                            ui::pill(
                                ui,
                                &format!("+{} more", events.len() - 1),
                                palette.muted,
                                palette.elevated,
                            );
                        }
                    });
                });
            } else {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No events this week")
                            .size(11.5)
                            .color(palette.muted),
                    );
                    if ui::chip_button(ui, palette, "+ Add event").clicked() {
                        new_event = true;
                    }
                });
            }
        });
        if open_calendar {
            self.go_to_calendar(Some(today));
        }
        if let Some(event) = open_event {
            self.open_event_editor(&event);
        }
        if new_event {
            self.open_new_event(today);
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
        let card = ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "journal", "Journal", Some("Open journal")) {
                open = true;
            }
            match entry {
                Some(entry) if !entry.title.trim().is_empty() || !entry.body.trim().is_empty() => {
                    ui.add_space(6.0);
                    if !entry.title.trim().is_empty() {
                        ui.label(
                            RichText::new(entry.title.trim())
                                .size(12.5)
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
                        .take(110)
                        .collect();
                    if !preview.is_empty() {
                        ui.label(RichText::new(preview).size(11.0).color(palette.muted));
                    }
                }
                _ => {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui::pill(ui, "Not logged today", palette.muted, palette.elevated);
                        if ui::chip_button(ui, palette, "Open journal").clicked() {
                            open = true;
                        }
                    });
                }
            }
        });
        if ui::card_click(ui, &card.response, palette) {
            open = true;
        }
        if open {
            self.go_to_journal(today);
        }
    }

    fn home_active_projects(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_projects = false;
        let mut open_project = None;
        let mut start_timer = None;
        let mut new_project = false;
        let projects: Vec<_> = self
            .projects
            .projects
            .iter()
            .filter(|project| project.status == pcc_life::ProjectStatus::Active)
            .take(4)
            .cloned()
            .collect();
        let running_id = self
            .projects
            .active_session
            .as_ref()
            .map(|session| session.project_id);
        let paused_id = self
            .projects
            .paused_timer
            .as_ref()
            .map(|paused| paused.project_id);
        let timer_busy = running_id.is_some() || paused_id.is_some();
        let card = ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(
                ui,
                palette,
                "projects",
                "Active projects",
                Some("View projects"),
            ) {
                open_projects = true;
            }
            if projects.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No active projects")
                            .size(11.5)
                            .color(palette.muted),
                    );
                    if ui::chip_button(ui, palette, "+ New project").clicked() {
                        new_project = true;
                    }
                });
                return;
            }
            if let Some(project) = projects.first() {
                let completed = project.completed_milestones();
                let total = project.milestones.len();
                ui.add_space(8.0);
                let title = ui.add(
                    Label::new(
                        RichText::new(&project.name)
                            .size(20.0)
                            .color(palette.strong)
                            .strong(),
                    )
                    .sense(Sense::click())
                    .wrap(),
                );
                if title.on_hover_text("Open project").clicked() {
                    open_project = Some(project.id);
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui::pill(
                        ui,
                        &format!("{completed}/{total} milestones"),
                        palette.muted,
                        palette.elevated,
                    );
                    if let Some(target) = project.target_date {
                        ui::pill(
                            ui,
                            &format!("Target · {}", target.format("%d %b %Y")),
                            palette.muted,
                            palette.elevated,
                        );
                    }
                    if running_id == Some(project.id) {
                        ui::pill(ui, "Timer running", palette.accent, palette.accent_soft);
                    } else if paused_id == Some(project.id) {
                        ui::pill(ui, "Paused", palette.warning, palette.elevated);
                    }
                });
                ui.add_space(8.0);
                ui::milestone_track(ui, palette, completed, total, palette.accent);
                ui.add_space(8.0);
                if !timer_busy && ui::chip_button(ui, palette, "Start timer").clicked() {
                    start_timer = Some(project.id);
                }
                if projects.len() > 1 {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(2.0);
                    for extra in projects.iter().skip(1) {
                        ui.add_space(2.0);
                        let extra_title = format!(
                            "{} · {}/{} milestones",
                            extra.name,
                            extra.completed_milestones(),
                            extra.milestones.len()
                        );
                        if ui
                            .add(
                                Label::new(
                                    RichText::new(extra_title).size(11.0).color(palette.muted),
                                )
                                .sense(Sense::click())
                                .truncate(),
                            )
                            .on_hover_text("Open project")
                            .clicked()
                        {
                            open_project = Some(extra.id);
                        }
                    }
                    if self
                        .projects
                        .projects
                        .iter()
                        .filter(|project| project.status == pcc_life::ProjectStatus::Active)
                        .count()
                        > projects.len()
                    {
                        ui.label(
                            RichText::new("More active projects in Projects")
                                .size(10.0)
                                .color(palette.faint),
                        );
                    }
                }
            }
        });
        ui.painter().line_segment(
            [
                egui::pos2(
                    card.response.rect.left() + 12.0,
                    card.response.rect.top() + 1.5,
                ),
                egui::pos2(
                    card.response.rect.right() - 12.0,
                    card.response.rect.top() + 1.5,
                ),
            ],
            Stroke::new(2.0, ui::with_alpha(palette.accent, 225)),
        );
        if open_projects {
            self.go_to_projects(None);
        }
        if let Some(project) = open_project {
            self.go_to_projects(Some(project));
        }
        if let Some(project) = start_timer {
            self.start_project_timer(project);
        }
        if new_project {
            self.open_new_project();
        }
    }

    fn home_wellness(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_wellness = false;
        let mut toggle = None;
        let mut new_routine = false;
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
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "heart", "Wellness", Some("View")) {
                open_wellness = true;
            }
            if routines.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No routines today")
                            .size(11.5)
                            .color(palette.muted),
                    );
                    if ui::chip_button(ui, palette, "+ Routine").clicked() {
                        new_routine = true;
                    }
                });
                return;
            }
            let done = routines
                .iter()
                .filter(|routine| logs.iter().any(|log| log.routine_id == routine.id))
                .count();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{done}/{}", routines.len()))
                        .size(18.0)
                        .color(palette.strong)
                        .strong(),
                );
                ui.label(RichText::new("done").size(10.0).color(palette.faint));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::chip_button(ui, palette, "+ Routine").clicked() {
                        new_routine = true;
                    }
                });
            });
            ui.add_space(2.0);
            for routine in routines.iter().take(3) {
                let mut completed = logs.iter().any(|log| log.routine_id == routine.id);
                ui.add_space(2.0);
                if ui
                    .checkbox(&mut completed, RichText::new(&routine.name).size(11.5))
                    .changed()
                {
                    toggle = Some((routine.id, completed));
                }
            }
            if routines.len() > 3 {
                ui.label(
                    RichText::new(format!("+{} more", routines.len() - 3))
                        .size(10.0)
                        .color(palette.faint),
                );
            }
        });
        if open_wellness {
            self.navigate_to(pcc_core::WELLNESS_MODULE);
        }
        if let Some((routine_id, completed)) = toggle {
            self.set_routine_completed_today(routine_id, completed);
        }
        if new_routine {
            self.open_new_routine();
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
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "timer", "Timer", Some("View projects")) {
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
                    ui.add_space(6.0);
                    if ui
                        .add(
                            Label::new(RichText::new(name).size(12.5).color(palette.text).strong())
                                .sense(Sense::click())
                                .truncate(),
                        )
                        .on_hover_text("Open project")
                        .clicked()
                    {
                        open_project = Some(session.project_id);
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        let pulse = 0.5 + 0.5 * (ui.input(|input| input.time) as f32 * 3.0).sin();
                        ui.painter().circle_filled(
                            dot.center(),
                            3.5,
                            ui::with_alpha(palette.amber, (28.0 + 50.0 * pulse) as u8),
                        );
                        ui.painter().circle_filled(dot.center(), 1.8, palette.amber);
                        ui.label(
                            RichText::new(format!("{hours:02}:{minutes:02}:{seconds:02}"))
                                .size(20.0)
                                .color(palette.amber)
                                .strong()
                                .monospace(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui::chip_button(ui, palette, "Stop").clicked() {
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
                        ui.add_space(6.0);
                        if ui
                            .add(
                                Label::new(
                                    RichText::new(name).size(12.5).color(palette.text).strong(),
                                )
                                .sense(Sense::click())
                                .truncate(),
                            )
                            .on_hover_text("Open project")
                            .clicked()
                        {
                            open_project = Some(paused.project_id);
                        }
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            ui::pill(ui, "Paused", palette.warning, palette.elevated);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui::chip_button(ui, palette, "Discard").clicked() {
                                    discard = true;
                                }
                                if ui::chip_button(ui, palette, "Resume").clicked() {
                                    resume = true;
                                }
                            });
                        });
                    }
                    None => {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui::pill(ui, "Stopped", palette.muted, palette.elevated);
                            if ui::chip_button(ui, palette, "Start from project").clicked() {
                                open_projects = true;
                            }
                        });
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
        let mut new_routine = false;
        let routines = self.wellness.routines.clone();
        let logs = self.wellness.recent_logs.clone();
        let today = self.current_date;
        let dates: Vec<_> = (0..7)
            .rev()
            .map(|offset| today - chrono::Duration::days(offset))
            .collect();
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "rhythm", "Rhythm", Some("View")) {
                open_wellness = true;
            }
            let has_routines = routines.iter().any(|routine| !routine.archived);
            let mut rows: Vec<(chrono::NaiveDate, f32, usize, usize)> = Vec::new();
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
                rows.push((*date, ratio, done, due.len()));
            }
            let active_days = rows.iter().filter(|(_, _, done, _)| *done > 0).count();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui::pill(
                    ui,
                    &format!("{active_days}/7 days"),
                    palette.muted,
                    palette.elevated,
                );
                if !has_routines {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::chip_button(ui, palette, "+ Routine").clicked() {
                            new_routine = true;
                        }
                    });
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                for (date, ratio, done, due) in &rows {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let (dot, response) =
                            ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                        let painter = ui.painter();
                        painter.circle_filled(dot.center(), 5.0, palette.elevated);
                        if *ratio > 0.0 {
                            painter.circle_filled(
                                dot.center(),
                                2.8 + 1.4 * ratio,
                                ui::with_alpha(palette.rose, (150.0 + 90.0 * ratio) as u8),
                            );
                            painter.circle_stroke(
                                dot.center(),
                                5.0,
                                Stroke::new(1.0, ui::with_alpha(palette.rose, 140)),
                            );
                        } else {
                            painter.circle_stroke(
                                dot.center(),
                                5.0,
                                Stroke::new(1.0, palette.border),
                            );
                        }
                        response.on_hover_text(format!(
                            "{} · {}/{} done",
                            date.format("%a %d %b"),
                            done,
                            due
                        ));
                        ui.label(
                            RichText::new(
                                date.format("%a")
                                    .to_string()
                                    .chars()
                                    .take(1)
                                    .collect::<String>(),
                            )
                            .size(9.0)
                            .color(palette.faint),
                        );
                    });
                }
            });
        });
        if open_wellness {
            self.navigate_to(WELLNESS_MODULE);
        }
        if new_routine {
            self.open_new_routine();
        }
    }

    fn home_recent_activity(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open_module: Option<&'static str> = None;
        let mut entries: Vec<RecentActivity> = Vec::new();
        for task in &self.summary.recent_completed_tasks {
            entries.push(RecentActivity {
                when: task.completed_at.unwrap_or(task.updated_at),
                icon: "✓",
                label: task.title.clone(),
                category: "Task",
                module: PLANNING_MODULE,
            });
        }
        for goal in &self.goal_state.goals {
            entries.push(RecentActivity {
                when: goal.completed_at.unwrap_or(goal.updated_at),
                icon: if goal.completed_at.is_some() {
                    "✓"
                } else {
                    "◎"
                },
                label: goal.title.clone(),
                category: "Goal",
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
                label: title,
                category: "Journal",
                module: JOURNAL_MODULE,
            });
        }
        for project in &self.projects.projects {
            entries.push(RecentActivity {
                when: project.updated_at,
                icon: "◈",
                label: project.name.clone(),
                category: "Project",
                module: PROJECTS_MODULE,
            });
        }
        for ingredient in &self.kitchen.ingredients {
            entries.push(RecentActivity {
                when: ingredient.updated_at,
                icon: "◉",
                label: ingredient.name.clone(),
                category: "Kitchen",
                module: KITCHEN_MODULE,
            });
        }
        for recipe in &self.kitchen.recipes {
            entries.push(RecentActivity {
                when: recipe.updated_at,
                icon: "◉",
                label: recipe.name.clone(),
                category: "Kitchen",
                module: KITCHEN_MODULE,
            });
        }
        for supplement in &self.kitchen.supplements {
            entries.push(RecentActivity {
                when: supplement.updated_at,
                icon: "◉",
                label: supplement.name.clone(),
                category: "Kitchen",
                module: KITCHEN_MODULE,
            });
        }
        for item in &self.inventory.items {
            entries.push(RecentActivity {
                when: item.updated_at,
                icon: "▣",
                label: item.name.clone(),
                category: "Inventory",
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
                    label: routine.name.clone(),
                    category: "Wellness",
                    module: WELLNESS_MODULE,
                });
            }
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.when));
        entries.truncate(6);
        ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            card_header(ui, palette, "activity", "Recent activity", None);
            if entries.is_empty() {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("No local activity yet.")
                        .size(11.5)
                        .color(palette.muted),
                );
                return;
            }
            for entry in entries {
                ui.horizontal(|ui| {
                    let (rail, _) = ui.allocate_exact_size(egui::vec2(12.0, 22.0), Sense::hover());
                    let painter = ui.painter();
                    let center = rail.center();
                    painter.line_segment(
                        [
                            egui::pos2(center.x, rail.top()),
                            egui::pos2(center.x, rail.bottom()),
                        ],
                        Stroke::new(1.0, palette.border),
                    );
                    painter.circle_filled(center, 3.2, recent_color(entry.category, palette));
                    let (icon, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                    ui::icons::paint_name(
                        ui.painter(),
                        icon,
                        ui::icons::name_for(entry.icon),
                        palette.faint,
                    );
                    if ui
                        .add(
                            Label::new(RichText::new(entry.label).size(11.5).color(palette.text))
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
                            .size(9.5)
                            .color(palette.faint)
                            .monospace(),
                        );
                        ui::pill(ui, entry.category, palette.muted, palette.elevated);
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
        let card = ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "meal", "Meal plan", Some("Open kitchen")) {
                open = true;
            }
            if entries.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui::pill(ui, "Unplanned", palette.muted, palette.elevated);
                    if ui::chip_button(ui, palette, "Open kitchen").clicked() {
                        open = true;
                    }
                });
                return;
            }
            let mut rows: Vec<_> = entries
                .iter()
                .filter_map(|entry| {
                    let recipe = recipes.iter().find(|recipe| recipe.id == entry.recipe_id)?;
                    let slot = slots.iter().find(|slot| slot.id == entry.slot_id)?;
                    Some((slot.name.clone(), recipe.name.clone()))
                })
                .collect();
            rows.sort();
            ui.add_space(5.0);
            for (slot, recipe) in rows.iter().take(2) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(slot).size(10.0).color(palette.faint));
                    ui.label(RichText::new(recipe).size(11.5).color(palette.text));
                });
            }
            if rows.len() > 2 {
                ui.label(
                    RichText::new(format!("+{} more", rows.len() - 2))
                        .size(10.0)
                        .color(palette.faint),
                );
            }
        });
        if ui::card_click(ui, &card.response, palette) {
            open = true;
        }
        if open {
            self.go_to_kitchen(KitchenTab::MealPlan);
        }
    }

    fn home_stock_alerts(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut open = false;
        let today = self.current_date;
        let is_alert = |ingredient: &pcc_life::Ingredient| {
            ingredient.is_low_stock()
                || ingredient.is_expired(today)
                || ingredient.is_expiring_soon(today, 7)
        };
        let alert_count = self
            .kitchen
            .ingredients
            .iter()
            .filter(|ingredient| is_alert(ingredient))
            .count();
        let low: Vec<_> = self
            .kitchen
            .ingredients
            .iter()
            .filter(|ingredient| is_alert(ingredient))
            .take(2)
            .cloned()
            .collect();
        let card = ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(ui, palette, "pantry", "Pantry", Some("View pantry")) {
                open = true;
            }
            if low.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui::pill(ui, "All good", palette.muted, palette.elevated);
                    if ui::chip_button(ui, palette, "View pantry").clicked() {
                        open = true;
                    }
                });
                return;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui::pill(
                    ui,
                    &format!(
                        "{alert_count} alert{}",
                        if alert_count == 1 { "" } else { "s" }
                    ),
                    palette.warning,
                    palette.elevated,
                );
            });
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
                ui.label(
                    RichText::new(format!(
                        "{} · {} {} · {}",
                        ingredient.name,
                        ingredient.stock_quantity,
                        ingredient.stock_unit,
                        flags.join(", ")
                    ))
                    .size(10.5)
                    .color(if ingredient.is_expired(today) {
                        palette.danger
                    } else {
                        palette.warning
                    }),
                );
            }
            if alert_count > 2 {
                ui.label(
                    RichText::new(format!("+{} more", alert_count - 2))
                        .size(10.0)
                        .color(palette.faint),
                );
            }
        });
        if ui::card_click(ui, &card.response, palette) {
            open = true;
        }
        if open {
            self.go_to_kitchen(KitchenTab::Pantry);
        }
    }

    fn home_task_summary(&mut self, ui: &mut Ui, palette: &Palette, summary: &TaskSummary) {
        let mut open_planning = false;
        let card = ui::hover_card(ui, palette, |ui| {
            ui.set_min_width(ui.available_width());
            if card_header(
                ui,
                palette,
                "overview",
                "Task overview",
                Some("Open Planning"),
            ) {
                open_planning = true;
            }
            ui.add_space(6.0);
            ui.columns(4, |columns| {
                stat(&mut columns[0], "Open", summary.counts.open, palette.strong);
                stat(
                    &mut columns[1],
                    "Due today",
                    summary.counts.due_today,
                    palette.text,
                );
                stat(
                    &mut columns[2],
                    "Overdue",
                    summary.counts.overdue,
                    if summary.counts.overdue > 0 {
                        palette.danger
                    } else {
                        palette.faint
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
        if ui::card_click(ui, &card.response, palette) {
            open_planning = true;
        }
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
        if ui::card_title_clickable(ui, palette, icon, title).clicked() {
            clicked = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(action) = action
                && ui::text_link(ui, palette, action).clicked()
            {
                clicked = true;
            }
        });
    });
    clicked
}

fn recent_color(category: &str, palette: &Palette) -> egui::Color32 {
    match category {
        "Task" | "Project" => palette.accent,
        "Goal" => palette.amber,
        "Journal" => palette.indigo,
        "Kitchen" => palette.coral,
        "Inventory" => palette.sky,
        "Wellness" => palette.rose,
        _ => palette.accent,
    }
}

fn stat(ui: &mut Ui, label: &str, value: u32, color: egui::Color32) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(value.to_string())
                .size(20.0)
                .color(color)
                .strong()
                .monospace(),
        );
        ui.label(
            RichText::new(label)
                .size(10.0)
                .color(ui.visuals().weak_text_color()),
        );
    });
}
