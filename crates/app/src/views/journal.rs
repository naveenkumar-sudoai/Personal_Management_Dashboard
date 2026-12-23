//! Daily Markdown journal with autosave, prompts, preview and export.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, TextEdit, Ui};
use pcc_life::{Goal, JournalEntry, JournalLinkTarget, Project};

use crate::app::PccApp;
use crate::theme::Palette;
use crate::ui;

impl PccApp {
    pub(crate) fn journal_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let ctx = ui.ctx().clone();
        let mut select_date = None;
        let mut today = false;
        let mut previous = false;
        let mut next = false;
        let mut export = false;
        let mut obsidian = false;
        let mut save_now = false;
        let mut delete_requested = false;
        let mut prompt_to_insert = None;
        let mut link_to_add = None;
        let mut link_to_remove = None;
        let link_tasks = self.journal.link_tasks.clone();
        let link_goals = self.goal_state.goals.clone();
        let link_projects = self.projects.projects.clone();
        let current_links = self.journal.links.clone();
        let query = self.journal.search.trim().to_lowercase();
        let entries: Vec<JournalEntry> = self
            .journal
            .entries
            .iter()
            .filter(|entry| {
                query.is_empty()
                    || entry.title.to_lowercase().contains(&query)
                    || entry.body.to_lowercase().contains(&query)
                    || entry
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();

        egui::Panel::left("journal_entries_panel")
            .resizable(false)
            .exact_size(265.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 0)))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Entries")
                        .size(12.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.add(
                    TextEdit::singleline(&mut self.journal.search)
                        .hint_text("Search the journal…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.small_button("Today's entry").clicked() {
                        today = true;
                    }
                    if ui.small_button("Export").clicked() {
                        export = true;
                    }
                    if ui
                        .small_button("Obsidian")
                        .on_hover_text(
                            "Write the current entry to the configured vault and open it",
                        )
                        .clicked()
                    {
                        obsidian = true;
                    }
                });
                ui.add_space(8.0);
                ScrollArea::vertical()
                    .id_salt("journal_entries_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if entries.is_empty() {
                            ui.label(
                                RichText::new(if query.is_empty() {
                                    "No journal entries yet. Start writing for today."
                                } else {
                                    "No entries match this search."
                                })
                                .size(11.0)
                                .color(palette.muted),
                            );
                        }
                        for entry in &entries {
                            let title = if entry.title.trim().is_empty() {
                                "Untitled"
                            } else {
                                entry.title.trim()
                            };
                            let label =
                                format!("{}  ·  {}", entry.entry_date.format("%d %b"), title);
                            let selected = entry.entry_date == self.journal.selected_date;
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(label).size(11.5).color(
                                        if selected {
                                            palette.accent
                                        } else {
                                            palette.text
                                        },
                                    ))
                                    .frame(selected)
                                    .fill(if selected {
                                        palette.accent_soft
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .min_size(egui::vec2(ui.available_width(), 29.0)),
                                )
                                .clicked()
                            {
                                select_date = Some(entry.entry_date);
                            }
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Journal")
                                .size(21.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(
                                self.journal
                                    .selected_date
                                    .format("%A, %d %B %Y")
                                    .to_string(),
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "Save now").clicked() {
                            save_now = true;
                        }
                        let preview_label = if self.journal.preview {
                            "Write"
                        } else {
                            "Preview"
                        };
                        if ui::secondary_button(ui, preview_label).clicked() {
                            self.journal.preview = !self.journal.preview;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.small_button("◀ Previous").clicked() {
                        previous = true;
                    }
                    if ui.small_button("Today").clicked() {
                        today = true;
                    }
                    if ui.small_button("Next ▶").clicked() {
                        next = true;
                    }
                    ui.separator();
                    match (self.journal.dirty, &self.journal.error) {
                        (_, Some(error)) => {
                            ui.label(
                                RichText::new(format!("Autosave failed: {error}"))
                                    .size(11.0)
                                    .color(palette.danger),
                            );
                        }
                        (true, None) => {
                            ui.label(RichText::new("Saving…").size(11.0).color(palette.muted));
                        }
                        (false, None) if self.journal.last_saved.is_some() => {
                            ui.label(
                                RichText::new("Saved locally")
                                    .size(11.0)
                                    .color(palette.success),
                            );
                        }
                        _ => {
                            ui.label(
                                RichText::new("Autosave is on. Entries stay local.")
                                    .size(11.0)
                                    .color(palette.muted),
                            );
                        }
                    }
                    if self.journal.entry_id.is_some()
                        && ui
                            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.button(RichText::new("Delete entry").color(palette.danger))
                            })
                            .inner
                            .clicked()
                    {
                        delete_requested = true;
                    }
                });
                ui.add_space(10.0);

                if self.journal.preview {
                    if !self.journal.title.trim().is_empty() {
                        ui.label(
                            RichText::new(self.journal.title.trim())
                                .size(19.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.add_space(4.0);
                    }
                    if !self.journal.tags_text.trim().is_empty() {
                        ui.label(
                            RichText::new(
                                self.journal
                                    .tags_text
                                    .split(',')
                                    .map(str::trim)
                                    .filter(|tag| !tag.is_empty())
                                    .map(|tag| format!("#{tag}"))
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            )
                            .size(11.0)
                            .color(palette.accent),
                        );
                        ui.add_space(4.0);
                    }
                    if !current_links.is_empty() {
                        ui.add_space(4.0);
                        for link in &current_links {
                            ui.label(
                                RichText::new(link_label(
                                    link,
                                    &link_tasks,
                                    &link_goals,
                                    &link_projects,
                                ))
                                .size(11.0)
                                .color(palette.accent),
                            );
                        }
                        ui.add_space(4.0);
                    }
                    if self.journal.body.trim().is_empty() {
                        ui.label(
                            RichText::new("Nothing written yet. Switch to Write to add an entry.")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    } else {
                        markdown_preview(ui, &self.journal.body, &palette);
                    }
                } else {
                    ui::field_label(ui, &palette, "Title (optional)");
                    if ui
                        .add(
                            TextEdit::singleline(&mut self.journal.title)
                                .hint_text("A short title for this day")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        self.journal_mark_dirty();
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, &palette, "Tags");
                    if ui
                        .add(
                            TextEdit::singleline(&mut self.journal.tags_text)
                                .hint_text("comma-separated, e.g. work, gratitude")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        self.journal_mark_dirty();
                    }
                    ui.add_space(8.0);

                    ui::field_label(ui, &palette, "Linked records");
                    if current_links.is_empty() {
                        ui.label(
                            RichText::new("No linked tasks, goals or projects yet.")
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                    for link in &current_links {
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(link_label(
                                    link,
                                    &link_tasks,
                                    &link_goals,
                                    &link_projects,
                                ))
                                .size(11.0)
                                .color(palette.text),
                            );
                            if ui.small_button("Remove").clicked() {
                                link_to_remove = Some(link.clone());
                            }
                        });
                    }
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        let tasks_available = link_tasks
                            .iter()
                            .any(|task| !current_links.contains(&JournalLinkTarget::Task(task.id)));
                        ui.add_enabled_ui(tasks_available, |ui| {
                            ui.menu_button("+ Task", |ui| {
                                if link_tasks.is_empty() {
                                    ui.label("No tasks available.");
                                    return;
                                }
                                for task in &link_tasks {
                                    let target = JournalLinkTarget::Task(task.id);
                                    if current_links.contains(&target) {
                                        continue;
                                    }
                                    let title = if task.title.chars().count() > 54 {
                                        format!(
                                            "{}…",
                                            task.title.chars().take(54).collect::<String>()
                                        )
                                    } else {
                                        task.title.clone()
                                    };
                                    if ui.button(title).clicked() {
                                        link_to_add = Some(target);
                                        ui.close();
                                    }
                                }
                            });
                        });
                        let goals_available = link_goals
                            .iter()
                            .any(|goal| !current_links.contains(&JournalLinkTarget::Goal(goal.id)));
                        ui.add_enabled_ui(goals_available, |ui| {
                            ui.menu_button("+ Goal", |ui| {
                                if link_goals.is_empty() {
                                    ui.label("No goals available.");
                                    return;
                                }
                                for goal in &link_goals {
                                    let target = JournalLinkTarget::Goal(goal.id);
                                    if current_links.contains(&target) {
                                        continue;
                                    }
                                    if ui
                                        .button(format!("{} ({})", goal.title, goal.status.label()))
                                        .clicked()
                                    {
                                        link_to_add = Some(target);
                                        ui.close();
                                    }
                                }
                            });
                        });
                        let projects_available = link_projects.iter().any(|project| {
                            !current_links.contains(&JournalLinkTarget::Project(project.id))
                        });
                        ui.add_enabled_ui(projects_available, |ui| {
                            ui.menu_button("+ Project", |ui| {
                                if link_projects.is_empty() {
                                    ui.label("No projects available.");
                                    return;
                                }
                                for project in &link_projects {
                                    let target = JournalLinkTarget::Project(project.id);
                                    if current_links.contains(&target) {
                                        continue;
                                    }
                                    if ui
                                        .button(format!(
                                            "{} ({})",
                                            project.name,
                                            project.status.label()
                                        ))
                                        .clicked()
                                    {
                                        link_to_add = Some(target);
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                    ui.add_space(8.0);

                    let prompts = self.config.journal.prompts.clone();
                    if !prompts.is_empty() {
                        ui.collapsing("Prompts from Settings", |ui| {
                            for prompt in &prompts {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(prompt).size(11.5).color(palette.text),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    prompt_to_insert = Some(prompt.clone());
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }

                    let body = ui.add(
                        TextEdit::multiline(&mut self.journal.body)
                            .hint_text("Write freely in Markdown…")
                            .desired_rows(18)
                            .desired_width(f32::INFINITY),
                    );
                    if body.changed() {
                        self.journal_mark_dirty();
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} words · {} characters",
                            self.journal.body.split_whitespace().count(),
                            self.journal.body.chars().count()
                        ))
                        .size(10.5)
                        .color(palette.muted),
                    );
                }
            });

        if let Some(link) = link_to_add
            && !self.journal.links.contains(&link)
        {
            self.journal.links.push(link);
            self.journal_mark_dirty();
        }
        if let Some(link) = link_to_remove {
            self.journal.links.retain(|existing| existing != &link);
            self.journal_mark_dirty();
        }
        if let Some(prompt) = prompt_to_insert {
            if !self.journal.body.trim().is_empty() {
                self.journal.body.push_str("\n\n");
            }
            self.journal.body.push_str(&prompt);
            self.journal.body.push('\n');
            self.journal_mark_dirty();
        }
        if previous {
            self.journal_prev();
        }
        if next {
            self.journal_next();
        }
        if today {
            self.journal_today();
        }
        if let Some(date) = select_date {
            self.select_journal_date(date);
        }
        if save_now {
            let _ = self.save_journal_now();
        }
        if export {
            self.export_journal_markdown();
        }
        if obsidian {
            self.write_journal_to_obsidian(&ctx);
        }
        if delete_requested {
            self.ask_delete_current_journal();
        }
    }
}

pub(crate) fn markdown_preview(ui: &mut Ui, body: &str, palette: &Palette) {
    let mut in_code = false;
    let mut code = String::new();
    for line in body.lines() {
        let trimmed = line.trim_end();
        if trimmed.starts_with("```") {
            if in_code {
                show_code(ui, &code, palette);
                code.clear();
                in_code = false;
            } else {
                in_code = true;
                code.clear();
            }
            continue;
        }
        if in_code {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        let heading = trimmed.trim_start_matches('#');
        let hashes = trimmed
            .chars()
            .take_while(|character| *character == '#')
            .count();
        if hashes > 0 && hashes <= 6 && heading.starts_with(' ') {
            let size = match hashes {
                1 => 20.0,
                2 => 17.0,
                _ => 15.0,
            };
            ui.label(
                RichText::new(heading.trim())
                    .size(size)
                    .color(palette.text)
                    .strong(),
            );
            ui.add_space(3.0);
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").color(palette.accent));
                ui.label(RichText::new(item).size(12.5).color(palette.text));
            });
        } else if let Some(item) = trimmed.strip_prefix("> ") {
            ui.label(
                RichText::new(item)
                    .size(12.0)
                    .color(palette.muted)
                    .italics(),
            );
        } else if trimmed == "---" {
            ui.separator();
        } else if trimmed.is_empty() {
            ui.add_space(6.0);
        } else {
            ui.label(RichText::new(trimmed).size(12.5).color(palette.text));
        }
    }
    if in_code {
        show_code(ui, &code, palette);
    }
}

fn show_code(ui: &mut Ui, code: &str, palette: &Palette) {
    egui::Frame::new()
        .fill(palette.elevated)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.label(
                RichText::new(code.trim_end())
                    .size(11.0)
                    .monospace()
                    .color(palette.text),
            );
        });
    ui.add_space(4.0);
}

fn link_label(
    link: &JournalLinkTarget,
    tasks: &[pcc_tasks::Task],
    goals: &[Goal],
    projects: &[Project],
) -> String {
    match link {
        JournalLinkTarget::Task(id) => {
            let title = tasks
                .iter()
                .find(|task| task.id == *id)
                .map(|task| task.title.as_str())
                .unwrap_or("task record not loaded");
            format!("Task · {title}")
        }
        JournalLinkTarget::Goal(id) => {
            let title = goals
                .iter()
                .find(|goal| goal.id == *id)
                .map(|goal| goal.title.as_str())
                .unwrap_or("goal record not found");
            format!("Goal · {title}")
        }
        JournalLinkTarget::Project(id) => {
            let title = projects
                .iter()
                .find(|project| project.id == *id)
                .map(|project| project.name.as_str())
                .unwrap_or("project record not found");
            format!("Project · {title}")
        }
    }
}
