//! Kitchen ingredient, recipe, supplement and meal-slot modals.

use chrono::NaiveDate;
use eframe::egui::{self, Align, Context, DragValue, Id, Layout, RichText, TextEdit};
use pcc_life::{
    Ingredient, IngredientDraft, IngredientId, MealSlotId, Recipe, RecipeDraft, RecipeId,
    RecipeIngredientDraft, Supplement, SupplementDraft,
};

use crate::theme::Palette;
use crate::ui;

pub(crate) enum IngredientEditorAction {
    None,
    Cancel,
    Save(IngredientDraft),
}

pub(crate) struct IngredientEditorState {
    pub(crate) ingredient_id: Option<IngredientId>,
    pub(crate) draft: IngredientDraft,
    pub(crate) expires_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl IngredientEditorState {
    pub(crate) fn new() -> Self {
        Self {
            ingredient_id: None,
            draft: IngredientDraft::new(),
            expires_text: String::new(),
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_ingredient(ingredient: &Ingredient) -> Self {
        Self {
            ingredient_id: Some(ingredient.id),
            draft: IngredientDraft {
                name: ingredient.name.clone(),
                category: ingredient.category.clone(),
                stock_quantity: ingredient.stock_quantity,
                stock_unit: ingredient.stock_unit.clone(),
                reorder_threshold: ingredient.reorder_threshold,
                notes: ingredient.notes.clone(),
                aliases: ingredient.aliases.clone(),
                location: ingredient.location.clone(),
                expires_on: ingredient.expires_on,
            },
            expires_text: ingredient
                .expires_on
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_name: false,
        }
    }

    fn build_draft(&self) -> Result<IngredientDraft, String> {
        let mut draft = self.draft.clone();
        draft.expires_on = parse_date(&self.expires_text)?;
        Ok(draft)
    }
}

pub(crate) fn show_ingredient(
    ctx: &Context,
    state: &mut IngredientEditorState,
    palette: &Palette,
) -> IngredientEditorAction {
    let mut action = IngredientEditorAction::None;
    let modal = egui::Modal::new(Id::unique("ingredient_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(650.0);
            let title = if state.ingredient_id.is_some() {
                "Edit ingredient"
            } else {
                "New ingredient"
            };
            if ui::modal_header(ui, palette, title, Some("Units and categories are free text, so you can use your own pantry vocabulary.")).clicked() {
                action = IngredientEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(260.0);
            egui::ScrollArea::vertical().id_salt("ingredient_editor_scroll").max_height(max_height).show(ui, |ui| {
                ui::field_label(ui, palette, "Name");
                let name = ui.add(TextEdit::singleline(&mut state.draft.name).hint_text("Basmati rice").desired_width(f32::INFINITY));
                if state.focus_name { name.request_focus(); state.focus_name = false; }
                ui.add_space(8.0);
                ui::field_label(ui, palette, "Aliases");
                ui.add(TextEdit::singleline(&mut state.draft.aliases).hint_text("Comma-separated alternative names").desired_width(f32::INFINITY));
                ui.add_space(8.0);
                ui.columns(3, |columns| {
                    columns[0].vertical(|ui| {
                        ui::field_label(ui, palette, "Category");
                        ui.add(TextEdit::singleline(&mut state.draft.category).hint_text("Grains, Spices, Produce…").desired_width(f32::INFINITY));
                    });
                    columns[1].vertical(|ui| {
                        ui::field_label(ui, palette, "Low-stock threshold");
                        ui.add(
                            DragValue::new(&mut state.draft.reorder_threshold)
                                .speed(0.1)
                                .range(0.0..=1_000_000_000.0),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        ui::field_label(ui, palette, "Location");
                        ui.add(TextEdit::singleline(&mut state.draft.location).hint_text("Pantry shelf, fridge, freezer…").desired_width(f32::INFINITY));
                    });
                    columns[1].vertical(|ui| {
                        ui::field_label(ui, palette, "Expires on");
                        ui.add(TextEdit::singleline(&mut state.expires_text).hint_text("YYYY-MM-DD").desired_width(f32::INFINITY));
                    });
                });
                ui.add_space(8.0);
                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        ui::field_label(ui, palette, "Stock on hand");
                        ui.add(DragValue::new(&mut state.draft.stock_quantity).speed(0.1).range(0.0..=1_000_000_000.0));
                    });
                    columns[1].vertical(|ui| {
                        ui::field_label(ui, palette, "Stock unit");
                        ui.add(TextEdit::singleline(&mut state.draft.stock_unit).hint_text("g, kg, ml, pcs…").desired_width(f32::INFINITY));
                    });
                });
                ui.add_space(8.0);
                ui::field_label(ui, palette, "Notes");
                ui.add(TextEdit::multiline(&mut state.draft.notes).desired_rows(4).desired_width(f32::INFINITY));
                if let Some(error) = &state.error {
                    ui.add_space(8.0);
                    ui.label(RichText::new(error).size(12.0).color(palette.danger));
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save ingredient").clicked() {
                    match state.build_draft() {
                        Ok(draft) => {
                            state.error = None;
                            action = IngredientEditorAction::Save(draft);
                        }
                        Err(message) => state.error = Some(message),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = IngredientEditorAction::Cancel;
                }
            });
        });
    if matches!(action, IngredientEditorAction::None) && modal.should_close() {
        action = IngredientEditorAction::Cancel;
    }
    action
}

struct RecipeIngredientRow {
    ingredient_id: Option<IngredientId>,
    quantity: f64,
    unit: String,
    note: String,
}

pub(crate) enum RecipeEditorAction {
    None,
    Cancel,
    Save(RecipeDraft),
}

pub(crate) struct RecipeEditorState {
    pub(crate) recipe_id: Option<RecipeId>,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) base_servings: u32,
    pub(crate) prep_minutes: u32,
    pub(crate) cook_minutes: u32,
    pub(crate) notes: String,
    rows: Vec<RecipeIngredientRow>,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl RecipeEditorState {
    pub(crate) fn new() -> Self {
        Self {
            recipe_id: None,
            name: String::new(),
            description: String::new(),
            base_servings: 2,
            prep_minutes: 0,
            cook_minutes: 0,
            notes: String::new(),
            rows: vec![RecipeIngredientRow {
                ingredient_id: None,
                quantity: 1.0,
                unit: String::new(),
                note: String::new(),
            }],
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_recipe(recipe: &Recipe) -> Self {
        Self {
            recipe_id: Some(recipe.id),
            name: recipe.name.clone(),
            description: recipe.description.clone(),
            base_servings: recipe.base_servings,
            prep_minutes: recipe.prep_minutes,
            cook_minutes: recipe.cook_minutes,
            notes: recipe.notes.clone(),
            rows: recipe
                .ingredients
                .iter()
                .map(|line| RecipeIngredientRow {
                    ingredient_id: Some(line.ingredient_id),
                    quantity: line.quantity,
                    unit: line.unit.clone(),
                    note: line.note.clone(),
                })
                .collect(),
            error: None,
            focus_name: false,
        }
    }

    fn build_draft(&self) -> Result<RecipeDraft, String> {
        let mut ingredients = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            let Some(ingredient_id) = row.ingredient_id else {
                return Err(format!("Choose an ingredient for line {}.", index + 1));
            };
            if !row.quantity.is_finite() || row.quantity <= 0.0 {
                return Err(format!(
                    "Line {} needs a quantity greater than zero.",
                    index + 1
                ));
            }
            if row.unit.trim().is_empty() {
                return Err(format!("Line {} needs a unit.", index + 1));
            }
            ingredients.push(RecipeIngredientDraft {
                ingredient_id,
                quantity: row.quantity,
                unit: row.unit.trim().to_owned(),
                note: row.note.trim().to_owned(),
            });
        }
        Ok(RecipeDraft {
            name: self.name.clone(),
            description: self.description.clone(),
            base_servings: self.base_servings,
            prep_minutes: self.prep_minutes,
            cook_minutes: self.cook_minutes,
            notes: self.notes.clone(),
            ingredients,
        })
    }
}

pub(crate) fn show_recipe(
    ctx: &Context,
    state: &mut RecipeEditorState,
    ingredients: &[Ingredient],
    palette: &Palette,
) -> RecipeEditorAction {
    let mut action = RecipeEditorAction::None;
    let modal = egui::Modal::new(Id::unique("recipe_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(760.0);
            let title = if state.recipe_id.is_some() {
                "Edit recipe"
            } else {
                "New recipe"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("Ingredients use pantry units; compatible units are converted when scaling."),
            )
            .clicked()
            {
                action = RecipeEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(300.0);
            egui::ScrollArea::vertical()
                .id_salt("recipe_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Name");
                    let name = ui.add(
                        TextEdit::singleline(&mut state.name)
                            .hint_text("Dal, rice bowl, chai…")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_name {
                        name.request_focus();
                        state.focus_name = false;
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Description");
                    ui.add(
                        TextEdit::multiline(&mut state.description)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Base servings");
                            ui.add(DragValue::new(&mut state.base_servings).range(1..=1_000));
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Prep minutes");
                            ui.add(DragValue::new(&mut state.prep_minutes).range(0..=10_080));
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Cook minutes");
                            ui.add(DragValue::new(&mut state.cook_minutes).range(0..=10_080));
                        });
                    });
                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Ingredients");
                    let mut remove_row = None;
                    for (index, row) in state.rows.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            let ingredient_label = row
                                .ingredient_id
                                .and_then(|id| {
                                    ingredients.iter().find(|ingredient| ingredient.id == id)
                                })
                                .map(|ingredient| {
                                    format!("{} ({})", ingredient.name, ingredient.stock_unit)
                                })
                                .unwrap_or_else(|| "Choose ingredient".to_owned());
                            egui::ComboBox::from_id_salt(("recipe_editor_ingredient", index))
                                .selected_text(ingredient_label)
                                .width(190.0)
                                .show_ui(ui, |ui| {
                                    for ingredient in ingredients {
                                        let selected = ui
                                            .selectable_label(
                                                row.ingredient_id == Some(ingredient.id),
                                                format!(
                                                    "{} ({})",
                                                    ingredient.name, ingredient.stock_unit
                                                ),
                                            )
                                            .clicked();
                                        if selected {
                                            row.ingredient_id = Some(ingredient.id);
                                            if row.unit.trim().is_empty() {
                                                row.unit = ingredient.stock_unit.clone();
                                            }
                                        }
                                    }
                                });
                            ui.add(
                                DragValue::new(&mut row.quantity)
                                    .speed(0.1)
                                    .range(0.0..=1_000_000_000.0),
                            );
                            ui.add(
                                TextEdit::singleline(&mut row.unit)
                                    .hint_text("unit")
                                    .desired_width(64.0),
                            );
                            ui.add(
                                TextEdit::singleline(&mut row.note)
                                    .hint_text("note")
                                    .desired_width(110.0),
                            );
                            if ui.small_button("×").clicked() {
                                remove_row = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_row {
                        state.rows.remove(index);
                    }
                    if ingredients.is_empty() {
                        ui.label(
                            RichText::new("Add an ingredient in the Pantry tab first.")
                                .size(11.0)
                                .color(palette.muted),
                        );
                    } else if ui::secondary_button(ui, "+ Add ingredient line").clicked() {
                        state.rows.push(RecipeIngredientRow {
                            ingredient_id: None,
                            quantity: 1.0,
                            unit: String::new(),
                            note: String::new(),
                        });
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Method / notes (Markdown)");
                    ui.add(
                        TextEdit::multiline(&mut state.notes)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(error) = &state.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                    }
                });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save recipe").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = RecipeEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = RecipeEditorAction::Cancel;
                }
            });
        });
    if matches!(action, RecipeEditorAction::None) && modal.should_close() {
        action = RecipeEditorAction::Cancel;
    }
    action
}

pub(crate) enum SupplementEditorAction {
    None,
    Cancel,
    Save(SupplementDraft),
}

pub(crate) struct SupplementEditorState {
    pub(crate) supplement_id: Option<pcc_life::SupplementId>,
    pub(crate) draft: SupplementDraft,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl SupplementEditorState {
    pub(crate) fn new() -> Self {
        Self {
            supplement_id: None,
            draft: SupplementDraft::new(),
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_supplement(supplement: &Supplement) -> Self {
        Self {
            supplement_id: Some(supplement.id),
            draft: SupplementDraft {
                name: supplement.name.clone(),
                dosage: supplement.dosage,
                unit: supplement.unit.clone(),
                schedule: supplement.schedule.clone(),
                notes: supplement.notes.clone(),
                active: supplement.active,
            },
            error: None,
            focus_name: false,
        }
    }
}

pub(crate) fn show_supplement(
    ctx: &Context,
    state: &mut SupplementEditorState,
    palette: &Palette,
) -> SupplementEditorAction {
    let mut action = SupplementEditorAction::None;
    let modal = egui::Modal::new(Id::unique("supplement_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            let title = if state.supplement_id.is_some() {
                "Edit supplement"
            } else {
                "New supplement"
            };
            if ui::modal_header(ui, palette, title, None).clicked() {
                action = SupplementEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Name");
            let name = ui.add(
                TextEdit::singleline(&mut state.draft.name)
                    .hint_text("Vitamin D, magnesium…")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_name {
                name.request_focus();
                state.focus_name = false;
            }
            ui.add_space(8.0);
            ui.columns(3, |columns| {
                columns[0].vertical(|ui| {
                    ui::field_label(ui, palette, "Dosage");
                    ui.add(
                        DragValue::new(&mut state.draft.dosage)
                            .speed(1.0)
                            .range(0.0..=1_000_000.0),
                    );
                });
                columns[1].vertical(|ui| {
                    ui::field_label(ui, palette, "Unit");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.unit)
                            .hint_text("IU, mg…")
                            .desired_width(f32::INFINITY),
                    );
                });
                columns[2].vertical(|ui| {
                    ui::field_label(ui, palette, "Schedule");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.schedule)
                            .hint_text("After breakfast")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
            ui.add_space(8.0);
            ui.checkbox(&mut state.draft.active, "Active");
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Notes");
            ui.add(
                TextEdit::multiline(&mut state.draft.notes)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save supplement").clicked() {
                    action = SupplementEditorAction::Save(state.draft.clone());
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = SupplementEditorAction::Cancel;
                }
            });
        });
    if matches!(action, SupplementEditorAction::None) && modal.should_close() {
        action = SupplementEditorAction::Cancel;
    }
    action
}

pub(crate) enum MealSlotEditorAction {
    None,
    Cancel,
    Save(Option<MealSlotId>, String),
}

pub(crate) struct MealSlotEditorState {
    pub(crate) slot_id: Option<MealSlotId>,
    pub(crate) name: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl MealSlotEditorState {
    pub(crate) fn new() -> Self {
        Self {
            slot_id: None,
            name: String::new(),
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_slot(slot: &pcc_life::MealSlot) -> Self {
        Self {
            slot_id: Some(slot.id),
            name: slot.name.clone(),
            error: None,
            focus_name: false,
        }
    }
}

pub(crate) fn show_slot(
    ctx: &Context,
    state: &mut MealSlotEditorState,
    palette: &Palette,
) -> MealSlotEditorAction {
    let mut action = MealSlotEditorAction::None;
    let modal = egui::Modal::new(Id::unique("meal_slot_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(460.0);
            let title = if state.slot_id.is_some() {
                "Rename meal slot"
            } else {
                "New meal slot"
            };
            if ui::modal_header(ui, palette, title, None).clicked() {
                action = MealSlotEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Slot name");
            let name = ui.add(
                TextEdit::singleline(&mut state.name)
                    .hint_text("Breakfast, pre-workout, dinner…")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_name {
                name.request_focus();
                state.focus_name = false;
            }
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save slot").clicked() {
                    if state.name.trim().is_empty() {
                        state.error = Some("A meal slot needs a name.".to_owned());
                    } else {
                        action = MealSlotEditorAction::Save(state.slot_id, state.name.clone());
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = MealSlotEditorAction::Cancel;
                }
            });
        });
    if matches!(action, MealSlotEditorAction::None) && modal.should_close() {
        action = MealSlotEditorAction::Cancel;
    }
    action
}

fn parse_date(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a date in YYYY-MM-DD format, or clear the field.".to_owned())
}
