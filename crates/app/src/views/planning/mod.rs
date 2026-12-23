//! Planning module: task views, filters and the task list.

mod goals;
mod task_row;

use eframe::egui::{self, Align, ComboBox, Layout, Margin, RichText, ScrollArea, TextEdit, Ui};
use pcc_life::{GoalHorizon, GoalStatusFilter};
use pcc_tasks::TaskPriority;

use crate::app::PccApp;
use crate::formatting;
use crate::organizer::OrganizerState;
use crate::state::{PlanningMode, PlanningView};
use crate::theme::Palette;
use crate::ui;
use task_row::{TaskRowAction, task_row};

const FIXED_VIEWS: [PlanningView; 6] = [
    PlanningView::AllOpen,
    PlanningView::Today,
    PlanningView::ThisWeek,
    PlanningView::Upcoming,
    PlanningView::Overdue,
    PlanningView::Completed,
];

impl PccApp {
    pub(crate) fn planning_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let mut selected_view = None;
        let mut open_organizer = false;
        let mut mode = self.planning.mode;
        let goal_status = self.goal_state.status_filter;
        let mut goal_horizon = self.goal_state.horizon_filter;
        let mut selected_goal_status = None;
        let mut selected_saved_view = None;
        let mut save_current_view = false;
        let mut delete_saved_view = None;

        let lists = self.summary.lists.clone();
        let counts = self.summary.counts;
        let current_view = self.planning.view;
        let saved_views = self.planning.saved_views.clone();
        let goal_counts = [
            (
                GoalStatusFilter::Active,
                self.goal_state
                    .goals
                    .iter()
                    .filter(|goal| goal.status == pcc_life::GoalStatus::Active)
                    .count() as u32,
            ),
            (
                GoalStatusFilter::Completed,
                self.goal_state
                    .goals
                    .iter()
                    .filter(|goal| goal.status == pcc_life::GoalStatus::Completed)
                    .count() as u32,
            ),
            (
                GoalStatusFilter::Archived,
                self.goal_state
                    .goals
                    .iter()
                    .filter(|goal| goal.status == pcc_life::GoalStatus::Archived)
                    .count() as u32,
            ),
            (GoalStatusFilter::All, self.goal_state.goals.len() as u32),
        ];

        egui::Panel::left("planning_view_sidebar")
            .resizable(false)
            .exact_size(188.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(0, 0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut mode, PlanningMode::Tasks, "Tasks");
                    ui.selectable_value(&mut mode, PlanningMode::Goals, "Goals");
                });
                ui.add_space(10.0);

                if mode == PlanningMode::Goals {
                    ui::section_label(ui, &palette, "Status");
                    for (filter, label, count) in [
                        (GoalStatusFilter::Active, "Active", goal_counts[0].1),
                        (GoalStatusFilter::Completed, "Completed", goal_counts[1].1),
                        (GoalStatusFilter::Archived, "Archived", goal_counts[2].1),
                        (GoalStatusFilter::All, "All goals", goal_counts[3].1),
                    ] {
                        if ui::filter_item(ui, &palette, label, Some(count), goal_status == filter)
                            .clicked()
                        {
                            selected_goal_status = Some(filter);
                        }
                    }

                    ui.add_space(12.0);
                    ui::section_label(ui, &palette, "Horizon");
                    for (value, label) in [
                        (None, "Any horizon"),
                        (Some(GoalHorizon::ShortTerm), "Short-term"),
                        (Some(GoalHorizon::LongTerm), "Long-term"),
                    ] {
                        if ui.selectable_label(goal_horizon == value, label).clicked() {
                            goal_horizon = value;
                        }
                    }
                } else {
                    ui::section_label(ui, &palette, "Views");
                    let nav_height = (ui.available_height() - 44.0).max(140.0);
                    ScrollArea::vertical()
                        .id_salt("planning_view_scroll")
                        .max_height(nav_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for view in FIXED_VIEWS {
                                let label = view.label(&lists);
                                if ui::filter_item(
                                    ui,
                                    &palette,
                                    &label,
                                    view.count(&counts),
                                    current_view == view,
                                )
                                .clicked()
                                {
                                    selected_view = Some(view);
                                }
                            }

                            ui.add_space(12.0);
                            ui::section_label(ui, &palette, "Lists");
                            for list in &lists {
                                let view = PlanningView::List(list.id);
                                let color = ui::parse_hex_color(&list.color, palette.accent);
                                if ui::filter_item_with_dot(
                                    ui,
                                    &palette,
                                    &list.name,
                                    None,
                                    current_view == view,
                                    Some(color),
                                )
                                .clicked()
                                {
                                    selected_view = Some(view);
                                }
                            }

                            ui.add_space(12.0);
                            ui::section_label(ui, &palette, "Saved views");
                            if saved_views.is_empty() {
                                ui.label(
                                    RichText::new("No saved views yet.")
                                        .size(10.5)
                                        .color(palette.muted),
                                );
                            }
                            let current_filter = self.planning.effective_filter();
                            for saved in &saved_views {
                                let selected = saved.filter() == current_filter;
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(selected, &saved.name).clicked() {
                                        selected_saved_view = Some(saved.clone());
                                    }
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("Delete saved view")
                                        .clicked()
                                    {
                                        delete_saved_view = Some(saved.clone());
                                    }
                                });
                            }
                            if ui
                                .small_button("+ Save current view")
                                .on_hover_text(
                                    "Save the current base view, search and optional filters",
                                )
                                .clicked()
                            {
                                save_current_view = true;
                            }
                        });

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Manage lists, categories & tags")
                                    .size(11.0)
                                    .color(palette.muted),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        open_organizer = true;
                    }
                }
            });

        if mode != self.planning.mode {
            self.planning.mode = mode;
        }
        if let Some(saved) = selected_saved_view {
            self.apply_saved_view(&saved);
        }
        if save_current_view {
            self.open_saved_view_editor();
        }
        if let Some(saved) = delete_saved_view {
            self.ask_delete_saved_view(&saved);
        }
        if let Some(status) = selected_goal_status {
            self.goal_state.status_filter = status;
        }
        if goal_horizon != self.goal_state.horizon_filter {
            self.goal_state.horizon_filter = goal_horizon;
        }
        if let Some(view) = selected_view {
            self.planning.view = view;
            self.planning.loaded_key = None;
            self.ensure_data();
        }
        if open_organizer {
            self.organizer = Some(OrganizerState::default());
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(18, 0)))
            .show(ui, |ui| match self.planning.mode {
                PlanningMode::Tasks => self.planning_main(ui, &palette),
                PlanningMode::Goals => self.goals_main(ui, &palette),
            });
    }

    fn planning_main(&mut self, ui: &mut Ui, palette: &Palette) {
        let title = self.planning.view.label(&self.summary.lists);
        let task_count = self.planning.tasks.len();
        let count_text = formatting::count_label(task_count, "task", "tasks");
        let has_filters = self.planning.has_optional_filters();
        let mut new_task = false;
        let mut clear_filters = false;
        let mut toggle_bulk_mode = false;
        let mut bulk_clear = false;
        let mut bulk_complete = false;
        let mut bulk_reopen = false;
        let mut bulk_delete = false;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(21.0).color(palette.text).strong());
                ui.label(
                    RichText::new(if has_filters {
                        format!("{count_text} matching")
                    } else {
                        count_text
                    })
                    .size(11.5)
                    .color(palette.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "+ New task").clicked() {
                    new_task = true;
                }
                if ui::secondary_button(
                    ui,
                    if self.planning.bulk_mode {
                        "Done selecting"
                    } else {
                        "Select"
                    },
                )
                .clicked()
                {
                    toggle_bulk_mode = true;
                }
            });
        });
        ui.add_space(12.0);

        let categories = self.summary.categories.clone();
        let tags = self.summary.tags.clone();

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.planning.search)
                    .hint_text("Search tasks…")
                    .desired_width(230.0),
            );

            if !categories.is_empty() {
                let selected = self
                    .planning
                    .category_filter
                    .and_then(|id| {
                        categories
                            .iter()
                            .find(|category| category.id == id)
                            .map(|category| category.name.clone())
                    })
                    .unwrap_or_else(|| "All categories".to_owned());
                ComboBox::from_id_salt("planning_category_filter")
                    .selected_text(selected)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.planning.category_filter,
                            None,
                            "All categories",
                        );
                        for category in &categories {
                            ui.selectable_value(
                                &mut self.planning.category_filter,
                                Some(category.id),
                                category.name.as_str(),
                            );
                        }
                    });
            }

            let selected_priority = self
                .planning
                .priority_filter
                .map(TaskPriority::label)
                .unwrap_or("All priorities");
            ComboBox::from_id_salt("planning_priority_filter")
                .selected_text(selected_priority)
                .width(130.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.planning.priority_filter, None, "All priorities");
                    for priority in TaskPriority::ALL {
                        ui.selectable_value(
                            &mut self.planning.priority_filter,
                            Some(priority),
                            priority.label(),
                        );
                    }
                });

            if !tags.is_empty() {
                let selected_tag = self
                    .planning
                    .tag_filter
                    .clone()
                    .unwrap_or_else(|| "All tags".to_owned());
                ComboBox::from_id_salt("planning_tag_filter")
                    .selected_text(selected_tag)
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.planning.tag_filter, None, "All tags");
                        for tag in &tags {
                            ui.selectable_value(
                                &mut self.planning.tag_filter,
                                Some(tag.clone()),
                                tag.as_str(),
                            );
                        }
                    });
            }

            if has_filters && ui.small_button("Clear filters").clicked() {
                clear_filters = true;
            }
        });

        if self.planning.bulk_mode {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} selected", self.planning.bulk_selected.len()))
                        .size(11.5)
                        .color(palette.text)
                        .strong(),
                );
                let selected = !self.planning.bulk_selected.is_empty();
                if ui
                    .add_enabled(selected, egui::Button::new("Complete"))
                    .clicked()
                {
                    bulk_complete = true;
                }
                if ui
                    .add_enabled(selected, egui::Button::new("Reopen"))
                    .clicked()
                {
                    bulk_reopen = true;
                }
                if ui
                    .add_enabled(
                        selected,
                        egui::Button::new(RichText::new("Delete").color(palette.danger)),
                    )
                    .clicked()
                {
                    bulk_delete = true;
                }
                if selected && ui.small_button("Clear").clicked() {
                    bulk_clear = true;
                }
            });
        }
        ui.add_space(10.0);

        let tasks = self.planning.tasks.clone();
        let categories = self.summary.categories.clone();
        let mut row_actions = Vec::new();
        let mut empty_new_task = false;

        ScrollArea::vertical()
            .id_salt("planning_task_scroll")
            .auto_shrink([false, false])
            .max_height(ui.available_height().max(160.0))
            .show(ui, |ui| {
                if tasks.is_empty() {
                    let (empty_title, empty_body) =
                        empty_state_text(self.planning.view, has_filters);
                    ui::card(palette).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui::empty_state(ui, palette, "✓", empty_title, empty_body);
                        ui.vertical_centered(|ui| {
                            if has_filters {
                                if ui::secondary_button(ui, "Clear filters").clicked() {
                                    clear_filters = true;
                                }
                            } else if ui::primary_button(ui, palette, "Create a task").clicked() {
                                empty_new_task = true;
                            }
                        });
                        ui.add_space(6.0);
                    });
                } else {
                    ui::card(palette).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for (index, task) in tasks.iter().enumerate() {
                            let action = task_row(
                                ui,
                                task,
                                palette,
                                &categories,
                                self.current_date,
                                self.planning.bulk_mode,
                                self.planning.bulk_selected.contains(&task.id),
                            );
                            if !matches!(action, TaskRowAction::None) {
                                row_actions.push(action);
                            }
                            if index + 1 < tasks.len() {
                                ui.add_space(3.0);
                                ui.separator();
                                ui.add_space(3.0);
                            }
                        }
                    });
                }

                ui.add_space(14.0);
                ui.label(
                    RichText::new(
                        "Goals and milestones are in the Goals tab. Lists, categories and shared tags can be managed from the sidebar.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
            });

        if clear_filters {
            self.planning.clear_optional_filters();
            self.planning.loaded_key = None;
            self.ensure_data();
        }
        if new_task || empty_new_task {
            self.open_new_task();
        }
        if toggle_bulk_mode {
            if self.planning.bulk_mode {
                self.planning.bulk_mode = false;
                self.planning.bulk_selected.clear();
            } else {
                self.planning.bulk_mode = true;
                self.planning.bulk_selected.clear();
            }
        }
        if bulk_clear {
            self.planning.bulk_selected.clear();
        }
        if bulk_complete {
            self.bulk_set_tasks_completed(true);
        }
        if bulk_reopen {
            self.bulk_set_tasks_completed(false);
        }
        if bulk_delete {
            self.ask_bulk_delete_tasks();
        }
        for action in row_actions {
            match action {
                TaskRowAction::None => {}
                TaskRowAction::Toggle { id, completed } => {
                    self.set_task_completed(id, completed);
                }
                TaskRowAction::Select { id, selected } => {
                    if selected {
                        self.planning.bulk_selected.insert(id);
                    } else {
                        self.planning.bulk_selected.remove(&id);
                    }
                }
                TaskRowAction::Open(task) => self.open_editor_for(&task),
                TaskRowAction::Delete(task) => self.ask_delete_task(&task),
            }
        }
    }
}

fn empty_state_text(view: PlanningView, has_filters: bool) -> (&'static str, &'static str) {
    if has_filters {
        return (
            "No matching tasks",
            "Try a different phrase, or clear one of the filters above.",
        );
    }
    match view {
        PlanningView::AllOpen => (
            "No open tasks",
            "Create a task or use Quick capture on Home to get started.",
        ),
        PlanningView::Today => (
            "Nothing due today",
            "Enjoy the space, or add a task for today.",
        ),
        PlanningView::ThisWeek => (
            "Nothing due this week",
            "Tasks with a due date in this calendar week will appear here.",
        ),
        PlanningView::Upcoming => (
            "Nothing coming up",
            "Tasks dated after today will appear here.",
        ),
        PlanningView::Overdue => (
            "No overdue tasks",
            "Everything with a past due date has been completed or moved.",
        ),
        PlanningView::Completed => (
            "No completed tasks yet",
            "Completed tasks remain in this local history for later review.",
        ),
        PlanningView::List(_) => (
            "This list is empty",
            "Add a task to this list, or move one here from its editor.",
        ),
    }
}
