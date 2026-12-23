//! Kitchen: pantry, recipes, meal planner, shopping and supplements.

use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{self, Align, DragValue, Layout, RichText, ScrollArea, TextEdit, Ui};
use pcc_life::{
    Ingredient, MealPlanEntry, MealPlanEntryId, MealSlot, MealSlotId, Recipe, RecipeId,
    ShoppingItem, Supplement, SupplementId, SupplementIntake, SupplementIntakeId,
};

use crate::app::PccApp;
use crate::state::KitchenTab;
use crate::theme::Palette;
use crate::ui;
use crate::views::journal::markdown_preview;

#[derive(Default)]
struct KitchenActions {
    tab: Option<KitchenTab>,
    new_ingredient: bool,
    edit_ingredient: Option<Ingredient>,
    delete_ingredient: Option<Ingredient>,
    new_recipe: bool,
    edit_recipe: Option<Recipe>,
    delete_recipe: Option<Recipe>,
    select_recipe: Option<RecipeId>,
    add_missing: bool,
    cook: bool,
    new_supplement: bool,
    edit_supplement: Option<Supplement>,
    delete_supplement: Option<Supplement>,
    take_supplement: Option<SupplementId>,
    remove_supplement_intake: Option<SupplementIntakeId>,
    new_slot: bool,
    edit_slot: Option<MealSlot>,
    delete_slot: Option<MealSlot>,
    meal_add: Option<(NaiveDate, MealSlotId, RecipeId)>,
    meal_remove: Option<MealPlanEntryId>,
    shift_week: i32,
    week_today: bool,
    shopping_toggle: Option<(ShoppingItem, bool)>,
    delete_shopping: Option<ShoppingItem>,
    add_shopping: bool,
}

impl PccApp {
    pub(crate) fn kitchen_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let mut actions = KitchenActions::default();
        let mut tab = self.kitchen.tab;
        let ingredients = self.kitchen.ingredients.clone();
        let recipes = self.kitchen.recipes.clone();
        let supplements = self.kitchen.supplements.clone();
        let supplement_intakes = self.kitchen.supplement_intakes.clone();
        let shopping = self.kitchen.shopping.clone();
        let meal_slots = self.kitchen.meal_slots.clone();
        let meal_entries = self.kitchen.meal_entries.clone();
        let selected_recipe = self
            .kitchen
            .selected_recipe
            .and_then(|id| self.kitchen.recipes.iter().find(|recipe| recipe.id == id))
            .cloned();
        let plan = self.kitchen.recipe_plan.clone();

        ScrollArea::vertical()
            .id_salt("kitchen_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Kitchen")
                                .size(21.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Local pantry, recipes, plans and shopping.")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for option in [
                        KitchenTab::Pantry,
                        KitchenTab::Recipes,
                        KitchenTab::MealPlan,
                        KitchenTab::Shopping,
                        KitchenTab::Supplements,
                    ] {
                        ui.selectable_value(&mut tab, option, option.label());
                    }
                });
                ui.add_space(10.0);
                match self.kitchen.tab {
                    KitchenTab::Pantry => {
                        pantry_tab(
                            ui,
                            &palette,
                            &ingredients,
                            self.current_date,
                            &mut self.kitchen.pantry_search,
                            &mut actions,
                        );
                    }
                    KitchenTab::Recipes => {
                        recipes_tab(
                            ui,
                            &palette,
                            &recipes,
                            selected_recipe.as_ref(),
                            plan.as_ref(),
                            &mut self.kitchen.recipe_servings,
                            &mut actions,
                        );
                    }
                    KitchenTab::MealPlan => {
                        meal_plan_tab(
                            ui,
                            &palette,
                            &recipes,
                            &meal_slots,
                            &meal_entries,
                            self.kitchen.meal_week,
                            self.current_date,
                            &mut actions,
                        );
                    }
                    KitchenTab::Shopping => {
                        shopping_tab(
                            ui,
                            &palette,
                            &shopping,
                            &mut self.kitchen.new_shopping_name,
                            &mut self.kitchen.new_shopping_quantity,
                            &mut self.kitchen.new_shopping_unit,
                            &mut actions,
                        );
                    }
                    KitchenTab::Supplements => {
                        supplements_tab(
                            ui,
                            &palette,
                            &supplements,
                            &supplement_intakes,
                            self.current_date,
                            &mut actions,
                        );
                    }
                }
                ui.add_space(16.0);
            });

        if tab != self.kitchen.tab {
            actions.tab = Some(tab);
        }
        if let Some(tab) = actions.tab {
            self.set_kitchen_tab(tab);
        }
        if actions.new_ingredient {
            self.open_new_ingredient();
        }
        if let Some(ingredient) = actions.edit_ingredient {
            self.open_ingredient_editor(&ingredient);
        }
        if let Some(ingredient) = actions.delete_ingredient {
            self.ask_delete_ingredient(&ingredient);
        }
        if actions.new_recipe {
            self.open_new_recipe();
        }
        if let Some(recipe) = actions.edit_recipe {
            self.open_recipe_editor(&recipe);
        }
        if let Some(recipe) = actions.delete_recipe {
            self.ask_delete_recipe(&recipe);
        }
        if let Some(recipe_id) = actions.select_recipe {
            self.select_recipe(recipe_id);
        }
        if let Some(recipe) = selected_recipe.as_ref() {
            if actions.add_missing {
                self.add_recipe_missing_to_shopping(recipe.id, self.kitchen.recipe_servings.max(1));
            }
            if actions.cook {
                self.ask_cook_recipe(recipe.id, self.kitchen.recipe_servings.max(1));
            }
        }
        if actions.new_supplement {
            self.open_new_supplement();
        }
        if let Some(supplement) = actions.edit_supplement {
            self.open_supplement_editor(&supplement);
        }
        if let Some(supplement) = actions.delete_supplement {
            self.ask_delete_supplement(&supplement);
        }
        if let Some(supplement_id) = actions.take_supplement {
            self.log_supplement_intake_today(supplement_id);
        }
        if let Some(intake_id) = actions.remove_supplement_intake {
            self.delete_supplement_intake(intake_id);
        }
        if actions.new_slot {
            self.open_new_meal_slot();
        }
        if let Some(slot) = actions.edit_slot {
            self.open_meal_slot_editor(&slot);
        }
        if let Some(slot) = actions.delete_slot {
            self.ask_delete_meal_slot(&slot);
        }
        if let Some((date, slot_id, recipe_id)) = actions.meal_add {
            self.add_meal_plan_entry(date, slot_id, recipe_id);
        }
        if let Some(entry_id) = actions.meal_remove {
            self.remove_meal_plan_entry(entry_id);
        }
        if actions.week_today {
            self.kitchen_week_today();
        }
        if actions.shift_week != 0 {
            self.shift_kitchen_week(i64::from(actions.shift_week));
        }
        if actions.add_shopping {
            self.add_shopping_item();
        }
        if let Some((item, checked)) = actions.shopping_toggle {
            self.toggle_shopping_item(item, checked);
        }
        if let Some(item) = actions.delete_shopping {
            self.ask_delete_shopping_item(&item);
        }
    }
}

fn pantry_tab(
    ui: &mut Ui,
    palette: &Palette,
    ingredients: &[Ingredient],
    today: NaiveDate,
    search: &mut String,
    actions: &mut KitchenActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Pantry")
                .size(14.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::primary_button(ui, palette, "+ Ingredient").clicked() {
                actions.new_ingredient = true;
            }
        });
    });
    ui.add_space(6.0);
    ui.add(
        TextEdit::singleline(search)
            .hint_text("Search ingredients, aliases, locations…")
            .desired_width(ui.available_width()),
    );
    ui.add_space(6.0);
    let query = search.trim().to_lowercase();
    let filtered: Vec<&Ingredient> = ingredients
        .iter()
        .filter(|ingredient| {
            query.is_empty()
                || ingredient.name.to_lowercase().contains(&query)
                || ingredient.category.to_lowercase().contains(&query)
                || ingredient.location.to_lowercase().contains(&query)
                || ingredient.aliases.to_lowercase().contains(&query)
        })
        .collect();
    if ingredients.is_empty() {
        ui.label(
            RichText::new(
                "No ingredients yet. Add what you keep in the pantry to unlock stock checks.",
            )
            .size(12.0)
            .color(palette.muted),
        );
        return;
    }
    if filtered.is_empty() {
        ui.label(
            RichText::new("No ingredients match this search.")
                .size(12.0)
                .color(palette.muted),
        );
        return;
    }
    for ingredient in filtered {
        ui.add_space(4.0);
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&ingredient.name)
                                .size(12.5)
                                .color(palette.text)
                                .strong(),
                        );
                        if ingredient.is_low_stock() {
                            ui::pill(ui, "Low stock", palette.warning, palette.elevated);
                        }
                        if ingredient.is_expired(today) {
                            ui::pill(ui, "Expired", palette.danger, palette.elevated);
                        } else if ingredient.is_expiring_soon(today, 7) {
                            ui::pill(ui, "Expires soon", palette.warning, palette.elevated);
                        }
                    });
                    let mut meta = format!(
                        "{} {}  ·  {}",
                        format_quantity(ingredient.stock_quantity),
                        ingredient.stock_unit,
                        if ingredient.category.trim().is_empty() {
                            "Uncategorised".to_owned()
                        } else {
                            ingredient.category.clone()
                        }
                    );
                    if !ingredient.location.trim().is_empty() {
                        meta.push_str(&format!("  ·  {}", ingredient.location));
                    }
                    ui.label(RichText::new(meta).size(11.0).color(palette.muted));
                    if !ingredient.aliases.trim().is_empty() {
                        ui.label(
                            RichText::new(format!("Aliases: {}", ingredient.aliases))
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                    if let Some(expires) = ingredient.expires_on {
                        ui.label(
                            RichText::new(format!("Expires: {}", expires.format("%d %b %Y")))
                                .size(10.5)
                                .color(if ingredient.is_expired(today) {
                                    palette.danger
                                } else {
                                    palette.muted
                                }),
                        );
                    }
                    if ingredient.reorder_threshold > 0.0 {
                        ui.label(
                            RichText::new(format!(
                                "Reorder at {} {}",
                                format_quantity(ingredient.reorder_threshold),
                                ingredient.stock_unit
                            ))
                            .size(10.5)
                            .color(palette.muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Delete").clicked() {
                        actions.delete_ingredient = Some(ingredient.clone());
                    }
                    if ui.small_button("Edit").clicked() {
                        actions.edit_ingredient = Some(ingredient.clone());
                    }
                });
            });
        });
    }
}

fn recipes_tab(
    ui: &mut Ui,
    palette: &Palette,
    recipes: &[Recipe],
    selected: Option<&Recipe>,
    plan: Option<&pcc_life::RecipePlan>,
    recipe_servings: &mut u32,
    actions: &mut KitchenActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Recipes")
                .size(14.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::primary_button(ui, palette, "+ Recipe").clicked() {
                actions.new_recipe = true;
            }
        });
    });
    ui.add_space(6.0);
    if recipes.is_empty() {
        ui.label(
            RichText::new("No recipes yet. Add one with ingredient lines to enable scaling and missing-item checks.")
                .size(12.0)
                .color(palette.muted),
        );
        return;
    }
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            ui::card(palette).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for recipe in recipes {
                    let is_selected = selected.is_some_and(|selected| selected.id == recipe.id);
                    let label = format!("{}  ·  {} min", recipe.name, recipe.total_minutes());
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(12.0).color(
                                if is_selected {
                                    palette.accent
                                } else {
                                    palette.text
                                },
                            ))
                            .frame(is_selected)
                            .fill(if is_selected {
                                palette.accent_soft
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .corner_radius(egui::CornerRadius::same(6))
                            .min_size(egui::vec2(ui.available_width(), 32.0)),
                        )
                        .clicked()
                    {
                        actions.select_recipe = Some(recipe.id);
                    }
                }
            });
        });
        columns[1].vertical(|ui| {
            let Some(recipe) = selected else {
                ui.label(
                    RichText::new("Select a recipe to scale it and check the pantry.")
                        .size(12.0)
                        .color(palette.muted),
                );
                return;
            };
            ui::card(palette).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&recipe.name)
                                .size(16.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} min prep + {} min cook · base {} servings",
                                recipe.prep_minutes, recipe.cook_minutes, recipe.base_servings
                            ))
                            .size(10.5)
                            .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Delete").clicked() {
                            actions.delete_recipe = Some(recipe.clone());
                        }
                        if ui.small_button("Edit").clicked() {
                            actions.edit_recipe = Some(recipe.clone());
                        }
                    });
                });
                if !recipe.description.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(&recipe.description)
                            .size(12.0)
                            .color(palette.text),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui::field_label(ui, palette, "Scale to servings");
                    ui.add(DragValue::new(recipe_servings).range(1..=100));
                    ui.label(
                        RichText::new(format!("of {}", recipe.base_servings))
                            .size(11.0)
                            .color(palette.muted),
                    );
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Ingredient check")
                        .size(11.5)
                        .color(palette.text)
                        .strong(),
                );
                if let Some(plan) = plan.filter(|plan| plan.recipe_id == recipe.id) {
                    if plan.requirements.is_empty() {
                        ui.label(
                            RichText::new("This recipe has no resolvable ingredient lines.")
                                .size(11.0)
                                .color(palette.muted),
                        );
                    }
                    for line in &plan.requirements {
                        ui.add_space(4.0);
                        if let Some(error) = &line.error {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} — {error}",
                                    line.ingredient_name,
                                    format_quantity(line.required)
                                ))
                                .size(11.0)
                                .color(palette.danger),
                            );
                        } else if line.missing > 0.0 {
                            ui.label(
                                RichText::new(format!(
                                    "{}: need {} {}, have {} — missing {}",
                                    line.ingredient_name,
                                    format_quantity(line.required),
                                    line.unit,
                                    format_quantity(line.in_stock),
                                    format_quantity(line.missing)
                                ))
                                .size(11.0)
                                .color(palette.warning),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{}: need {} {}, have {}",
                                    line.ingredient_name,
                                    format_quantity(line.required),
                                    line.unit,
                                    format_quantity(line.in_stock)
                                ))
                                .size(11.0)
                                .color(palette.success),
                            );
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if plan.has_missing()
                            && ui
                                .add_enabled(
                                    !plan.requirements.iter().any(|line| line.error.is_some()),
                                    egui::Button::new(
                                        RichText::new("Add missing to shopping")
                                            .size(11.5)
                                            .color(palette.accent),
                                    ),
                                )
                                .clicked()
                        {
                            actions.add_missing = true;
                        }
                        if plan.can_cook() {
                            if ui::primary_button(ui, palette, "Cook").clicked() {
                                actions.cook = true;
                            }
                            ui.label(
                                RichText::new("Stock is deducted only after confirmation.")
                                    .size(10.5)
                                    .color(palette.muted),
                            );
                        }
                    });
                } else {
                    ui.label(
                        RichText::new("Calculating requirements…")
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                ui.add_space(8.0);
                if !recipe.notes.trim().is_empty() {
                    markdown_preview(ui, &recipe.notes, palette);
                }
            });
        });
    });
}

// The weekly planner needs the current week, recipes, custom slots, entries and
// today's marker in one view, so it takes them explicitly.
#[allow(clippy::too_many_arguments)]
fn meal_plan_tab(
    ui: &mut Ui,
    palette: &Palette,
    recipes: &[Recipe],
    slots: &[MealSlot],
    entries: &[MealPlanEntry],
    week_anchor: NaiveDate,
    today: NaiveDate,
    actions: &mut KitchenActions,
) {
    let week_start =
        week_anchor - Duration::days(week_anchor.weekday().num_days_from_monday() as i64);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Meal plan")
                .size(14.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("+ Slot").clicked() {
                actions.new_slot = true;
            }
            if ui.small_button("Next ▶").clicked() {
                actions.shift_week = 1;
            }
            if ui.small_button("Today").clicked() {
                actions.week_today = true;
            }
            if ui.small_button("◀ Previous").clicked() {
                actions.shift_week = -1;
            }
        });
    });
    ui.label(
        RichText::new(format!(
            "{} – {}",
            week_start.format("%d %b"),
            (week_start + Duration::days(6)).format("%d %b %Y")
        ))
        .size(11.0)
        .color(palette.muted),
    );
    ui.add_space(4.0);
    if slots.is_empty() {
        ui.label(
            RichText::new("No meal slots. Add one to start planning.")
                .size(11.0)
                .color(palette.muted),
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for slot in slots {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&slot.name).size(10.5).color(palette.muted));
                if ui.small_button("Edit").clicked() {
                    actions.edit_slot = Some(slot.clone());
                }
                if ui.small_button("×").clicked() {
                    actions.delete_slot = Some(slot.clone());
                }
            });
            ui.separator();
        }
    });
    ui.add_space(8.0);
    for offset in 0..7 {
        let date = week_start + Duration::days(offset);
        let date_entries: Vec<&MealPlanEntry> = entries
            .iter()
            .filter(|entry| entry.plan_date == date)
            .collect();
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(date.format("%A, %d %b").to_string())
                        .size(12.5)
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
            });
            for slot in slots {
                let mut add_recipe = None;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&slot.name)
                            .size(11.0)
                            .color(palette.muted)
                            .strong(),
                    );
                    egui::ComboBox::from_id_salt(("meal_plan_add", date, slot.id))
                        .selected_text("Add recipe…")
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for recipe in recipes {
                                if ui
                                    .selectable_label(
                                        false,
                                        format!(
                                            "{} ({} servings)",
                                            recipe.name, recipe.base_servings
                                        ),
                                    )
                                    .clicked()
                                {
                                    add_recipe = Some(recipe.id);
                                }
                            }
                        });
                });
                if let Some(recipe_id) = add_recipe {
                    actions.meal_add = Some((date, slot.id, recipe_id));
                }
                let slot_entries: Vec<&MealPlanEntry> = date_entries
                    .iter()
                    .copied()
                    .filter(|entry| entry.slot_id == slot.id)
                    .collect();
                for entry in slot_entries {
                    let recipe_name = recipes
                        .iter()
                        .find(|recipe| recipe.id == entry.recipe_id)
                        .map(|recipe| recipe.name.as_str())
                        .unwrap_or("Deleted recipe");
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!(
                                "• {} · {} serving{}",
                                recipe_name,
                                entry.servings,
                                if entry.servings == 1 { "" } else { "s" }
                            ))
                            .size(11.0)
                            .color(palette.text),
                        );
                        if !entry.note.trim().is_empty() {
                            ui.label(
                                RichText::new(entry.note.trim())
                                    .size(10.0)
                                    .color(palette.faint),
                            );
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text("Remove from slot")
                            .clicked()
                        {
                            actions.meal_remove = Some(entry.id);
                        }
                    });
                }
            }
            if date_entries.is_empty() && slots.is_empty() {
                ui.label(
                    RichText::new("Nothing planned.")
                        .size(10.5)
                        .color(palette.muted),
                );
            }
        });
        ui.add_space(6.0);
    }
}

fn shopping_tab(
    ui: &mut Ui,
    palette: &Palette,
    items: &[ShoppingItem],
    name: &mut String,
    quantity: &mut String,
    unit: &mut String,
    actions: &mut KitchenActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Shopping list")
                .size(14.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::primary_button(ui, palette, "Add item").clicked() {
                actions.add_shopping = true;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(name)
                .hint_text("Item name")
                .desired_width(260.0),
        );
        ui.add(
            TextEdit::singleline(quantity)
                .hint_text("Qty")
                .desired_width(70.0),
        );
        ui.add(
            TextEdit::singleline(unit)
                .hint_text("Unit")
                .desired_width(70.0),
        );
    });
    ui.add_space(6.0);
    if items.is_empty() {
        ui.label(
            RichText::new("Shopping list is empty. Add items manually or from a recipe's missing ingredients.")
                .size(11.0)
                .color(palette.muted),
        );
        return;
    }
    for item in items {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut checked = item.checked;
            if ui.checkbox(&mut checked, "").changed() {
                actions.shopping_toggle = Some((item.clone(), checked));
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(&item.name).size(12.0).color(if item.checked {
                    palette.muted
                } else {
                    palette.text
                }));
                ui.label(
                    RichText::new(format!("{} {}", format_quantity(item.quantity), item.unit))
                        .size(10.5)
                        .color(palette.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Delete").clicked() {
                    actions.delete_shopping = Some(item.clone());
                }
            });
        });
    }
}

fn supplements_tab(
    ui: &mut Ui,
    palette: &Palette,
    supplements: &[Supplement],
    intakes: &[SupplementIntake],
    today: NaiveDate,
    actions: &mut KitchenActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Supplements")
                .size(14.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::primary_button(ui, palette, "+ Supplement").clicked() {
                actions.new_supplement = true;
            }
        });
    });
    ui.add_space(6.0);
    if supplements.is_empty() {
        ui.label(
            RichText::new("No supplements saved. Add your current stack and schedule.")
                .size(12.0)
                .color(palette.muted),
        );
        return;
    }
    for supplement in supplements {
        let history: Vec<&SupplementIntake> = intakes
            .iter()
            .filter(|intake| intake.supplement_id == supplement.id)
            .collect();
        let today_intake = history.iter().find(|intake| intake.taken_on == today);
        ui.add_space(4.0);
        ui::card(palette).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&supplement.name)
                                .size(12.5)
                                .color(palette.text)
                                .strong(),
                        );
                        if supplement.active {
                            ui::pill(ui, "Active", palette.success, palette.elevated);
                        } else {
                            ui::pill(ui, "Paused", palette.muted, palette.elevated);
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "{} {}  ·  {}",
                            format_quantity(supplement.dosage),
                            supplement.unit,
                            if supplement.schedule.trim().is_empty() {
                                "No schedule"
                            } else {
                                supplement.schedule.as_str()
                            }
                        ))
                        .size(11.0)
                        .color(palette.muted),
                    );
                    if !supplement.notes.trim().is_empty() {
                        ui.label(
                            RichText::new(supplement.notes.trim())
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Delete").clicked() {
                        actions.delete_supplement = Some(supplement.clone());
                    }
                    if ui.small_button("Edit").clicked() {
                        actions.edit_supplement = Some(supplement.clone());
                    }
                });
            });
            if supplement.active {
                ui.add_space(5.0);
                if let Some(intake) = today_intake {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Taken today")
                                .size(11.0)
                                .color(palette.success),
                        );
                        if ui.small_button("Undo").clicked() {
                            actions.remove_supplement_intake = Some(intake.id);
                        }
                    });
                } else if ui.small_button("Mark taken today").clicked() {
                    actions.take_supplement = Some(supplement.id);
                }
            }
            if !history.is_empty() {
                ui.add_space(4.0);
                egui::CollapsingHeader::new(format!("Intake history ({})", history.len()))
                    .default_open(false)
                    .show(ui, |ui| {
                        for intake in history.iter().copied() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(intake.taken_on.format("%d %b %Y").to_string())
                                        .size(11.0)
                                        .color(palette.text),
                                );
                                if !intake.note.trim().is_empty() {
                                    ui.label(
                                        RichText::new(intake.note.trim())
                                            .size(10.5)
                                            .color(palette.muted),
                                    );
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("Delete").clicked() {
                                        actions.remove_supplement_intake = Some(intake.id);
                                    }
                                });
                            });
                        }
                    });
            }
        });
    }
}

fn format_quantity(value: f64) -> String {
    if (value - value.round()).abs() < 0.0005 {
        format!("{value:.0}")
    } else {
        let formatted = format!("{value:.3}");
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}
