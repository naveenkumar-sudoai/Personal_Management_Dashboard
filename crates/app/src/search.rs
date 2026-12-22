//! Global search / command palette.

use eframe::egui::{
    self, Align, Context, Id, Layout, RichText, TextEdit,
};
use pcc_core::ModuleDefinition;
use pcc_tasks::{Task, TaskId};

use crate::formatting;
use crate::theme::Palette;
use crate::ui;

/// Cached search results.
#[derive(Default)]
pub(crate) struct SearchState {
    pub(crate) open: bool,
    pub(crate) query: String,
    pub(crate) tasks: Vec<Task>,
    pub(crate) loaded_key: Option<(String, u64)>,
    pub(crate) focus_requested: bool,
    pub(crate) error: Option<String>,
}

impl SearchState {
    /// Open a fresh search.
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.tasks.clear();
        self.loaded_key = None;
        self.focus_requested = true;
        self.error = None;
    }

    /// Close the palette.
    pub(crate) fn close(&mut self) {
        self.open = false;
        self.focus_requested = false;
    }
}

/// Requested action from the palette.
pub(crate) enum SearchAction {
    /// No action.
    None,
    /// Close the palette.
    Close,
    /// Navigate to a module.
    Navigate(String),
    /// Open a task in the editor.
    OpenTask(TaskId),
}

/// Render the palette modal.
pub(crate) fn show(
    ctx: &Context,
    state: &mut SearchState,
    visible_modules: &[ModuleDefinition],
    today: chrono::NaiveDate,
    palette: &Palette,
) -> SearchAction {
    let mut action = SearchAction::None;
    let modal = egui::Modal::new(Id::unique("global_search_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Search")
                        .size(16.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("✕").size(13.0).color(palette.muted))
                                .frame(false),
                        )
                        .clicked()
                    {
                        action = SearchAction::Close;
                    }
                    ui.label(
                        RichText::new("Ctrl K")
                            .size(10.5)
                            .color(palette.muted),
                    );
                });
            });
            ui.add_space(6.0);
            let response = ui.add(
                TextEdit::singleline(&mut state.query)
                    .id(Id::unique("global_search_input"))
                    .hint_text("Search tasks or jump to a module…")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_requested {
                response.request_focus();
                state.focus_requested = false;
            }

            let query = state.query.trim().to_lowercase();
            let matching_modules: Vec<&ModuleDefinition> = visible_modules
                .iter()
                .filter(|module| {
                    query.is_empty()
                        || module.name.to_lowercase().contains(&query)
                        || module.description.to_lowercase().contains(&query)
                })
                .collect();

            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("global_search_scroll")
                .max_height((ctx.content_rect().height() - 260.0).max(200.0))
                .show(ui, |ui| {
                    if let Some(error) = &state.error {
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                        ui.add_space(6.0);
                    }

                    if !matching_modules.is_empty() {
                        ui::section_label(ui, palette, "Jump to");
                        for module in matching_modules {
                            let label = format!("{}  {}", module.icon, module.name);
                            if ui::filter_item(ui, palette, &label, None, false).clicked() {
                                action = SearchAction::Navigate(module.id.to_owned());
                            }
                        }
                    }

                    if !query.is_empty() {
                        ui.add_space(6.0);
                        ui::section_label(ui, palette, "Tasks");
                        if state.tasks.is_empty() {
                            ui.label(
                                RichText::new("No tasks match this search.")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                        } else {
                            for task in &state.tasks {
                                let marker = if task.is_completed() { "✓" } else { "○" };
                                let due = task
                                    .due_date
                                    .map(|date| {
                                        if task.is_completed() {
                                            date.format("%d %b %Y").to_string()
                                        } else {
                                            formatting::due_text(date, today).0
                                        }
                                    })
                                    .unwrap_or_default();
                                let label = if due.is_empty() {
                                    format!("{marker}  {}", task.title)
                                } else {
                                    format!("{marker}  {}  ·  {due}", task.title)
                                };
                                if ui::filter_item(ui, palette, &label, None, false).clicked() {
                                    action = SearchAction::OpenTask(task.id);
                                }
                            }
                        }
                    }

                    if query.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Search covers task titles and notes. Results stay on this device.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    }
                });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Esc")
                        .size(10.5)
                        .color(palette.muted),
                );
                ui.label(
                    RichText::new("closes")
                        .size(10.5)
                        .color(palette.muted),
                );
                if !query.is_empty() && !state.tasks.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "·  {} task result{}",
                            state.tasks.len(),
                            if state.tasks.len() == 1 { "" } else { "s" }
                        ))
                        .size(10.5)
                        .color(palette.muted),
                    );
                }
            });
        });

    if matches!(action, SearchAction::None) && modal.should_close() {
        action = SearchAction::Close;
    }
    action
}
