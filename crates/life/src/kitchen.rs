//! Kitchen ingredients, recipes, scaling, meal plans, supplements and shopping.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use serde::{Deserialize, Serialize};

use crate::ids::{
    IngredientId, MealPlanEntryId, MealSlotId, RecipeId, RecipeIngredientId, ShoppingItemId,
    SupplementId, SupplementIntakeId,
};

/// Maximum ingredient name length.
pub const MAX_INGREDIENT_NAME_CHARS: usize = 120;
/// Maximum ingredient category length.
pub const MAX_INGREDIENT_CATEGORY_CHARS: usize = 80;
/// Maximum ingredient location length.
pub const MAX_INGREDIENT_LOCATION_CHARS: usize = 160;
/// Maximum comma-separated aliases length.
pub const MAX_INGREDIENT_ALIASES_CHARS: usize = 500;
/// Maximum alias count per ingredient.
pub const MAX_INGREDIENT_ALIAS_COUNT: usize = 20;
/// Maximum unit text length.
pub const MAX_UNIT_CHARS: usize = 40;
/// Maximum notes length.
pub const MAX_KITCHEN_NOTES_CHARS: usize = 20_000;
/// Maximum recipe ingredient count.
pub const MAX_RECIPE_INGREDIENTS: usize = 100;

/// A pantry ingredient and its current stock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ingredient {
    /// Identifier.
    pub id: IngredientId,
    /// Required name.
    pub name: String,
    /// Free-form category such as "Grains" or "Spices".
    pub category: String,
    /// Current stock quantity.
    pub stock_quantity: f64,
    /// Unit of the stock quantity.
    pub stock_unit: String,
    /// Low-stock threshold in stock units; zero disables the threshold.
    pub reorder_threshold: f64,
    /// Optional notes.
    pub notes: String,
    /// Comma-separated alternative names.
    pub aliases: String,
    /// Storage location.
    pub location: String,
    /// Optional expiry date.
    pub expires_on: Option<NaiveDate>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl Ingredient {
    /// Whether stock is empty or has reached the configured threshold.
    pub fn is_low_stock(&self) -> bool {
        self.stock_quantity <= 0.0
            || (self.reorder_threshold > 0.0 && self.stock_quantity <= self.reorder_threshold)
    }

    /// Whether the ingredient has expired before the given date.
    pub fn is_expired(&self, date: NaiveDate) -> bool {
        self.expires_on.is_some_and(|expires| expires < date)
    }

    /// Whether the ingredient expires on or within the given number of days.
    pub fn is_expiring_soon(&self, date: NaiveDate, days: i64) -> bool {
        self.expires_on.is_some_and(|expires| {
            expires >= date && expires <= date + chrono::Duration::days(days)
        })
    }

    /// Render the normalized alias list.
    pub fn alias_list(&self) -> impl Iterator<Item = &str> {
        self.aliases
            .split(',')
            .map(str::trim)
            .filter(|alias| !alias.is_empty())
    }
}

/// User-entered ingredient fields.
#[derive(Clone, Debug, PartialEq)]
pub struct IngredientDraft {
    /// Required name.
    pub name: String,
    /// Free-form category.
    pub category: String,
    /// Current stock quantity.
    pub stock_quantity: f64,
    /// Unit of the stock quantity.
    pub stock_unit: String,
    /// Low-stock threshold.
    pub reorder_threshold: f64,
    /// Optional notes.
    pub notes: String,
    /// Comma-separated alternative names.
    pub aliases: String,
    /// Storage location.
    pub location: String,
    /// Optional expiry date.
    pub expires_on: Option<NaiveDate>,
}

impl IngredientDraft {
    /// Start a blank ingredient.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            category: String::new(),
            stock_quantity: 0.0,
            stock_unit: String::new(),
            reorder_threshold: 0.0,
            notes: String::new(),
            aliases: String::new(),
            location: String::new(),
            expires_on: None,
        }
    }
}

impl Default for IngredientDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// One ingredient line on a recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecipeIngredient {
    /// Identifier.
    pub id: RecipeIngredientId,
    /// Owning recipe.
    pub recipe_id: RecipeId,
    /// Referenced ingredient.
    pub ingredient_id: IngredientId,
    /// Quantity in the recipe's unit.
    pub quantity: f64,
    /// Unit used by the recipe line.
    pub unit: String,
    /// Optional preparation note.
    pub note: String,
}

/// User-entered recipe ingredient line.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeIngredientDraft {
    /// Referenced ingredient.
    pub ingredient_id: IngredientId,
    /// Quantity in the line's unit.
    pub quantity: f64,
    /// Unit used by the line.
    pub unit: String,
    /// Optional note.
    pub note: String,
}

/// A recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Identifier.
    pub id: RecipeId,
    /// Required name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Number of servings the ingredient quantities produce.
    pub base_servings: u32,
    /// Preparation minutes.
    pub prep_minutes: u32,
    /// Cooking minutes.
    pub cook_minutes: u32,
    /// Notes or method, Markdown-friendly.
    pub notes: String,
    /// Ingredient lines.
    pub ingredients: Vec<RecipeIngredient>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl Recipe {
    /// Total time in minutes.
    pub fn total_minutes(&self) -> u32 {
        self.prep_minutes.saturating_add(self.cook_minutes)
    }
}

/// User-entered recipe fields.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeDraft {
    /// Required name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Base servings.
    pub base_servings: u32,
    /// Preparation minutes.
    pub prep_minutes: u32,
    /// Cooking minutes.
    pub cook_minutes: u32,
    /// Notes.
    pub notes: String,
    /// Ingredient lines.
    pub ingredients: Vec<RecipeIngredientDraft>,
}

impl RecipeDraft {
    /// Start a recipe that serves two.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            base_servings: 2,
            prep_minutes: 0,
            cook_minutes: 0,
            notes: String::new(),
            ingredients: Vec::new(),
        }
    }
}

impl Default for RecipeDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// How much of one ingredient a scaled recipe needs.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeRequirement {
    /// Ingredient.
    pub ingredient_id: IngredientId,
    /// Display name.
    pub ingredient_name: String,
    /// Required quantity in the ingredient's stock unit.
    pub required: f64,
    /// Current stock quantity.
    pub in_stock: f64,
    /// Missing quantity, or zero when stock is enough.
    pub missing: f64,
    /// Stock unit.
    pub unit: String,
    /// Unit conversion problem, when the recipe line cannot be compared.
    pub error: Option<String>,
}

/// Scaled requirements for a recipe.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipePlan {
    /// Recipe identifier.
    pub recipe_id: RecipeId,
    /// Requested servings.
    pub servings: u32,
    /// Base servings on the recipe.
    pub base_servings: u32,
    /// Ingredient requirements, sorted by ingredient name.
    pub requirements: Vec<RecipeRequirement>,
}

impl RecipePlan {
    /// Whether every ingredient has enough stock and a compatible unit.
    pub fn can_cook(&self) -> bool {
        self.requirements
            .iter()
            .all(|line| line.error.is_none() && line.missing <= 0.0)
    }

    /// Whether any ingredient is short.
    pub fn has_missing(&self) -> bool {
        self.requirements.iter().any(|line| line.missing > 0.0)
    }

    /// Requirements with a positive shortfall.
    pub fn missing_lines(&self) -> impl Iterator<Item = &RecipeRequirement> {
        self.requirements.iter().filter(|line| line.missing > 0.0)
    }
}

/// A meal-plan column such as Breakfast or Dinner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MealSlot {
    /// Identifier.
    pub id: MealSlotId,
    /// Display name.
    pub name: String,
    /// Sort order.
    pub position: u32,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// A recipe planned in one slot on one date.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MealPlanEntry {
    /// Identifier.
    pub id: MealPlanEntryId,
    /// Local date.
    pub plan_date: NaiveDate,
    /// Meal slot.
    pub slot_id: MealSlotId,
    /// Planned recipe.
    pub recipe_id: RecipeId,
    /// Servings to cook.
    pub servings: u32,
    /// Optional plan note.
    pub note: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// A supplement in the user's stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Supplement {
    /// Identifier.
    pub id: SupplementId,
    /// Required name.
    pub name: String,
    /// Dosage amount.
    pub dosage: f64,
    /// Dosage unit.
    pub unit: String,
    /// Free-form schedule (for example "After breakfast").
    pub schedule: String,
    /// Optional notes.
    pub notes: String,
    /// Whether the supplement is active.
    pub active: bool,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// User-entered supplement fields.
#[derive(Clone, Debug, PartialEq)]
pub struct SupplementDraft {
    /// Required name.
    pub name: String,
    /// Dosage amount.
    pub dosage: f64,
    /// Dosage unit.
    pub unit: String,
    /// Schedule text.
    pub schedule: String,
    /// Notes.
    pub notes: String,
    /// Active flag.
    pub active: bool,
}

impl SupplementDraft {
    /// Start a supplement.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            dosage: 0.0,
            unit: String::new(),
            schedule: String::new(),
            notes: String::new(),
            active: true,
        }
    }
}

impl Default for SupplementDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// One recorded supplement intake.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupplementIntake {
    /// Identifier.
    pub id: SupplementIntakeId,
    /// Supplement.
    pub supplement_id: SupplementId,
    /// Local date on which it was taken.
    pub taken_on: NaiveDate,
    /// Optional note.
    pub note: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
}

/// User-entered supplement-intake fields.
#[derive(Clone, Debug, PartialEq)]
pub struct SupplementIntakeDraft {
    /// Local date taken.
    pub taken_on: NaiveDate,
    /// Optional note.
    pub note: String,
}

/// An item on the shopping list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShoppingItem {
    /// Identifier.
    pub id: ShoppingItemId,
    /// Display name.
    pub name: String,
    /// Quantity.
    pub quantity: f64,
    /// Unit.
    pub unit: String,
    /// Whether the item has been purchased.
    pub checked: bool,
    /// Linked pantry ingredient, when generated.
    pub ingredient_id: Option<IngredientId>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// A precise stock deduction requested by cooking.
#[derive(Clone, Debug, PartialEq)]
pub struct StockDeduction {
    /// Ingredient.
    pub ingredient_id: IngredientId,
    /// Amount in the ingredient's stock unit.
    pub quantity: f64,
}

/// Persistence operations for the kitchen.
pub trait KitchenRepository: Send + Sync {
    /// All ingredients.
    fn ingredients(&self) -> Result<Vec<Ingredient>>;
    /// Look up one ingredient.
    fn ingredient(&self, id: IngredientId) -> Result<Option<Ingredient>>;
    /// Insert or update an ingredient.
    fn save_ingredient(&self, ingredient: &Ingredient) -> Result<()>;
    /// Delete an ingredient.
    fn delete_ingredient(&self, id: IngredientId) -> Result<()>;
    /// All recipes with ingredients.
    fn recipes(&self) -> Result<Vec<Recipe>>;
    /// Look up one recipe.
    fn recipe(&self, id: RecipeId) -> Result<Option<Recipe>>;
    /// Insert or update a recipe and replace its ingredient lines.
    fn save_recipe(&self, recipe: &Recipe) -> Result<()>;
    /// Delete a recipe.
    fn delete_recipe(&self, id: RecipeId) -> Result<()>;
    /// Meal slots in position order.
    fn meal_slots(&self) -> Result<Vec<MealSlot>>;
    /// Insert or update a meal slot.
    fn save_meal_slot(&self, slot: &MealSlot) -> Result<()>;
    /// Delete a meal slot and its planned meals.
    fn delete_meal_slot(&self, id: MealSlotId) -> Result<()>;
    /// Meal-plan entries between dates.
    fn meal_plan_entries(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<MealPlanEntry>>;
    /// Meal-plan entry for one date and slot.
    fn meal_plan_entry(
        &self,
        date: NaiveDate,
        slot_id: MealSlotId,
    ) -> Result<Option<MealPlanEntry>>;
    /// Insert or update a meal-plan entry.
    fn save_meal_plan_entry(&self, entry: &MealPlanEntry) -> Result<()>;
    /// Delete a meal-plan entry.
    fn delete_meal_plan_entry(&self, id: MealPlanEntryId) -> Result<()>;
    /// All supplements.
    fn supplements(&self) -> Result<Vec<Supplement>>;
    /// Insert or update a supplement.
    fn save_supplement(&self, supplement: &Supplement) -> Result<()>;
    /// Delete a supplement.
    fn delete_supplement(&self, id: SupplementId) -> Result<()>;
    /// Intake history for one supplement, newest first.
    fn supplement_intakes(&self, supplement_id: SupplementId) -> Result<Vec<SupplementIntake>>;
    /// Insert or update a supplement intake.
    fn save_supplement_intake(&self, intake: &SupplementIntake) -> Result<()>;
    /// Delete a supplement intake.
    fn delete_supplement_intake(&self, id: SupplementIntakeId) -> Result<()>;
    /// All shopping items.
    fn shopping_items(&self) -> Result<Vec<ShoppingItem>>;
    /// Insert or update a shopping item.
    fn save_shopping_item(&self, item: &ShoppingItem) -> Result<()>;
    /// Delete a shopping item.
    fn delete_shopping_item(&self, id: ShoppingItemId) -> Result<()>;
    /// Atomically subtract stock after checking every ingredient.
    fn deduct_stock(&self, deductions: &[StockDeduction], now: DateTime<Utc>) -> Result<()>;
}

/// Kitchen validation, scaling, meal planning and shopping operations.
#[derive(Clone, Debug)]
pub struct KitchenService<R> {
    repository: R,
}

impl<R: KitchenRepository> KitchenService<R> {
    /// Wrap a kitchen repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// All ingredients.
    pub fn ingredients(&self) -> Result<Vec<Ingredient>> {
        self.repository.ingredients()
    }

    /// Look up an ingredient.
    pub fn ingredient(&self, id: IngredientId) -> Result<Option<Ingredient>> {
        self.repository.ingredient(id)
    }

    /// Create an ingredient.
    pub fn create_ingredient(
        &self,
        draft: IngredientDraft,
        now: DateTime<Utc>,
    ) -> Result<Ingredient> {
        let draft = normalize_ingredient(draft)?;
        let ingredient = Ingredient {
            id: IngredientId::new(),
            name: draft.name,
            category: draft.category,
            stock_quantity: draft.stock_quantity,
            stock_unit: draft.stock_unit,
            reorder_threshold: draft.reorder_threshold,
            notes: draft.notes,
            aliases: draft.aliases,
            location: draft.location,
            expires_on: draft.expires_on,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_ingredient(&ingredient)?;
        Ok(ingredient)
    }

    /// Update an ingredient.
    pub fn update_ingredient(
        &self,
        id: IngredientId,
        draft: IngredientDraft,
        now: DateTime<Utc>,
    ) -> Result<Ingredient> {
        let draft = normalize_ingredient(draft)?;
        let existing = self
            .repository
            .ingredient(id)?
            .ok_or_else(|| PccError::not_found("That ingredient no longer exists."))?;
        let updated = Ingredient {
            name: draft.name,
            category: draft.category,
            stock_quantity: draft.stock_quantity,
            stock_unit: draft.stock_unit,
            reorder_threshold: draft.reorder_threshold,
            notes: draft.notes,
            aliases: draft.aliases,
            location: draft.location,
            expires_on: draft.expires_on,
            updated_at: now,
            ..existing
        };
        self.repository.save_ingredient(&updated)?;
        Ok(updated)
    }

    /// Delete an ingredient.
    pub fn delete_ingredient(&self, id: IngredientId) -> Result<()> {
        self.repository.delete_ingredient(id)
    }

    /// All recipes.
    pub fn recipes(&self) -> Result<Vec<Recipe>> {
        self.repository.recipes()
    }

    /// Look up a recipe.
    pub fn recipe(&self, id: RecipeId) -> Result<Option<Recipe>> {
        self.repository.recipe(id)
    }

    /// Create a recipe.
    pub fn create_recipe(&self, draft: RecipeDraft, now: DateTime<Utc>) -> Result<Recipe> {
        let draft = normalize_recipe(draft)?;
        let id = RecipeId::new();
        let recipe = Recipe {
            id,
            name: draft.name,
            description: draft.description,
            base_servings: draft.base_servings,
            prep_minutes: draft.prep_minutes,
            cook_minutes: draft.cook_minutes,
            notes: draft.notes,
            ingredients: ingredients_from_draft(id, draft.ingredients),
            created_at: now,
            updated_at: now,
        };
        self.repository.save_recipe(&recipe)?;
        Ok(recipe)
    }

    /// Update a recipe.
    pub fn update_recipe(
        &self,
        id: RecipeId,
        draft: RecipeDraft,
        now: DateTime<Utc>,
    ) -> Result<Recipe> {
        let draft = normalize_recipe(draft)?;
        let existing = self
            .repository
            .recipe(id)?
            .ok_or_else(|| PccError::not_found("That recipe no longer exists."))?;
        let updated = Recipe {
            name: draft.name,
            description: draft.description,
            base_servings: draft.base_servings,
            prep_minutes: draft.prep_minutes,
            cook_minutes: draft.cook_minutes,
            notes: draft.notes,
            ingredients: ingredients_from_draft(id, draft.ingredients),
            updated_at: now,
            ..existing
        };
        self.repository.save_recipe(&updated)?;
        Ok(updated)
    }

    /// Delete a recipe.
    pub fn delete_recipe(&self, id: RecipeId) -> Result<()> {
        self.repository.delete_recipe(id)
    }

    /// Compute scaled ingredient requirements and missing stock.
    pub fn recipe_plan(&self, recipe_id: RecipeId, servings: u32) -> Result<RecipePlan> {
        if servings == 0 {
            return Err(PccError::validation("Servings must be at least one."));
        }
        let recipe = self
            .repository
            .recipe(recipe_id)?
            .ok_or_else(|| PccError::not_found("That recipe no longer exists."))?;
        let ingredients = self.repository.ingredients()?;
        let mut by_id: BTreeMap<IngredientId, &Ingredient> = BTreeMap::new();
        for ingredient in &ingredients {
            by_id.insert(ingredient.id, ingredient);
        }
        let scale = f64::from(servings) / f64::from(recipe.base_servings);
        let mut required: BTreeMap<IngredientId, (f64, Option<String>)> = BTreeMap::new();
        for line in &recipe.ingredients {
            let Some(ingredient) = by_id.get(&line.ingredient_id) else {
                continue;
            };
            let converted = convert_unit(line.quantity * scale, &line.unit, &ingredient.stock_unit);
            let entry = required.entry(ingredient.id).or_insert((0.0, None));
            match converted {
                Some(quantity) => entry.0 += quantity,
                None => {
                    entry.1 = Some(format!(
                        "Cannot convert {} to {}",
                        line.unit, ingredient.stock_unit
                    ));
                }
            }
        }
        let mut requirements = Vec::new();
        for (ingredient_id, (quantity, error)) in required {
            let Some(ingredient) = by_id.get(&ingredient_id) else {
                continue;
            };
            let missing = if error.is_none() {
                (quantity - ingredient.stock_quantity).max(0.0)
            } else {
                0.0
            };
            requirements.push(RecipeRequirement {
                ingredient_id,
                ingredient_name: ingredient.name.clone(),
                required: quantity,
                in_stock: ingredient.stock_quantity,
                missing,
                unit: ingredient.stock_unit.clone(),
                error,
            });
        }
        requirements.sort_by(|left, right| {
            left.ingredient_name
                .to_lowercase()
                .cmp(&right.ingredient_name.to_lowercase())
        });
        Ok(RecipePlan {
            recipe_id,
            servings,
            base_servings: recipe.base_servings,
            requirements,
        })
    }

    /// Deduct stock for a recipe. Callers must obtain explicit user confirmation first.
    pub fn cook_recipe(
        &self,
        recipe_id: RecipeId,
        servings: u32,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let plan = self.recipe_plan(recipe_id, servings)?;
        if plan.requirements.iter().any(|line| line.error.is_some()) {
            return Err(PccError::validation(
                "Some recipe units cannot be converted to pantry stock units. Fix the units first.",
            ));
        }
        if !plan.can_cook() {
            return Err(PccError::validation(
                "Not enough stock to cook this recipe. Add the missing ingredients to the shopping list first.",
            ));
        }
        let deductions: Vec<StockDeduction> = plan
            .requirements
            .iter()
            .filter(|line| line.required > 0.0)
            .map(|line| StockDeduction {
                ingredient_id: line.ingredient_id,
                quantity: line.required,
            })
            .collect();
        self.repository.deduct_stock(&deductions, now)
    }

    /// Add scaled missing ingredients to the shopping list, merging unchecked matches.
    pub fn add_missing_to_shopping_list(
        &self,
        recipe_id: RecipeId,
        servings: u32,
        now: DateTime<Utc>,
    ) -> Result<usize> {
        let plan = self.recipe_plan(recipe_id, servings)?;
        let missing: Vec<&RecipeRequirement> = plan
            .missing_lines()
            .filter(|line| line.error.is_none())
            .collect();
        if missing.is_empty() {
            return Ok(0);
        }
        let mut items = self.repository.shopping_items()?;
        let mut added = 0;
        for line in missing {
            if let Some(existing) = items.iter_mut().find(|item| {
                !item.checked
                    && item.ingredient_id == Some(line.ingredient_id)
                    && normalize_unit(&item.unit) == normalize_unit(&line.unit)
            }) {
                existing.quantity += line.missing;
                existing.updated_at = now;
                self.repository.save_shopping_item(existing)?;
            } else {
                let item = ShoppingItem {
                    id: ShoppingItemId::new(),
                    name: line.ingredient_name.clone(),
                    quantity: line.missing,
                    unit: line.unit.clone(),
                    checked: false,
                    ingredient_id: Some(line.ingredient_id),
                    created_at: now,
                    updated_at: now,
                };
                self.repository.save_shopping_item(&item)?;
                items.push(item);
            }
            added += 1;
        }
        Ok(added)
    }

    /// Meal slots in order.
    pub fn meal_slots(&self) -> Result<Vec<MealSlot>> {
        self.repository.meal_slots()
    }

    /// Create a meal slot at the end.
    pub fn create_meal_slot(&self, name: &str, now: DateTime<Utc>) -> Result<MealSlot> {
        let name = normalize_name(name, "A meal slot needs a name.")?;
        let position = self
            .repository
            .meal_slots()?
            .iter()
            .map(|slot| slot.position)
            .max()
            .unwrap_or(0)
            + 1;
        let slot = MealSlot {
            id: MealSlotId::new(),
            name,
            position,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_meal_slot(&slot)?;
        Ok(slot)
    }

    /// Rename a meal slot.
    pub fn update_meal_slot(&self, id: MealSlotId, name: &str, now: DateTime<Utc>) -> Result<()> {
        let name = normalize_name(name, "A meal slot needs a name.")?;
        let existing = self
            .repository
            .meal_slots()?
            .into_iter()
            .find(|slot| slot.id == id)
            .ok_or_else(|| PccError::not_found("That meal slot no longer exists."))?;
        self.repository.save_meal_slot(&MealSlot {
            name,
            updated_at: now,
            ..existing
        })
    }

    /// Delete a meal slot and its plan entries.
    pub fn delete_meal_slot(&self, id: MealSlotId) -> Result<()> {
        self.repository.delete_meal_slot(id)
    }

    /// Meal-plan entries in a date range.
    pub fn meal_plan_entries(
        &self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<MealPlanEntry>> {
        self.repository.meal_plan_entries(start, end)
    }

    /// Replace a slot (date + slot) with zero or one recipe. Use
    /// [`Self::add_meal_plan_entry`] to add additional recipes to a slot.
    pub fn set_meal_plan_entry(
        &self,
        date: NaiveDate,
        slot_id: MealSlotId,
        recipe_id: Option<RecipeId>,
        servings: u32,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let recipe = match recipe_id {
            Some(recipe_id) => {
                let recipe = self
                    .repository
                    .recipe(recipe_id)?
                    .ok_or_else(|| PccError::not_found("That recipe no longer exists."))?;
                let servings = if servings == 0 {
                    recipe.base_servings
                } else {
                    servings
                };
                if servings > 100 {
                    return Err(PccError::validation(
                        "Planned servings must be 100 or fewer.",
                    ));
                }
                Some((recipe_id, servings))
            }
            None => None,
        };
        self.clear_meal_plan_slot(date, slot_id)?;
        let Some((recipe_id, servings)) = recipe else {
            return Ok(());
        };
        self.repository.save_meal_plan_entry(&MealPlanEntry {
            id: MealPlanEntryId::new(),
            plan_date: date,
            slot_id,
            recipe_id,
            servings,
            note: note.trim().to_owned(),
            created_at: now,
            updated_at: now,
        })
    }

    /// Add another recipe to a date/slot without replacing existing recipes.
    pub fn add_meal_plan_entry(
        &self,
        date: NaiveDate,
        slot_id: MealSlotId,
        recipe_id: RecipeId,
        servings: u32,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<MealPlanEntry> {
        let recipe = self
            .repository
            .recipe(recipe_id)?
            .ok_or_else(|| PccError::not_found("That recipe no longer exists."))?;
        let servings = if servings == 0 {
            recipe.base_servings
        } else {
            servings
        };
        if servings > 100 {
            return Err(PccError::validation(
                "Planned servings must be 100 or fewer.",
            ));
        }
        if !self
            .repository
            .meal_slots()?
            .iter()
            .any(|slot| slot.id == slot_id)
        {
            return Err(PccError::not_found("That meal slot no longer exists."));
        }
        let entry = MealPlanEntry {
            id: MealPlanEntryId::new(),
            plan_date: date,
            slot_id,
            recipe_id,
            servings,
            note: note.trim().to_owned(),
            created_at: now,
            updated_at: now,
        };
        self.repository.save_meal_plan_entry(&entry)?;
        Ok(entry)
    }

    /// Remove every planned recipe for one date and slot.
    pub fn clear_meal_plan_slot(&self, date: NaiveDate, slot_id: MealSlotId) -> Result<()> {
        for entry in self
            .repository
            .meal_plan_entries(date, date)?
            .into_iter()
            .filter(|entry| entry.slot_id == slot_id)
        {
            self.repository.delete_meal_plan_entry(entry.id)?;
        }
        Ok(())
    }

    /// Delete a meal-plan entry.
    pub fn delete_meal_plan_entry(&self, id: MealPlanEntryId) -> Result<()> {
        self.repository.delete_meal_plan_entry(id)
    }

    /// All supplements.
    pub fn supplements(&self) -> Result<Vec<Supplement>> {
        self.repository.supplements()
    }

    /// Create a supplement.
    pub fn create_supplement(
        &self,
        draft: SupplementDraft,
        now: DateTime<Utc>,
    ) -> Result<Supplement> {
        let draft = normalize_supplement(draft)?;
        let supplement = Supplement {
            id: SupplementId::new(),
            name: draft.name,
            dosage: draft.dosage,
            unit: draft.unit,
            schedule: draft.schedule,
            notes: draft.notes,
            active: draft.active,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_supplement(&supplement)?;
        Ok(supplement)
    }

    /// Update a supplement.
    pub fn update_supplement(
        &self,
        id: SupplementId,
        draft: SupplementDraft,
        now: DateTime<Utc>,
    ) -> Result<Supplement> {
        let draft = normalize_supplement(draft)?;
        let existing = self
            .repository
            .supplements()?
            .into_iter()
            .find(|supplement| supplement.id == id)
            .ok_or_else(|| PccError::not_found("That supplement no longer exists."))?;
        let updated = Supplement {
            name: draft.name,
            dosage: draft.dosage,
            unit: draft.unit,
            schedule: draft.schedule,
            notes: draft.notes,
            active: draft.active,
            updated_at: now,
            ..existing
        };
        self.repository.save_supplement(&updated)?;
        Ok(updated)
    }

    /// Delete a supplement.
    pub fn delete_supplement(&self, id: SupplementId) -> Result<()> {
        self.repository.delete_supplement(id)
    }

    /// Intake history for one supplement.
    pub fn supplement_intakes(&self, supplement_id: SupplementId) -> Result<Vec<SupplementIntake>> {
        self.repository.supplement_intakes(supplement_id)
    }

    /// Record a supplement intake; one entry per supplement and date.
    pub fn log_supplement_intake(
        &self,
        supplement_id: SupplementId,
        draft: SupplementIntakeDraft,
        now: DateTime<Utc>,
    ) -> Result<SupplementIntake> {
        if !self
            .repository
            .supplements()?
            .iter()
            .any(|supplement| supplement.id == supplement_id)
        {
            return Err(PccError::not_found("That supplement no longer exists."));
        }
        if self
            .repository
            .supplement_intakes(supplement_id)?
            .iter()
            .any(|intake| intake.taken_on == draft.taken_on)
        {
            return Err(PccError::conflict(
                "That supplement is already recorded for this date.",
            ));
        }
        let intake = SupplementIntake {
            id: SupplementIntakeId::new(),
            supplement_id,
            taken_on: draft.taken_on,
            note: draft.note.trim().to_owned(),
            created_at: now,
        };
        validate_label(
            &intake.note,
            MAX_KITCHEN_NOTES_CHARS,
            "Supplement intake notes",
        )?;
        self.repository.save_supplement_intake(&intake)?;
        Ok(intake)
    }

    /// Delete a supplement intake entry.
    pub fn delete_supplement_intake(&self, id: SupplementIntakeId) -> Result<()> {
        self.repository.delete_supplement_intake(id)
    }

    /// All shopping items.
    pub fn shopping_items(&self) -> Result<Vec<ShoppingItem>> {
        self.repository.shopping_items()
    }

    /// Create a manual shopping item.
    pub fn create_shopping_item(
        &self,
        name: &str,
        quantity: f64,
        unit: &str,
        now: DateTime<Utc>,
    ) -> Result<ShoppingItem> {
        validate_quantity(quantity, "Shopping quantities")?;
        let item = ShoppingItem {
            id: ShoppingItemId::new(),
            name: normalize_name(name, "A shopping item needs a name.")?,
            quantity,
            unit: normalize_unit_text(unit)?,
            checked: false,
            ingredient_id: None,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_shopping_item(&item)?;
        Ok(item)
    }

    /// Toggle a shopping item's purchased state.
    pub fn set_shopping_checked(
        &self,
        item: &ShoppingItem,
        checked: bool,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.repository.save_shopping_item(&ShoppingItem {
            checked,
            updated_at: now,
            ..item.clone()
        })
    }

    /// Delete a shopping item.
    pub fn delete_shopping_item(&self, id: ShoppingItemId) -> Result<()> {
        self.repository.delete_shopping_item(id)
    }
}

fn ingredients_from_draft(
    recipe_id: RecipeId,
    drafts: Vec<RecipeIngredientDraft>,
) -> Vec<RecipeIngredient> {
    drafts
        .into_iter()
        .map(|draft| RecipeIngredient {
            id: RecipeIngredientId::new(),
            recipe_id,
            ingredient_id: draft.ingredient_id,
            quantity: draft.quantity,
            unit: draft.unit,
            note: draft.note,
        })
        .collect()
}

fn normalize_ingredient(mut draft: IngredientDraft) -> Result<IngredientDraft> {
    draft.name = normalize_name(&draft.name, "An ingredient needs a name.")?;
    draft.category = draft.category.trim().to_owned();
    draft.stock_unit = normalize_unit_text(&draft.stock_unit)?;
    draft.notes = draft.notes.trim().to_owned();
    draft.location = draft.location.trim().to_owned();
    draft.aliases = normalize_aliases(&draft.aliases)?;
    validate_label(&draft.name, MAX_INGREDIENT_NAME_CHARS, "Ingredient names")?;
    validate_label(
        &draft.category,
        MAX_INGREDIENT_CATEGORY_CHARS,
        "Ingredient categories",
    )?;
    validate_label(&draft.stock_unit, MAX_UNIT_CHARS, "Ingredient units")?;
    validate_label(&draft.notes, MAX_KITCHEN_NOTES_CHARS, "Ingredient notes")?;
    validate_label(
        &draft.location,
        MAX_INGREDIENT_LOCATION_CHARS,
        "Ingredient locations",
    )?;
    validate_label(
        &draft.aliases,
        MAX_INGREDIENT_ALIASES_CHARS,
        "Ingredient aliases",
    )?;
    validate_quantity(draft.stock_quantity, "Stock quantities")?;
    validate_quantity(draft.reorder_threshold, "Reorder thresholds")?;
    Ok(draft)
}

fn normalize_recipe(mut draft: RecipeDraft) -> Result<RecipeDraft> {
    draft.name = normalize_name(&draft.name, "A recipe needs a name.")?;
    draft.description = draft.description.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    if draft.base_servings == 0 || draft.base_servings > 1_000 {
        return Err(PccError::validation(
            "Recipe base servings must be between 1 and 1000.",
        ));
    }
    if draft.prep_minutes > 10_080 || draft.cook_minutes > 10_080 {
        return Err(PccError::validation(
            "Preparation and cooking times must be 10080 minutes or fewer.",
        ));
    }
    if draft.ingredients.is_empty() {
        return Err(PccError::validation(
            "A recipe needs at least one ingredient line.",
        ));
    }
    if draft.ingredients.len() > MAX_RECIPE_INGREDIENTS {
        return Err(PccError::validation(format!(
            "A recipe can have at most {MAX_RECIPE_INGREDIENTS} ingredient lines."
        )));
    }
    for ingredient in &mut draft.ingredients {
        validate_quantity(ingredient.quantity, "Recipe ingredient quantities")?;
        if ingredient.quantity <= 0.0 {
            return Err(PccError::validation(
                "Recipe ingredient quantities must be greater than zero.",
            ));
        }
        ingredient.unit = normalize_unit_text(&ingredient.unit)?;
        ingredient.note = ingredient.note.trim().to_owned();
    }
    Ok(draft)
}

fn normalize_supplement(mut draft: SupplementDraft) -> Result<SupplementDraft> {
    draft.name = normalize_name(&draft.name, "A supplement needs a name.")?;
    draft.unit = normalize_unit_text(&draft.unit)?;
    draft.schedule = draft.schedule.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    validate_quantity(draft.dosage, "Supplement dosages")?;
    validate_label(&draft.notes, MAX_KITCHEN_NOTES_CHARS, "Supplement notes")?;
    Ok(draft)
}

fn normalize_name(value: &str, empty_message: &str) -> Result<String> {
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(PccError::validation(empty_message));
    }
    Ok(value)
}

fn normalize_aliases(value: &str) -> Result<String> {
    let mut aliases = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for alias in value.split(',') {
        let alias = alias.trim();
        if alias.is_empty() {
            continue;
        }
        if alias.chars().count() > MAX_INGREDIENT_NAME_CHARS {
            return Err(PccError::validation(
                "Each ingredient alias must be 120 characters or fewer.",
            ));
        }
        let key = alias.to_lowercase();
        if seen.insert(key) {
            aliases.push(alias.to_owned());
        }
    }
    aliases.sort_by_key(|alias| alias.to_lowercase());
    if aliases.len() > MAX_INGREDIENT_ALIAS_COUNT {
        return Err(PccError::validation(format!(
            "An ingredient can have at most {MAX_INGREDIENT_ALIAS_COUNT} aliases."
        )));
    }
    Ok(aliases.join(", "))
}

fn normalize_unit_text(value: &str) -> Result<String> {
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(PccError::validation("Choose a unit for this quantity."));
    }
    validate_label(&value, MAX_UNIT_CHARS, "Units")?;
    Ok(value)
}

fn validate_label(value: &str, max: usize, label: &str) -> Result<()> {
    if value.chars().count() > max {
        return Err(PccError::validation(format!(
            "{label} must be {max} characters or fewer."
        )));
    }
    Ok(())
}

fn validate_quantity(value: f64, label: &str) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(PccError::validation(format!(
            "{label} must be finite and zero or greater."
        )));
    }
    Ok(())
}

fn normalize_unit(value: &str) -> String {
    value.trim().to_lowercase()
}

fn unit_factor(value: &str) -> Option<(u8, f64)> {
    match normalize_unit(value).as_str() {
        "mg" | "milligram" | "milligrams" => Some((0, 0.001)),
        "g" | "gram" | "grams" => Some((0, 1.0)),
        "kg" | "kilogram" | "kilograms" => Some((0, 1_000.0)),
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => Some((1, 1.0)),
        "cl" | "centiliter" | "centiliters" => Some((1, 10.0)),
        "dl" | "deciliter" | "deciliters" => Some((1, 100.0)),
        "l" | "liter" | "liters" | "litre" | "litres" => Some((1, 1_000.0)),
        "tsp" | "teaspoon" | "teaspoons" => Some((1, 5.0)),
        "tbsp" | "tablespoon" | "tablespoons" => Some((1, 15.0)),
        "cup" | "cups" => Some((1, 240.0)),
        "oz" | "ounce" | "ounces" => Some((0, 28.349_523_125)),
        "lb" | "pound" | "pounds" => Some((0, 453.592_37)),
        "pcs" | "pc" | "piece" | "pieces" | "unit" | "units" | "count" => Some((2, 1.0)),
        _ => None,
    }
}

/// Convert a quantity between compatible units, or return `None`.
pub fn convert_unit(quantity: f64, from: &str, to: &str) -> Option<f64> {
    if normalize_unit(from) == normalize_unit(to) {
        return Some(quantity);
    }
    let (from_dimension, from_factor) = unit_factor(from)?;
    let (to_dimension, to_factor) = unit_factor(to)?;
    if from_dimension != to_dimension {
        return None;
    }
    Some(quantity * from_factor / to_factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatible_units_convert_and_incompatible_do_not() {
        assert_eq!(convert_unit(1.0, "kg", "g"), Some(1_000.0));
        assert_eq!(convert_unit(2.0, "tbsp", "ml"), Some(30.0));
        assert_eq!(convert_unit(1.0, "cup", "ml"), Some(240.0));
        assert_eq!(convert_unit(1.0, "pcs", "g"), None);
        assert_eq!(convert_unit(1.0, "cardamom", "cardamom"), Some(1.0));
    }

    #[test]
    fn ingredient_and_recipe_validation_reject_bad_values() {
        assert!(
            normalize_ingredient(IngredientDraft {
                name: "Rice".to_owned(),
                stock_quantity: -1.0,
                stock_unit: "kg".to_owned(),
                ..IngredientDraft::new()
            })
            .is_err()
        );
        assert!(
            normalize_recipe(RecipeDraft {
                name: "Test".to_owned(),
                ..RecipeDraft::new()
            })
            .is_err()
        );
    }
}
