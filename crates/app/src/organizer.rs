//! Manage custom task lists and categories.

use eframe::egui::{
    self, Align, Context, Id, Key, Layout, Modifiers, RichText, Sense, Stroke, TextEdit,
};
use pcc_tasks::{TaskCategoryId, TaskListId};

use crate::theme::Palette;
use crate::ui;

const LIST_COLORS: [(&str, &str); 7] = [
    ("#2DD4BF", "Teal"),
    ("#60A5FA", "Blue"),
    ("#A78BFA", "Violet"),
    ("#FBBF24", "Amber"),
    ("#FB7185", "Rose"),
    ("#34D399", "Green"),
    ("#F97316", "Orange"),
];

/// Requested operation from the organizer.
pub(crate) enum OrganizerAction {
    /// No action.
    None,
    /// Create a new list.
    CreateList { name: String, color: String },
    /// Rename an existing list.
    RenameList { id: TaskListId, name: String },
    /// Delete a list after confirmation.
    DeleteList(TaskListId),
    /// Create a category.
    CreateCategory(String),
    /// Rename a category.
    RenameCategory { id: TaskCategoryId, name: String },
    /// Delete a category after confirmation.
    DeleteCategory(TaskCategoryId),
    /// Rename a shared tag.
    RenameTag { old: String, new: String },
    /// Delete a shared tag after confirmation.
    DeleteTag(String),
    /// Close the organizer without applying another change.
    Cancel,
}

/// The record awaiting an inline destructive confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OrganizerDelete {
    /// A custom list.
    List(TaskListId),
    /// A category.
    Category(TaskCategoryId),
    /// A shared tag.
    Tag(String),
}

/// State for inline rename fields.
pub(crate) struct OrganizerState {
    pub(crate) new_list_name: String,
    pub(crate) new_list_color: String,
    pub(crate) new_category_name: String,
    pub(crate) editing_list: Option<(TaskListId, String)>,
    pub(crate) editing_category: Option<(TaskCategoryId, String)>,
    pub(crate) editing_tag: Option<(String, String)>,
    pub(crate) pending_delete: Option<OrganizerDelete>,
    pub(crate) error: Option<String>,
}

impl Default for OrganizerState {
    fn default() -> Self {
        Self {
            new_list_name: String::new(),
            new_list_color: "#2DD4BF".to_owned(),
            new_category_name: String::new(),
            editing_list: None,
            editing_category: None,
            editing_tag: None,
            pending_delete: None,
            error: None,
        }
    }
}

/// Render the organizer modal.
pub(crate) fn show(
    ctx: &Context,
    state: &mut OrganizerState,
    lists: &[pcc_tasks::TaskList],
    categories: &[pcc_tasks::TaskCategory],
    tags: &[String],
    palette: &Palette,
) -> OrganizerAction {
    let mut action = OrganizerAction::None;
    egui::Modal::new(Id::unique("task_organizer_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(640.0);
            if ui::modal_header(
                ui,
                palette,
                "Lists and categories",
                Some("Customize how tasks are grouped. The Inbox can be renamed but not deleted."),
            )
            .clicked()
            {
                action = OrganizerAction::Cancel;
            }

            let max_height = (ctx.content_rect().height() - 220.0).max(240.0);
            egui::ScrollArea::vertical()
                .id_salt("organizer_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui::section_label(ui, palette, "Task lists");

                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut state.new_list_name)
                                .id(Id::unique("organizer_new_list_name"))
                                .hint_text("New list name")
                                .desired_width(240.0),
                        );
                        for (color, name) in LIST_COLORS {
                            let selected = state.new_list_color == color;
                            if color_swatch(ui, color, selected, palette)
                                .on_hover_text(name)
                                .clicked()
                            {
                                state.new_list_color = color.to_owned();
                            }
                        }
                        if ui.button("Add list").clicked() {
                            action = OrganizerAction::CreateList {
                                name: state.new_list_name.clone(),
                                color: state.new_list_color.clone(),
                            };
                        }
                    });

                    for list in lists {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let color = ui::parse_hex_color(&list.color, palette.accent);
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 5.0, color);

                            let is_editing = state
                                .editing_list
                                .as_ref()
                                .is_some_and(|(id, _)| *id == list.id);
                            if is_editing {
                                if let Some((_, name)) = state.editing_list.as_mut() {
                                    let width = (ui.available_width() - 160.0).max(140.0);
                                    ui.add(
                                        TextEdit::singleline(name)
                                            .id(Id::unique(("organizer_rename_list", list.id.to_string())))
                                            .desired_width(width),
                                    );
                                }
                                if ui.small_button("Save").clicked()
                                    && let Some((_, name)) = state.editing_list.as_ref()
                                {
                                    action = OrganizerAction::RenameList {
                                        id: list.id,
                                        name: name.clone(),
                                    };
                                }
                                if ui.small_button("Cancel").clicked() {
                                    state.editing_list = None;
                                }
                            } else {
                                ui.label(
                                    RichText::new(&list.name)
                                        .size(13.0)
                                        .color(palette.text),
                                );
                                if list.is_default {
                                    ui::pill(
                                        ui,
                                        "Default",
                                        palette.muted,
                                        palette.elevated,
                                    );
                                }
                                if state.pending_delete
                                    == Some(OrganizerDelete::List(list.id))
                                {
                                    ui.label(
                                        RichText::new("Delete this list?")
                                            .size(12.0)
                                            .color(palette.danger),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Cancel").clicked() {
                                            state.pending_delete = None;
                                        }
                                        if ui.small_button("Delete").clicked() {
                                            action = OrganizerAction::DeleteList(list.id);
                                        }
                                    });
                                } else {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !list.is_default
                                            && ui.small_button("Delete").clicked()
                                        {
                                            state.editing_list = None;
                                            state.pending_delete =
                                                Some(OrganizerDelete::List(list.id));
                                        }
                                        if ui.small_button("Rename").clicked() {
                                            state.pending_delete = None;
                                            state.editing_list =
                                                Some((list.id, list.name.clone()));
                                        }
                                    });
                                }
                            }
                        });
                    }

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui::section_label(ui, palette, "Task categories");
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut state.new_category_name)
                                .id(Id::unique("organizer_new_category"))
                                .hint_text("New category name")
                                .desired_width(260.0),
                        );
                        if ui.button("Add category").clicked() {
                            action =
                                OrganizerAction::CreateCategory(state.new_category_name.clone());
                        }
                    });

                    if categories.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No categories yet. Create one for a lightweight cross-project grouping.")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    }

                    for category in categories {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let is_editing = state
                                .editing_category
                                .as_ref()
                                .is_some_and(|(id, _)| *id == category.id);
                            if is_editing {
                                if let Some((_, name)) = state.editing_category.as_mut() {
                                    let width = (ui.available_width() - 160.0).max(140.0);
                                    ui.add(
                                        TextEdit::singleline(name).id(Id::unique((
                                            "organizer_rename_category",
                                            category.id.to_string(),
                                        )))
                                        .desired_width(width),
                                    );
                                }
                                if ui.small_button("Save").clicked()
                                    && let Some((_, name)) = state.editing_category.as_ref()
                                {
                                    action = OrganizerAction::RenameCategory {
                                        id: category.id,
                                        name: name.clone(),
                                    };
                                }
                                if ui.small_button("Cancel").clicked() {
                                    state.editing_category = None;
                                }
                            } else {
                                ui.label(
                                    RichText::new(&category.name)
                                        .size(13.0)
                                        .color(palette.text),
                                );
                                if state.pending_delete
                                    == Some(OrganizerDelete::Category(category.id))
                                {
                                    ui.label(
                                        RichText::new("Delete this category?")
                                            .size(12.0)
                                            .color(palette.danger),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Cancel").clicked() {
                                            state.pending_delete = None;
                                        }
                                        if ui.small_button("Delete").clicked() {
                                            action =
                                                OrganizerAction::DeleteCategory(category.id);
                                        }
                                    });
                                } else {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Delete").clicked() {
                                            state.editing_category = None;
                                            state.pending_delete =
                                                Some(OrganizerDelete::Category(category.id));
                                        }
                                        if ui.small_button("Rename").clicked() {
                                            state.pending_delete = None;
                                            state.editing_category =
                                                Some((category.id, category.name.clone()));
                                        }
                                    });
                                }
                            }
                        });
                    }

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui::section_label(ui, palette, "Tags");
                    ui.label(
                        RichText::new(
                            "Tags are shared by tasks and journal entries. Renaming merges into an existing tag; deleting removes it from both.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                    if tags.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No tags yet. Add tags from a task editor.")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    }
                    for tag in tags {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let is_editing = state
                                .editing_tag
                                .as_ref()
                                .is_some_and(|(old, _)| old.eq_ignore_ascii_case(tag));
                            if is_editing {
                                if let Some((_, name)) = state.editing_tag.as_mut() {
                                    let width = (ui.available_width() - 160.0).max(140.0);
                                    ui.add(
                                        TextEdit::singleline(name)
                                            .id(Id::unique(("organizer_rename_tag", tag.clone())))
                                            .desired_width(width),
                                    );
                                }
                                if ui.small_button("Save").clicked()
                                    && let Some((old, name)) = state.editing_tag.as_ref()
                                {
                                    action = OrganizerAction::RenameTag {
                                        old: old.clone(),
                                        new: name.clone(),
                                    };
                                }
                                if ui.small_button("Cancel").clicked() {
                                    state.editing_tag = None;
                                }
                            } else {
                                ui.label(
                                    RichText::new(tag)
                                        .size(13.0)
                                        .color(palette.text),
                                );
                                if let Some(OrganizerDelete::Tag(delete)) =
                                    &state.pending_delete
                                    && delete.eq_ignore_ascii_case(tag)
                                {
                                    ui.label(
                                        RichText::new("Delete from tasks and journal?")
                                            .size(12.0)
                                            .color(palette.danger),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Cancel").clicked() {
                                            state.pending_delete = None;
                                        }
                                        if ui.small_button("Delete").clicked() {
                                            action = OrganizerAction::DeleteTag(tag.clone());
                                        }
                                    });
                                } else {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Delete").clicked() {
                                            state.editing_tag = None;
                                            state.pending_delete =
                                                Some(OrganizerDelete::Tag(tag.clone()));
                                        }
                                        if ui.small_button("Rename").clicked() {
                                            state.pending_delete = None;
                                            state.editing_tag =
                                                Some((tag.clone(), tag.clone()));
                                        }
                                    });
                                }
                            }
                        });
                    }

                    if let Some(error) = &state.error {
                        ui.add_space(12.0);
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                    }
                });
        });

    if matches!(action, OrganizerAction::None)
        && !egui::Popup::is_any_open(ctx)
        && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
    {
        if state.pending_delete.is_some() {
            state.pending_delete = None;
        } else {
            action = OrganizerAction::Cancel;
        }
    }

    action
}

fn color_swatch(
    ui: &mut egui::Ui,
    color: &str,
    selected: bool,
    palette: &Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
    let color = ui::parse_hex_color(color, palette.accent);
    let center = rect.center();
    ui.painter().circle_filled(center, 7.0, color);
    if selected {
        ui.painter()
            .circle_stroke(center, 9.0, Stroke::new(1.5, palette.text));
    } else if response.hovered() {
        ui.painter()
            .circle_stroke(center, 9.0, Stroke::new(1.0, palette.border_strong));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
