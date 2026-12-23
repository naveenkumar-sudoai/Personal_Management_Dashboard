//! Kitchen loading, recipe scaling, meal plans, shopping and stock deductions.

use chrono::{Datelike, Duration, NaiveDate};
use pcc_core::KITCHEN_MODULE;
use pcc_life::{
    IngredientDraft, MealSlot, MealSlotId, Recipe, RecipeDraft, RecipeId, RecipePlan, ShoppingItem,
    SupplementDraft, SupplementId, SupplementIntakeDraft, SupplementIntakeId,
};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::kitchen_editors::{
    IngredientEditorState, MealSlotEditorState, RecipeEditorState, SupplementEditorState,
};
use crate::sound::SoundEffect;
use crate::state::{KitchenTab, ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_kitchen(&mut self) {
        if self.kitchen.loaded_version != Some(self.data_version) {
            let result = if let Ok(workspace) = &self.workspace {
                (|| -> pcc_core::Result<_> {
                    let ingredients = workspace.kitchen.ingredients()?;
                    let recipes = workspace.kitchen.recipes()?;
                    let meal_slots = workspace.kitchen.meal_slots()?;
                    let supplements = workspace.kitchen.supplements()?;
                    let mut supplement_intakes = Vec::new();
                    for supplement in &supplements {
                        supplement_intakes
                            .extend(workspace.kitchen.supplement_intakes(supplement.id)?);
                    }
                    let shopping = workspace.kitchen.shopping_items()?;
                    let today = workspace
                        .kitchen
                        .meal_plan_entries(self.current_date, self.current_date)?;
                    Ok((
                        ingredients,
                        recipes,
                        meal_slots,
                        supplements,
                        supplement_intakes,
                        shopping,
                        today,
                    ))
                })()
            } else {
                return;
            };
            match result {
                Ok((
                    ingredients,
                    recipes,
                    meal_slots,
                    supplements,
                    supplement_intakes,
                    shopping,
                    today,
                )) => {
                    self.kitchen.ingredients = ingredients;
                    self.kitchen.recipes = recipes;
                    self.kitchen.meal_slots = meal_slots;
                    self.kitchen.supplements = supplements;
                    self.kitchen.supplement_intakes = supplement_intakes;
                    self.kitchen.shopping = shopping;
                    self.kitchen.today_meal_entries = today;
                    self.kitchen.loaded_version = Some(self.data_version);
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load kitchen data: {error}"),
                ),
            }
        }

        if let Some(selected) = self.kitchen.selected_recipe
            && !self
                .kitchen
                .recipes
                .iter()
                .any(|recipe| recipe.id == selected)
        {
            self.kitchen.selected_recipe = None;
            self.kitchen.recipe_plan = None;
            self.kitchen.plan_key = None;
        }
        if self.kitchen.selected_recipe.is_none() {
            self.kitchen.selected_recipe = self.kitchen.recipes.first().map(|recipe| recipe.id);
            self.kitchen.plan_key = None;
        }
        if let Some(selected) = self.kitchen.selected_recipe
            && let Some(recipe) = self
                .kitchen
                .recipes
                .iter()
                .find(|recipe| recipe.id == selected)
            && self.kitchen.recipe_servings == 0
        {
            self.kitchen.recipe_servings = recipe.base_servings;
            self.kitchen.plan_key = None;
        }

        let week_start = start_of_week(self.kitchen.meal_week);
        if self.kitchen.meal_week_key != Some((week_start, self.data_version)) {
            let result = if let Ok(workspace) = &self.workspace {
                workspace
                    .kitchen
                    .meal_plan_entries(week_start, week_start + Duration::days(6))
            } else {
                return;
            };
            match result {
                Ok(entries) => {
                    self.kitchen.meal_entries = entries;
                    self.kitchen.meal_week_key = Some((week_start, self.data_version));
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load the meal plan: {error}"),
                ),
            }
        }

        let Some(selected) = self.kitchen.selected_recipe else {
            self.kitchen.recipe_plan = None;
            self.kitchen.plan_key = None;
            return;
        };
        let Some(recipe) = self
            .kitchen
            .recipes
            .iter()
            .find(|recipe| recipe.id == selected)
        else {
            return;
        };
        let servings = if self.kitchen.recipe_servings == 0 {
            recipe.base_servings
        } else {
            self.kitchen.recipe_servings
        };
        let key = (selected, servings, self.data_version);
        if self.kitchen.plan_key == Some(key) {
            return;
        }
        let plan = if let Ok(workspace) = &self.workspace {
            workspace.kitchen.recipe_plan(selected, servings)
        } else {
            return;
        };
        match plan {
            Ok(plan) => {
                self.kitchen.recipe_plan = Some(plan);
                self.kitchen.recipe_servings = servings;
                self.kitchen.plan_key = Some(key);
            }
            Err(error) => {
                self.kitchen.recipe_plan = None;
                self.kitchen.plan_key = Some(key);
                self.toast(
                    ToastKind::Error,
                    format!("Could not calculate the recipe: {error}"),
                );
            }
        }
    }

    pub(crate) fn go_to_kitchen(&mut self, tab: KitchenTab) {
        self.set_kitchen_tab(tab);
        self.navigate_to(KITCHEN_MODULE);
    }

    pub(crate) fn set_kitchen_tab(&mut self, tab: KitchenTab) {
        self.kitchen.tab = tab;
    }

    pub(crate) fn select_recipe(&mut self, recipe_id: RecipeId) {
        if self.kitchen.selected_recipe != Some(recipe_id) {
            self.kitchen.selected_recipe = Some(recipe_id);
            self.kitchen.recipe_servings = self
                .kitchen
                .recipes
                .iter()
                .find(|recipe| recipe.id == recipe_id)
                .map(|recipe| recipe.base_servings)
                .unwrap_or(1);
            self.kitchen.plan_key = None;
        }
    }

    pub(crate) fn shift_kitchen_week(&mut self, weeks: i64) {
        self.kitchen.meal_week += Duration::days(weeks * 7);
        self.kitchen.meal_week_key = None;
    }

    pub(crate) fn kitchen_week_today(&mut self) {
        self.kitchen.meal_week = self.current_date;
        self.kitchen.meal_week_key = None;
    }

    pub(crate) fn open_new_ingredient(&mut self) {
        self.close_other_modals();
        self.ingredient_editor = Some(IngredientEditorState::new());
    }

    pub(crate) fn open_ingredient_editor(&mut self, ingredient: &pcc_life::Ingredient) {
        self.close_other_modals();
        self.ingredient_editor = Some(IngredientEditorState::from_ingredient(ingredient));
    }

    pub(crate) fn save_ingredient_from_editor(&mut self, draft: IngredientDraft) {
        let id = self
            .ingredient_editor
            .as_ref()
            .and_then(|editor| editor.ingredient_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.ingredient_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match id {
                Some(id) => workspace
                    .kitchen
                    .update_ingredient(id, draft, now_utc())
                    .map(|_| "Ingredient updated."),
                None => workspace
                    .kitchen
                    .create_ingredient(draft, now_utc())
                    .map(|_| "Ingredient added."),
            }
        };
        match result {
            Ok(message) => {
                self.ingredient_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.ingredient_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_ingredient(&mut self, ingredient: &pcc_life::Ingredient) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_ingredient(ingredient));
    }

    pub(crate) fn delete_ingredient(&mut self, id: pcc_life::IngredientId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_ingredient(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Ingredient deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn open_new_recipe(&mut self) {
        self.close_other_modals();
        self.recipe_editor = Some(RecipeEditorState::new());
    }

    pub(crate) fn open_recipe_editor(&mut self, recipe: &Recipe) {
        self.close_other_modals();
        self.recipe_editor = Some(RecipeEditorState::from_recipe(recipe));
    }

    pub(crate) fn save_recipe_from_editor(&mut self, draft: RecipeDraft) {
        let id = self
            .recipe_editor
            .as_ref()
            .and_then(|editor| editor.recipe_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.recipe_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match id {
                Some(id) => workspace
                    .kitchen
                    .update_recipe(id, draft, now_utc())
                    .map(|recipe| (recipe.id, recipe.base_servings, "Recipe updated.")),
                None => workspace
                    .kitchen
                    .create_recipe(draft, now_utc())
                    .map(|recipe| (recipe.id, recipe.base_servings, "Recipe added.")),
            }
        };
        match result {
            Ok((id, base_servings, message)) => {
                self.recipe_editor = None;
                self.kitchen.selected_recipe = Some(id);
                self.kitchen.recipe_servings = base_servings;
                self.kitchen.plan_key = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.recipe_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_recipe(&mut self, recipe: &Recipe) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_recipe(recipe));
    }

    pub(crate) fn delete_recipe(&mut self, id: RecipeId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_recipe(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                if self.kitchen.selected_recipe == Some(id) {
                    self.kitchen.selected_recipe = None;
                }
                self.invalidate_data();
                self.toast(ToastKind::Success, "Recipe deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn add_recipe_missing_to_shopping(&mut self, recipe_id: RecipeId, servings: u32) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .kitchen
                .add_missing_to_shopping_list(recipe_id, servings, now_utc())
        };
        match result {
            Ok(0) => self.toast(
                ToastKind::Info,
                "Nothing is missing for that recipe at this serving size.",
            ),
            Ok(count) => {
                self.invalidate_data();
                self.toast(
                    ToastKind::Success,
                    format!(
                        "Added {} missing {} to the shopping list.",
                        count,
                        if count == 1 {
                            "ingredient"
                        } else {
                            "ingredients"
                        }
                    ),
                );
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn ask_cook_recipe(&mut self, recipe_id: RecipeId, servings: u32) {
        let Some(recipe) = self
            .kitchen
            .recipes
            .iter()
            .find(|recipe| recipe.id == recipe_id)
            .cloned()
        else {
            return;
        };
        let plan = if let Some(plan) = &self.kitchen.recipe_plan
            && plan.recipe_id == recipe_id
            && plan.servings == servings
        {
            plan.clone()
        } else if let Ok(workspace) = &self.workspace {
            match workspace.kitchen.recipe_plan(recipe_id, servings) {
                Ok(plan) => plan,
                Err(error) => {
                    self.toast(ToastKind::Error, error.to_string());
                    return;
                }
            }
        } else {
            return;
        };
        if plan.requirements.iter().any(|line| line.error.is_some()) {
            self.toast(
                ToastKind::Error,
                "Fix the unit mismatch before cooking this recipe.",
            );
            return;
        }
        if !plan.can_cook() {
            self.toast(
                ToastKind::Error,
                "Not enough stock. Add the missing ingredients to the shopping list first.",
            );
            return;
        }
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::cook_recipe(&recipe, servings, &plan));
    }

    pub(crate) fn cook_recipe(&mut self, recipe_id: RecipeId, servings: u32) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .kitchen
                .cook_recipe(recipe_id, servings, now_utc())
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(
                    ToastKind::Success,
                    "Recipe cooked. Pantry stock was deducted.",
                );
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn open_new_supplement(&mut self) {
        self.close_other_modals();
        self.supplement_editor = Some(SupplementEditorState::new());
    }

    pub(crate) fn open_supplement_editor(&mut self, supplement: &pcc_life::Supplement) {
        self.close_other_modals();
        self.supplement_editor = Some(SupplementEditorState::from_supplement(supplement));
    }

    pub(crate) fn save_supplement_from_editor(&mut self, draft: SupplementDraft) {
        let id = self
            .supplement_editor
            .as_ref()
            .and_then(|editor| editor.supplement_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.supplement_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match id {
                Some(id) => workspace
                    .kitchen
                    .update_supplement(id, draft, now_utc())
                    .map(|_| "Supplement updated."),
                None => workspace
                    .kitchen
                    .create_supplement(draft, now_utc())
                    .map(|_| "Supplement added."),
            }
        };
        match result {
            Ok(message) => {
                self.supplement_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.supplement_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_supplement(&mut self, supplement: &pcc_life::Supplement) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_supplement(supplement));
    }

    pub(crate) fn delete_supplement(&mut self, id: SupplementId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_supplement(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Supplement deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn log_supplement_intake_today(&mut self, supplement_id: SupplementId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.log_supplement_intake(
                supplement_id,
                SupplementIntakeDraft {
                    taken_on: self.current_date,
                    note: String::new(),
                },
                now_utc(),
            )
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.toast(ToastKind::Success, "Supplement intake recorded.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn delete_supplement_intake(&mut self, id: SupplementIntakeId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_supplement_intake(id)
        };
        match result {
            Ok(()) => {
                self.invalidate_data();
                self.toast(ToastKind::Success, "Supplement intake removed.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn open_new_meal_slot(&mut self) {
        self.close_other_modals();
        self.meal_slot_editor = Some(MealSlotEditorState::new());
    }

    pub(crate) fn open_meal_slot_editor(&mut self, slot: &MealSlot) {
        self.close_other_modals();
        self.meal_slot_editor = Some(MealSlotEditorState::from_slot(slot));
    }

    pub(crate) fn save_meal_slot_from_editor(&mut self, id: Option<MealSlotId>, name: String) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                let _ = id;
                return;
            };
            match id {
                Some(id) => workspace
                    .kitchen
                    .update_meal_slot(id, &name, now_utc())
                    .map(|()| "Meal slot renamed."),
                None => workspace
                    .kitchen
                    .create_meal_slot(&name, now_utc())
                    .map(|_| "Meal slot added."),
            }
        };
        match result {
            Ok(message) => {
                self.meal_slot_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.meal_slot_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_meal_slot(&mut self, slot: &MealSlot) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_meal_slot(slot));
    }

    pub(crate) fn delete_meal_slot(&mut self, id: MealSlotId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_meal_slot(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Meal slot deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn add_meal_plan_entry(
        &mut self,
        date: NaiveDate,
        slot_id: MealSlotId,
        recipe_id: RecipeId,
    ) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .kitchen
                .add_meal_plan_entry(date, slot_id, recipe_id, 0, "", now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::TaskCreated);
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn remove_meal_plan_entry(&mut self, id: pcc_life::MealPlanEntryId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_meal_plan_entry(id)
        };
        match result {
            Ok(()) => self.invalidate_data(),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn add_shopping_item(&mut self) {
        let name = self.kitchen.new_shopping_name.trim().to_owned();
        if name.is_empty() {
            self.toast(ToastKind::Info, "Enter a shopping item name first.");
            return;
        }
        let quantity = if self.kitchen.new_shopping_quantity.trim().is_empty() {
            1.0
        } else {
            match self.kitchen.new_shopping_quantity.trim().parse::<f64>() {
                Ok(quantity) => quantity,
                Err(_) => {
                    self.toast(ToastKind::Error, "Quantity must be a number.");
                    return;
                }
            }
        };
        let unit = if self.kitchen.new_shopping_unit.trim().is_empty() {
            "pcs"
        } else {
            self.kitchen.new_shopping_unit.trim()
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .kitchen
                .create_shopping_item(&name, quantity, unit, now_utc())
        };
        match result {
            Ok(_) => {
                self.kitchen.new_shopping_name.clear();
                self.kitchen.new_shopping_quantity.clear();
                self.kitchen.new_shopping_unit.clear();
                self.invalidate_data();
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn toggle_shopping_item(&mut self, item: ShoppingItem, checked: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .kitchen
                .set_shopping_checked(&item, checked, now_utc())
        };
        match result {
            Ok(()) => self.invalidate_data(),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn ask_delete_shopping_item(&mut self, item: &ShoppingItem) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_shopping_item(item));
    }

    pub(crate) fn delete_shopping_item(&mut self, id: pcc_life::ShoppingItemId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.kitchen.delete_shopping_item(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Shopping item deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }
}

fn start_of_week(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

// Keep the recipe plan type visible for future cross-module projections.
#[allow(dead_code)]
fn _recipe_plan(_: RecipePlan) {}
