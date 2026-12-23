//! Projects workspace: records, milestones, timers, tasks, notes and Git inspection.

use std::time::Duration as StdDuration;

use chrono::{DateTime, Utc};
use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Sense, Ui};
use pcc_life::{
    Project, ProjectId, ProjectMilestone, ProjectMilestoneId, ProjectSession, ProjectStatus,
};
use pcc_tasks::Task;

use crate::app::PccApp;
use crate::state::ProjectGitState;
use crate::theme::Palette;
use crate::ui;
use crate::views::journal::markdown_preview;

#[derive(Default)]
struct ProjectActions {
    select: Option<ProjectId>,
    new_project: bool,
    edit: Option<Project>,
    delete: Option<Project>,
    status: Option<ProjectStatus>,
    add_milestone: bool,
    edit_milestone: Option<ProjectMilestone>,
    delete_milestone: Option<ProjectMilestone>,
    toggle_milestone: Option<(ProjectMilestoneId, bool)>,
    open_task: Option<Task>,
    start_timer: bool,
    stop_timer: Option<pcc_life::ProjectSessionId>,
    pause_timer: Option<pcc_life::ProjectSessionId>,
    resume_timer: bool,
    discard_paused_timer: bool,
    edit_session: Option<ProjectSession>,
    inspect_git: bool,
    view_wrapup: bool,
}

impl PccApp {
    pub(crate) fn projects_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let ctx = ui.ctx().clone();
        let mut actions = ProjectActions::default();
        let search = self.projects.search.trim().to_lowercase();
        let listed: Vec<Project> = self
            .projects
            .projects
            .iter()
            .filter(|project| {
                self.projects
                    .status_filter
                    .is_none_or(|status| project.status == status)
                    && (search.is_empty()
                        || project.name.to_lowercase().contains(&search)
                        || project.description.to_lowercase().contains(&search))
            })
            .cloned()
            .collect();
        let selected = self
            .projects
            .selected_id
            .and_then(|id| {
                self.projects
                    .projects
                    .iter()
                    .find(|project| project.id == id)
            })
            .cloned();
        let selected_for_view = selected.clone();

        egui::Panel::left("project_list_panel")
            .resizable(false)
            .exact_size(285.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Projects")
                            .size(19.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New").clicked() {
                            actions.new_project = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.projects.search)
                        .hint_text("Search projects…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                egui::ComboBox::from_id_salt("project_status_filter")
                    .selected_text(
                        self.projects
                            .status_filter
                            .map(ProjectStatus::label)
                            .unwrap_or("All statuses"),
                    )
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.projects.status_filter, None, "All statuses");
                        for status in ProjectStatus::ALL {
                            ui.selectable_value(
                                &mut self.projects.status_filter,
                                Some(status),
                                status.label(),
                            );
                        }
                    });
                ui.add_space(8.0);
                ScrollArea::vertical()
                    .id_salt("project_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if listed.is_empty() {
                            ui.label(
                                RichText::new(if self.projects.projects.is_empty() {
                                    "No projects yet. Create one to start tracking work."
                                } else {
                                    "No projects match this view."
                                })
                                .size(11.0)
                                .color(palette.muted),
                            );
                        }
                        for project in &listed {
                            let selected_row = self.projects.selected_id == Some(project.id);
                            let label = format!("{}  ·  {}", project.name, project.status.label());
                            let response = ui.add(
                                egui::Button::new(RichText::new(label).size(11.5).color(
                                    if selected_row {
                                        palette.accent
                                    } else {
                                        palette.text
                                    },
                                ))
                                .frame(selected_row)
                                .fill(if selected_row {
                                    palette.accent_soft
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .corner_radius(egui::CornerRadius::same(6))
                                .min_size(egui::vec2(ui.available_width(), 30.0)),
                            );
                            if response.clicked() {
                                actions.select = Some(project.id);
                            }
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)))
            .show(ui, |ui| {
                let Some(project) = selected_for_view else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.label(
                            RichText::new("Project workspace")
                                .size(24.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Create a local project to track milestones, tasks, focused sessions and read-only Git activity.",
                            )
                            .size(12.5)
                            .color(palette.muted),
                        );
                        ui.add_space(14.0);
                        if ui::primary_button(ui, &palette, "+ New project").clicked() {
                            actions.new_project = true;
                        }
                    });
                    return;
                };
                let sessions = self.projects.sessions.clone();
                let active_session = self.projects.active_session.clone();
                let paused_timer = self.projects.paused_timer.clone();
                let linked_tasks = self.projects.linked_tasks.clone();
                let wrapup = self.projects.wrapup.clone();
                let git = self.projects.git.clone();
                if active_session.is_some() {
                    ctx.request_repaint_after(StdDuration::from_secs(1));
                }

                header(ui, &palette, &project, &mut actions);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if project.description.trim().is_empty() {
                        "No description yet."
                    } else {
                        project.description.as_str()
                    })
                    .size(12.5)
                    .color(if project.description.trim().is_empty() {
                        palette.muted
                    } else {
                        palette.text
                    }),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    metadata(ui, &palette, "Start", project.start_date.map(|date| date.format("%d %b %Y").to_string()));
                    metadata(ui, &palette, "Target", project.target_date.map(|date| date.format("%d %b %Y").to_string()));
                    metadata(
                        ui,
                        &palette,
                        "Milestones",
                        Some(format!(
                            "{}/{}",
                            project.completed_milestones(),
                            project.milestones.len()
                        )),
                    );
                    metadata(ui, &palette, "Tasks", Some(linked_tasks.len().to_string()));
                    metadata(
                        ui,
                        &palette,
                        "Tracked",
                        Some(format_duration_short(total_tracked(
                            &sessions,
                            &active_session,
                            project.id,
                        ))),
                    );
                    if let Some(completed_at) = project.completed_at {
                        metadata(
                            ui,
                            &palette,
                            "Completed",
                            Some(
                                completed_at
                                    .with_timezone(&chrono::Local)
                                    .format("%d %b %Y")
                                    .to_string(),
                            ),
                        );
                    }
                });
                ui.add_space(10.0);

                timer_card(
                    ui,
                    &palette,
                    &project,
                    active_session.as_ref(),
                    paused_timer.as_ref(),
                    &self.projects.projects,
                    &mut actions,
                );
                ui.add_space(8.0);
                git_card(
                    ui,
                    &palette,
                    &project,
                    git.as_ref().filter(|git| git.project_id == project.id),
                    self.projects.git_job.as_ref().map(|job| job.project_id),
                    &mut actions,
                );
                if let Some(wrapup) = &wrapup {
                    ui.add_space(8.0);
                    wrapup_card(ui, &palette, wrapup, &mut actions);
                }
                ui.add_space(8.0);

                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        milestones_card(
                            ui,
                            &palette,
                            &project,
                            &mut actions,
                        );
                        ui.add_space(8.0);
                        tasks_card(ui, &palette, &project, &linked_tasks, &mut actions);
                    });
                    columns[1].vertical(|ui| {
                        session_card(ui, &palette, &sessions, &active_session, &mut actions);
                        ui.add_space(8.0);
                        ui::card(&palette).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("Notes")
                                    .size(12.0)
                                    .color(palette.text)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            if project.notes.trim().is_empty() {
                                ui.label(
                                    RichText::new("No project notes yet. Edit the project to add Markdown notes.")
                                        .size(11.0)
                                        .color(palette.muted),
                                );
                            } else {
                                markdown_preview(ui, &project.notes, &palette);
                            }
                        });
                    });
                });
                ui.add_space(16.0);
            });

        if actions.new_project {
            self.open_new_project();
        }
        if let Some(project) = actions.select {
            self.select_project(project);
        }
        if let Some(project) = actions.edit {
            self.open_project_editor(&project);
        }
        if let Some(project) = actions.delete {
            self.ask_delete_project(&project);
        }
        if let Some(status) = actions.status
            && let Some(project) = selected.as_ref()
        {
            self.set_project_status(project.id, status);
        }
        if actions.add_milestone
            && let Some(project) = selected.as_ref()
        {
            self.open_project_milestone_editor(project.id);
        }
        if let Some(milestone) = actions.edit_milestone {
            self.open_project_milestone_edit(&milestone);
        }
        if let Some(milestone) = actions.delete_milestone {
            self.ask_delete_project_milestone(&milestone);
        }
        if let Some((milestone_id, completed)) = actions.toggle_milestone {
            self.set_project_milestone_completed(milestone_id, completed);
        }
        if let Some(task) = actions.open_task {
            self.open_editor_for(&task);
        }
        if actions.start_timer
            && let Some(project) = selected.as_ref()
        {
            self.start_project_timer(project.id);
        }
        if let Some(session_id) = actions.stop_timer {
            self.stop_project_timer(session_id);
        }
        if let Some(session_id) = actions.pause_timer {
            self.pause_project_timer(session_id);
        }
        if actions.resume_timer {
            self.resume_project_timer();
        }
        if actions.discard_paused_timer {
            self.discard_paused_project_timer();
        }
        if let Some(session) = actions.edit_session {
            self.open_session_editor(&session);
        }
        if actions.view_wrapup
            && let Some(wrapup) = self.projects.wrapup.clone()
        {
            self.open_project_wrapup(wrapup);
        }
        if actions.inspect_git
            && let Some(project) = selected.as_ref()
        {
            self.start_git_inspection(&ctx, project.id);
        }
    }
}

fn wrapup_card(
    ui: &mut Ui,
    palette: &Palette,
    wrapup: &pcc_life::ProjectWrapUp,
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Wrap-up")
                        .size(12.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.label(
                    RichText::new(format!(
                        "Frozen on {}. Later edits do not change this snapshot.",
                        wrapup
                            .completed_at
                            .with_timezone(&chrono::Local)
                            .format("%d %b %Y")
                    ))
                    .size(10.0)
                    .color(palette.faint),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::chip_button(ui, palette, "View wrap-up").clicked() {
                    actions.view_wrapup = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            metric(
                ui,
                palette,
                "Tracked",
                &format_duration_short(chrono::Duration::seconds(wrapup.total_seconds)),
            );
            metric(ui, palette, "Sessions", &wrapup.session_count.to_string());
            metric(ui, palette, "Active days", &wrapup.active_days.to_string());
            metric(
                ui,
                palette,
                "Milestones",
                &format!(
                    "{}/{}",
                    wrapup.milestones_completed, wrapup.milestones_total
                ),
            );
            metric(
                ui,
                palette,
                "Tasks",
                &format!("{}/{}", wrapup.tasks_completed, wrapup.tasks_total),
            );
        });
    });
}

fn metric(ui: &mut Ui, palette: &Palette, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(9.5).color(palette.faint));
        ui.label(RichText::new(value).size(11.5).color(palette.text).strong());
    });
    ui.add_space(12.0);
}

fn header(ui: &mut Ui, palette: &Palette, project: &Project, actions: &mut ProjectActions) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&project.name)
                    .size(21.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.horizontal(|ui| {
                ui::pill(
                    ui,
                    project.status.label(),
                    project_status_color(project.status, palette),
                    palette.elevated,
                );
                if let Some(target) = project.target_date {
                    ui.label(
                        RichText::new(format!("Target {}", target.format("%d %b %Y")))
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Delete").clicked() {
                actions.delete = Some(project.clone());
            }
            if ui.small_button("Edit").clicked() {
                actions.edit = Some(project.clone());
            }
            let mut status = project.status;
            egui::ComboBox::from_id_salt("project_detail_status")
                .selected_text(status.label())
                .show_ui(ui, |ui| {
                    for option in ProjectStatus::ALL {
                        ui.selectable_value(&mut status, option, option.label());
                    }
                });
            if status != project.status {
                actions.status = Some(status);
            }
        });
    });
}

fn metadata(ui: &mut Ui, palette: &Palette, label: &str, value: Option<String>) {
    ui.label(
        RichText::new(format!(
            "{label}: {}",
            value.unwrap_or_else(|| "—".to_owned())
        ))
        .size(11.0)
        .color(palette.muted),
    );
}

fn timer_card(
    ui: &mut Ui,
    palette: &Palette,
    project: &Project,
    active_session: Option<&ProjectSession>,
    paused_timer: Option<&pcc_life::PausedProjectTimer>,
    projects: &[Project],
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Focus timer")
                    .size(12.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.with_layout(
                Layout::right_to_left(Align::Center),
                |ui| match active_session {
                    Some(session) if session.project_id == project.id => {
                        if ui::secondary_button(ui, "Stop timer").clicked() {
                            actions.stop_timer = Some(session.id);
                        }
                        if ui.small_button("Pause").clicked() {
                            actions.pause_timer = Some(session.id);
                        }
                        ui.label(
                            RichText::new(format!(
                                "Running · {}",
                                format_elapsed(session, none_now())
                            ))
                            .size(12.0)
                            .color(palette.accent)
                            .strong(),
                        );
                    }
                    Some(session) => {
                        let other = projects
                            .iter()
                            .find(|project| project.id == session.project_id)
                            .map(|project| project.name.as_str())
                            .unwrap_or("another project");
                        ui.label(
                            RichText::new(format!(
                                "Timer running on {other}. Stop it there before starting another."
                            ))
                            .size(11.0)
                            .color(palette.muted),
                        );
                    }
                    None => {
                        if let Some(paused) = paused_timer
                            && paused.project_id == project.id
                        {
                            if ui::secondary_button(ui, "Discard paused timer").clicked() {
                                actions.discard_paused_timer = true;
                            }
                            if ui::primary_button(ui, palette, "Resume").clicked() {
                                actions.resume_timer = true;
                            }
                            ui.label(
                                RichText::new(format!(
                                    "Paused · since {}",
                                    paused
                                        .paused_at
                                        .with_timezone(&chrono::Local)
                                        .format("%d %b, %H:%M")
                                ))
                                .size(11.0)
                                .color(palette.warning),
                            );
                        } else if let Some(paused) = paused_timer {
                            let other = projects
                                .iter()
                                .find(|project| project.id == paused.project_id)
                                .map(|project| project.name.as_str())
                                .unwrap_or("another project");
                            ui.label(
                                RichText::new(format!(
                                    "Timer paused on {other}. Resume or discard it there."
                                ))
                                .size(11.0)
                                .color(palette.muted),
                            );
                        } else if ui::primary_button(ui, palette, "Start timer").clicked() {
                            actions.start_timer = true;
                        }
                    }
                },
            );
        });
    });
}

fn git_card(
    ui: &mut Ui,
    palette: &Palette,
    project: &Project,
    git: Option<&ProjectGitState>,
    running_for: Option<ProjectId>,
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Git · read only")
                    .size(12.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if project.repo_path.trim().is_empty() {
                    ui.label(
                        RichText::new("No repository path")
                            .size(11.0)
                            .color(palette.muted),
                    );
                } else {
                    if running_for == Some(project.id) || git.is_some_and(|git| git.loading) {
                        ui.spinner();
                    } else if ui.small_button("Inspect Git").clicked() {
                        actions.inspect_git = true;
                    }
                }
            });
        });
        if project.repo_path.trim().is_empty() {
            return;
        }
        ui.label(
            RichText::new(project.repo_path.trim())
                .size(10.5)
                .monospace()
                .color(palette.muted),
        );
        if let Some(git) = git {
            if let Some(error) = &git.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(11.0).color(palette.danger));
            } else if let Some(inspection) = &git.inspection {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Branch {}", inspection.branch))
                            .size(11.0)
                            .color(palette.text)
                            .strong(),
                    );
                    if let Some(head) = &inspection.head {
                        ui.label(
                            RichText::new(format!("HEAD {head}"))
                                .size(11.0)
                                .color(palette.muted),
                        );
                    }
                    ui.label(
                        RichText::new(if inspection.is_clean() {
                            "Clean".to_owned()
                        } else {
                            format!("{} changed", inspection.changes)
                        })
                        .size(11.0)
                        .color(if inspection.is_clean() {
                            palette.success
                        } else {
                            palette.warning
                        }),
                    );
                    if inspection.ahead > 0 || inspection.behind > 0 {
                        ui.label(
                            RichText::new(format!("↑{} ↓{}", inspection.ahead, inspection.behind))
                                .size(11.0)
                                .color(palette.muted),
                        );
                    }
                });
                if inspection.recent_commits.is_empty() {
                    ui.label(
                        RichText::new("No commits yet.")
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                for commit in &inspection.recent_commits {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}  {}  {}",
                                commit.short_hash, commit.date, commit.subject
                            ))
                            .size(10.5)
                            .color(palette.text),
                        )
                        .truncate(),
                    );
                }
            }
        } else if running_for == Some(project.id) {
            ui.label(
                RichText::new("Inspecting repository…")
                    .size(11.0)
                    .color(palette.muted),
            );
        }
    });
}

fn milestones_card(
    ui: &mut Ui,
    palette: &Palette,
    project: &Project,
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Milestones")
                    .size(12.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("+ Milestone").clicked() {
                    actions.add_milestone = true;
                }
            });
        });
        if project.milestones.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("No milestones yet. Add a checkpoint for this project.")
                    .size(11.0)
                    .color(palette.muted),
            );
            return;
        }
        for milestone in &project.milestones {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let mut completed = milestone.is_completed();
                if ui.checkbox(&mut completed, "").changed() {
                    actions.toggle_milestone = Some((milestone.id, completed));
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new(&milestone.title).size(12.0).color(
                        if milestone.is_completed() {
                            palette.muted
                        } else {
                            palette.text
                        },
                    ));
                    let mut detail = Vec::new();
                    if let Some(due) = milestone.due_date {
                        detail.push(format!("due {}", due.format("%d %b %Y")));
                    }
                    if !milestone.notes.trim().is_empty() {
                        detail.push(milestone.notes.trim().to_owned());
                    }
                    if !detail.is_empty() {
                        ui.label(
                            RichText::new(detail.join(" · "))
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text("Delete milestone")
                        .clicked()
                    {
                        actions.delete_milestone = Some(milestone.clone());
                    }
                    if ui.small_button("Edit").clicked() {
                        actions.edit_milestone = Some(milestone.clone());
                    }
                });
            });
        }
    });
}

fn tasks_card(
    ui: &mut Ui,
    palette: &Palette,
    _project: &Project,
    tasks: &[Task],
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Linked tasks")
                    .size(12.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", tasks.len()))
                        .size(11.0)
                        .color(palette.muted),
                );
            });
        });
        if tasks.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "No linked tasks. Assign a task to this project from the task editor.",
                )
                .size(11.0)
                .color(palette.muted),
            );
            return;
        }
        for task in tasks {
            ui.add_space(5.0);
            if ui
                .add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{}  ·  {}",
                            if task.completed_at.is_some() {
                                "✓"
                            } else {
                                "○"
                            },
                            task.title
                        ))
                        .size(11.5)
                        .color(if task.completed_at.is_some() {
                            palette.muted
                        } else {
                            palette.text
                        }),
                    )
                    .sense(Sense::click())
                    .truncate(),
                )
                .on_hover_text("Open task")
                .clicked()
            {
                actions.open_task = Some(task.clone());
            }
        }
    });
}

fn session_card(
    ui: &mut Ui,
    palette: &Palette,
    sessions: &[ProjectSession],
    active_session: &Option<ProjectSession>,
    actions: &mut ProjectActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Work sessions")
                .size(12.0)
                .color(palette.text)
                .strong(),
        );
        if sessions.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("No focus sessions recorded yet.")
                    .size(11.0)
                    .color(palette.muted),
            );
            return;
        }
        for session in sessions.iter().take(8) {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let started = session
                        .started_at
                        .with_timezone(&chrono::Local)
                        .format("%d %b, %H:%M")
                        .to_string();
                    ui.label(RichText::new(started).size(11.0).color(palette.text));
                    if !session.note.trim().is_empty() {
                        ui.label(
                            RichText::new(session.note.trim())
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(duration) = session.duration() {
                        if ui.small_button("Edit").clicked() {
                            actions.edit_session = Some(session.clone());
                        }
                        ui.label(
                            RichText::new(format_duration_short(duration))
                                .size(11.0)
                                .color(palette.muted),
                        );
                    } else {
                        if ui.small_button("Stop").clicked()
                            && active_session
                                .as_ref()
                                .is_some_and(|active| active.id == session.id)
                        {
                            actions.stop_timer = Some(session.id);
                        }
                        ui.label(RichText::new("running").size(11.0).color(palette.accent));
                    }
                });
            });
        }
        if sessions.len() > 8 {
            ui.label(
                RichText::new(format!("+{} older sessions", sessions.len() - 8))
                    .size(10.5)
                    .color(palette.muted),
            );
        }
    });
}

fn total_tracked(
    sessions: &[ProjectSession],
    active: &Option<ProjectSession>,
    project_id: ProjectId,
) -> chrono::Duration {
    let mut total: chrono::Duration = sessions.iter().filter_map(ProjectSession::duration).sum();
    if let Some(active) = active
        && active.project_id == project_id
    {
        let elapsed = Utc::now().signed_duration_since(active.started_at);
        if elapsed > chrono::Duration::zero() {
            total += elapsed;
        }
    }
    total
}

fn none_now() -> DateTime<Utc> {
    Utc::now()
}

fn format_elapsed(session: &ProjectSession, now: DateTime<Utc>) -> String {
    let elapsed = now.signed_duration_since(session.started_at);
    format_duration_short(elapsed.max(chrono::Duration::zero()))
}

fn format_duration_short(duration: chrono::Duration) -> String {
    let seconds = duration.num_seconds().max(0);
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{}s", seconds.max(0))
    }
}

fn project_status_color(status: ProjectStatus, palette: &Palette) -> egui::Color32 {
    match status {
        ProjectStatus::Active => palette.accent,
        ProjectStatus::Paused => palette.warning,
        ProjectStatus::Completed => palette.success,
        ProjectStatus::Archived => palette.muted,
    }
}
