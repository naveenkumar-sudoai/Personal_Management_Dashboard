//! SQLite implementation of the kitchen repository boundary.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_life::{
    Ingredient, IngredientId, KitchenRepository, MealPlanEntry, MealPlanEntryId, MealSlot,
    MealSlotId, Recipe, RecipeId, RecipeIngredient, ShoppingItem, ShoppingItemId, StockDeduction,
    Supplement, SupplementId, SupplementIntake, SupplementIntakeId,
};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const INGREDIENT_SELECT: &str = "SELECT id, name, category, stock_quantity, stock_unit, \
                                  reorder_threshold, notes, aliases, location, expires_on, \
                                  created_at, updated_at FROM ingredients";
const RECIPE_SELECT: &str = "SELECT id, name, description, base_servings, prep_minutes, \
                             cook_minutes, notes, created_at, updated_at FROM recipes";
const SLOT_SELECT: &str = "SELECT id, name, position, created_at, updated_at FROM meal_slots";
const MEAL_SELECT: &str = "SELECT id, plan_date, slot_id, recipe_id, servings, note, created_at, \
                           updated_at FROM meal_plan_entries";
const SUPPLEMENT_SELECT: &str = "SELECT id, name, dosage, unit, schedule, notes, active, \
                                 created_at, updated_at FROM supplements";
const SHOPPING_SELECT: &str = "SELECT id, name, quantity, unit, checked, ingredient_id, \
                               created_at, updated_at FROM shopping_items";
const INTAKE_SELECT: &str = "SELECT id, supplement_id, taken_on, note, created_at \
                             FROM supplement_intakes";

/// SQLite kitchen repository.
#[derive(Clone, Debug)]
pub struct SqliteKitchenRepository {
    database: Database,
}

impl SqliteKitchenRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn load_recipe_ingredients(
        connection: &Connection,
        recipe_id: RecipeId,
    ) -> Result<Vec<RecipeIngredient>> {
        let mut statement = connection
            .prepare(
                "SELECT id, recipe_id, ingredient_id, quantity, unit, note \
                 FROM recipe_ingredients WHERE recipe_id = ?1 ORDER BY rowid",
            )
            .map_err(|error| PccError::Database(format!("Prepare recipe ingredients: {error}")))?;
        let rows = statement
            .query_map([recipe_id.to_string()], recipe_ingredient_record)
            .map_err(|error| PccError::Database(format!("Query recipe ingredients: {error}")))?;
        let mut ingredients = Vec::new();
        for row in rows {
            ingredients.push(
                row.map_err(|error| {
                    PccError::Database(format!("Read recipe ingredient: {error}"))
                })?,
            );
        }
        Ok(ingredients)
    }

    fn hydrate_recipe(connection: &Connection, record: RecipeRecord) -> Result<Recipe> {
        let ingredients = Self::load_recipe_ingredients(connection, record.id)?;
        Ok(Recipe {
            id: record.id,
            name: record.name,
            description: record.description,
            base_servings: record.base_servings,
            prep_minutes: record.prep_minutes,
            cook_minutes: record.cook_minutes,
            notes: record.notes,
            ingredients,
            created_at: parse_timestamp(&record.created_at, "recipe creation")?,
            updated_at: parse_timestamp(&record.updated_at, "recipe update")?,
        })
    }
}

impl KitchenRepository for SqliteKitchenRepository {
    fn ingredients(&self) -> Result<Vec<Ingredient>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!("{INGREDIENT_SELECT} ORDER BY name COLLATE NOCASE"))
            .map_err(|error| PccError::Database(format!("Prepare ingredients: {error}")))?;
        let rows = statement
            .query_map([], ingredient_record)
            .map_err(|error| PccError::Database(format!("Query ingredients: {error}")))?;
        let mut ingredients = Vec::new();
        for row in rows {
            ingredients.push(hydrate_ingredient(row.map_err(|error| {
                PccError::Database(format!("Read ingredient: {error}"))
            })?)?);
        }
        Ok(ingredients)
    }

    fn ingredient(&self, id: IngredientId) -> Result<Option<Ingredient>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{INGREDIENT_SELECT} WHERE id = ?1"),
                [id.to_string()],
                ingredient_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read ingredient: {error}")))?;
        record.map(hydrate_ingredient).transpose()
    }

    fn save_ingredient(&self, ingredient: &Ingredient) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO ingredients \
                    (id, name, category, stock_quantity, stock_unit, reorder_threshold, notes, \
                     aliases, location, expires_on, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) \
                 ON CONFLICT(id) DO UPDATE SET \
                    name = excluded.name, category = excluded.category, \
                    stock_quantity = excluded.stock_quantity, stock_unit = excluded.stock_unit, \
                    reorder_threshold = excluded.reorder_threshold, notes = excluded.notes, \
                    aliases = excluded.aliases, location = excluded.location, \
                    expires_on = excluded.expires_on, updated_at = excluded.updated_at",
                params![
                    ingredient.id.to_string(),
                    ingredient.name,
                    ingredient.category,
                    ingredient.stock_quantity,
                    ingredient.stock_unit,
                    ingredient.reorder_threshold,
                    ingredient.notes,
                    ingredient.aliases,
                    ingredient.location,
                    ingredient.expires_on.map(|date| date.to_string()),
                    format_timestamp(&ingredient.created_at),
                    format_timestamp(&ingredient.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save ingredient: {error}")))?;
        Ok(())
    }

    fn delete_ingredient(&self, id: IngredientId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM ingredients WHERE id = ?1", [id.to_string()])
            .map_err(|error| {
                PccError::Database(format!(
                    "Delete ingredient (it may still be used by a recipe): {error}"
                ))
            })?;
        Ok(())
    }

    fn recipes(&self) -> Result<Vec<Recipe>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!("{RECIPE_SELECT} ORDER BY name COLLATE NOCASE"))
            .map_err(|error| PccError::Database(format!("Prepare recipes: {error}")))?;
        let rows = statement
            .query_map([], recipe_record)
            .map_err(|error| PccError::Database(format!("Query recipes: {error}")))?;
        let mut recipes = Vec::new();
        for row in rows {
            let record =
                row.map_err(|error| PccError::Database(format!("Read recipe: {error}")))?;
            recipes.push(SqliteKitchenRepository::hydrate_recipe(
                &connection,
                record,
            )?);
        }
        Ok(recipes)
    }

    fn recipe(&self, id: RecipeId) -> Result<Option<Recipe>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{RECIPE_SELECT} WHERE id = ?1"),
                [id.to_string()],
                recipe_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read recipe: {error}")))?;
        record
            .map(|record| SqliteKitchenRepository::hydrate_recipe(&connection, record))
            .transpose()
    }

    fn save_recipe(&self, recipe: &Recipe) -> Result<()> {
        let connection = self.database.lock()?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| PccError::Database(format!("Start recipe save: {error}")))?;
        transaction
            .execute(
                "INSERT INTO recipes \
                    (id, name, description, base_servings, prep_minutes, cook_minutes, notes, \
                     created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
                 ON CONFLICT(id) DO UPDATE SET \
                    name = excluded.name, description = excluded.description, \
                    base_servings = excluded.base_servings, prep_minutes = excluded.prep_minutes, \
                    cook_minutes = excluded.cook_minutes, notes = excluded.notes, \
                    updated_at = excluded.updated_at",
                params![
                    recipe.id.to_string(),
                    recipe.name,
                    recipe.description,
                    recipe.base_servings,
                    recipe.prep_minutes,
                    recipe.cook_minutes,
                    recipe.notes,
                    format_timestamp(&recipe.created_at),
                    format_timestamp(&recipe.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save recipe: {error}")))?;
        transaction
            .execute(
                "DELETE FROM recipe_ingredients WHERE recipe_id = ?1",
                [recipe.id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Replace recipe ingredients: {error}")))?;
        for ingredient in &recipe.ingredients {
            transaction
                .execute(
                    "INSERT INTO recipe_ingredients \
                        (id, recipe_id, ingredient_id, quantity, unit, note) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        ingredient.id.to_string(),
                        recipe.id.to_string(),
                        ingredient.ingredient_id.to_string(),
                        ingredient.quantity,
                        ingredient.unit,
                        ingredient.note,
                    ],
                )
                .map_err(|error| PccError::Database(format!("Save recipe ingredient: {error}")))?;
        }
        transaction
            .commit()
            .map_err(|error| PccError::Database(format!("Commit recipe save: {error}")))?;
        Ok(())
    }

    fn delete_recipe(&self, id: RecipeId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM recipes WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete recipe: {error}")))?;
        Ok(())
    }

    fn meal_slots(&self) -> Result<Vec<MealSlot>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{SLOT_SELECT} ORDER BY position, name COLLATE NOCASE"
            ))
            .map_err(|error| PccError::Database(format!("Prepare meal slots: {error}")))?;
        let rows = statement
            .query_map([], slot_record)
            .map_err(|error| PccError::Database(format!("Query meal slots: {error}")))?;
        let mut slots = Vec::new();
        for row in rows {
            slots.push(hydrate_slot(row.map_err(|error| {
                PccError::Database(format!("Read meal slot: {error}"))
            })?)?);
        }
        Ok(slots)
    }

    fn save_meal_slot(&self, slot: &MealSlot) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO meal_slots (id, name, position, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, \
                    position = excluded.position, updated_at = excluded.updated_at",
                params![
                    slot.id.to_string(),
                    slot.name,
                    slot.position,
                    format_timestamp(&slot.created_at),
                    format_timestamp(&slot.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save meal slot: {error}")))?;
        Ok(())
    }

    fn delete_meal_slot(&self, id: MealSlotId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM meal_slots WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete meal slot: {error}")))?;
        Ok(())
    }

    fn meal_plan_entries(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<MealPlanEntry>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{MEAL_SELECT} WHERE plan_date BETWEEN ?1 AND ?2 ORDER BY plan_date, created_at, id"
            ))
            .map_err(|error| PccError::Database(format!("Prepare meal plan: {error}")))?;
        let rows = statement
            .query_map(params![start.to_string(), end.to_string()], meal_record)
            .map_err(|error| PccError::Database(format!("Query meal plan: {error}")))?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(hydrate_meal(row.map_err(|error| {
                PccError::Database(format!("Read meal plan entry: {error}"))
            })?)?);
        }
        Ok(entries)
    }

    fn meal_plan_entry(
        &self,
        date: NaiveDate,
        slot_id: MealSlotId,
    ) -> Result<Option<MealPlanEntry>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{MEAL_SELECT} WHERE plan_date = ?1 AND slot_id = ?2"),
                params![date.to_string(), slot_id.to_string()],
                meal_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read meal plan entry: {error}")))?;
        record.map(hydrate_meal).transpose()
    }

    fn save_meal_plan_entry(&self, entry: &MealPlanEntry) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO meal_plan_entries \
                    (id, plan_date, slot_id, recipe_id, servings, note, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                 ON CONFLICT(id) DO UPDATE SET \
                    recipe_id = excluded.recipe_id, servings = excluded.servings, \
                    note = excluded.note, updated_at = excluded.updated_at",
                params![
                    entry.id.to_string(),
                    entry.plan_date.to_string(),
                    entry.slot_id.to_string(),
                    entry.recipe_id.to_string(),
                    entry.servings,
                    entry.note,
                    format_timestamp(&entry.created_at),
                    format_timestamp(&entry.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save meal plan entry: {error}")))?;
        Ok(())
    }

    fn delete_meal_plan_entry(&self, id: MealPlanEntryId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM meal_plan_entries WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete meal plan entry: {error}")))?;
        Ok(())
    }

    fn supplements(&self) -> Result<Vec<Supplement>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{SUPPLEMENT_SELECT} ORDER BY active DESC, name COLLATE NOCASE"
            ))
            .map_err(|error| PccError::Database(format!("Prepare supplements: {error}")))?;
        let rows = statement
            .query_map([], supplement_record)
            .map_err(|error| PccError::Database(format!("Query supplements: {error}")))?;
        let mut supplements = Vec::new();
        for row in rows {
            supplements.push(hydrate_supplement(row.map_err(|error| {
                PccError::Database(format!("Read supplement: {error}"))
            })?)?);
        }
        Ok(supplements)
    }

    fn save_supplement(&self, supplement: &Supplement) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO supplements \
                    (id, name, dosage, unit, schedule, notes, active, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, dosage = excluded.dosage, \
                    unit = excluded.unit, schedule = excluded.schedule, notes = excluded.notes, \
                    active = excluded.active, updated_at = excluded.updated_at",
                params![
                    supplement.id.to_string(),
                    supplement.name,
                    supplement.dosage,
                    supplement.unit,
                    supplement.schedule,
                    supplement.notes,
                    supplement.active,
                    format_timestamp(&supplement.created_at),
                    format_timestamp(&supplement.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save supplement: {error}")))?;
        Ok(())
    }

    fn supplement_intakes(&self, supplement_id: SupplementId) -> Result<Vec<SupplementIntake>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{INTAKE_SELECT} WHERE supplement_id = ?1 ORDER BY taken_on DESC, created_at DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare supplement intakes: {error}")))?;
        let rows = statement
            .query_map([supplement_id.to_string()], intake_record)
            .map_err(|error| PccError::Database(format!("Query supplement intakes: {error}")))?;
        let mut intakes = Vec::new();
        for row in rows {
            intakes.push(hydrate_intake(row.map_err(|error| {
                PccError::Database(format!("Read supplement intake: {error}"))
            })?)?);
        }
        Ok(intakes)
    }

    fn save_supplement_intake(&self, intake: &SupplementIntake) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO supplement_intakes \
                    (id, supplement_id, taken_on, note, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(id) DO UPDATE SET taken_on = excluded.taken_on, \
                    note = excluded.note",
                params![
                    intake.id.to_string(),
                    intake.supplement_id.to_string(),
                    intake.taken_on.to_string(),
                    intake.note,
                    format_timestamp(&intake.created_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save supplement intake: {error}")))?;
        Ok(())
    }

    fn delete_supplement_intake(&self, id: SupplementIntakeId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM supplement_intakes WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete supplement intake: {error}")))?;
        Ok(())
    }

    fn delete_supplement(&self, id: SupplementId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM supplements WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete supplement: {error}")))?;
        Ok(())
    }

    fn shopping_items(&self) -> Result<Vec<ShoppingItem>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{SHOPPING_SELECT} ORDER BY checked, created_at, name COLLATE NOCASE"
            ))
            .map_err(|error| PccError::Database(format!("Prepare shopping list: {error}")))?;
        let rows = statement
            .query_map([], shopping_record)
            .map_err(|error| PccError::Database(format!("Query shopping list: {error}")))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(hydrate_shopping(row.map_err(|error| {
                PccError::Database(format!("Read shopping item: {error}"))
            })?)?);
        }
        Ok(items)
    }

    fn save_shopping_item(&self, item: &ShoppingItem) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO shopping_items \
                    (id, name, quantity, unit, checked, ingredient_id, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, \
                    quantity = excluded.quantity, unit = excluded.unit, checked = excluded.checked, \
                    ingredient_id = excluded.ingredient_id, updated_at = excluded.updated_at",
                params![
                    item.id.to_string(),
                    item.name,
                    item.quantity,
                    item.unit,
                    item.checked,
                    item.ingredient_id.map(|id| id.to_string()),
                    format_timestamp(&item.created_at),
                    format_timestamp(&item.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save shopping item: {error}")))?;
        Ok(())
    }

    fn delete_shopping_item(&self, id: ShoppingItemId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM shopping_items WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete shopping item: {error}")))?;
        Ok(())
    }

    fn deduct_stock(&self, deductions: &[StockDeduction], now: DateTime<Utc>) -> Result<()> {
        let connection = self.database.lock()?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| PccError::Database(format!("Start stock deduction: {error}")))?;
        for deduction in deductions {
            let updated = transaction
                .execute(
                    "UPDATE ingredients \
                     SET stock_quantity = MAX(stock_quantity - ?2, 0), updated_at = ?3 \
                     WHERE id = ?1 AND stock_quantity + 0.000000001 >= ?2",
                    params![
                        deduction.ingredient_id.to_string(),
                        deduction.quantity,
                        format_timestamp(&now),
                    ],
                )
                .map_err(|error| PccError::Database(format!("Deduct stock: {error}")))?;
            if updated == 0 {
                return Err(PccError::validation(
                    "Stock changed while cooking and is no longer sufficient. Refresh and try again.",
                ));
            }
        }
        transaction
            .commit()
            .map_err(|error| PccError::Database(format!("Commit stock deduction: {error}")))?;
        Ok(())
    }
}

fn ingredient_record(row: &Row<'_>) -> rusqlite::Result<IngredientRecord> {
    let id: String = row.get("id")?;
    Ok(IngredientRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        category: row.get("category")?,
        stock_quantity: row.get("stock_quantity")?,
        stock_unit: row.get("stock_unit")?,
        reorder_threshold: row.get("reorder_threshold")?,
        notes: row.get("notes")?,
        aliases: row.get("aliases")?,
        location: row.get("location")?,
        expires_on: row.get("expires_on")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

struct IngredientRecord {
    id: IngredientId,
    name: String,
    category: String,
    stock_quantity: f64,
    stock_unit: String,
    reorder_threshold: f64,
    notes: String,
    aliases: String,
    location: String,
    expires_on: Option<String>,
    created_at: String,
    updated_at: String,
}

fn hydrate_ingredient(record: IngredientRecord) -> Result<Ingredient> {
    Ok(Ingredient {
        id: record.id,
        name: record.name,
        category: record.category,
        stock_quantity: record.stock_quantity,
        stock_unit: record.stock_unit,
        reorder_threshold: record.reorder_threshold,
        notes: record.notes,
        aliases: record.aliases,
        location: record.location,
        expires_on: record
            .expires_on
            .as_deref()
            .map(|value| parse_date(value, "ingredient expiry"))
            .transpose()?,
        created_at: parse_timestamp(&record.created_at, "ingredient creation")?,
        updated_at: parse_timestamp(&record.updated_at, "ingredient update")?,
    })
}

struct RecipeRecord {
    id: RecipeId,
    name: String,
    description: String,
    base_servings: u32,
    prep_minutes: u32,
    cook_minutes: u32,
    notes: String,
    created_at: String,
    updated_at: String,
}

fn recipe_record(row: &Row<'_>) -> rusqlite::Result<RecipeRecord> {
    let id: String = row.get("id")?;
    Ok(RecipeRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        description: row.get("description")?,
        base_servings: row.get("base_servings")?,
        prep_minutes: row.get("prep_minutes")?,
        cook_minutes: row.get("cook_minutes")?,
        notes: row.get("notes")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn recipe_ingredient_record(row: &Row<'_>) -> rusqlite::Result<RecipeIngredient> {
    let id: String = row.get("id")?;
    let recipe_id: String = row.get("recipe_id")?;
    let ingredient_id: String = row.get("ingredient_id")?;
    Ok(RecipeIngredient {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        recipe_id: recipe_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        ingredient_id: ingredient_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(error))
        })?,
        quantity: row.get("quantity")?,
        unit: row.get("unit")?,
        note: row.get("note")?,
    })
}

struct SlotRecord {
    id: MealSlotId,
    name: String,
    position: u32,
    created_at: String,
    updated_at: String,
}

fn slot_record(row: &Row<'_>) -> rusqlite::Result<SlotRecord> {
    let id: String = row.get("id")?;
    Ok(SlotRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        position: row.get("position")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_slot(record: SlotRecord) -> Result<MealSlot> {
    Ok(MealSlot {
        id: record.id,
        name: record.name,
        position: record.position,
        created_at: parse_timestamp(&record.created_at, "meal slot creation")?,
        updated_at: parse_timestamp(&record.updated_at, "meal slot update")?,
    })
}

struct MealRecord {
    id: MealPlanEntryId,
    plan_date: String,
    slot_id: MealSlotId,
    recipe_id: RecipeId,
    servings: u32,
    note: String,
    created_at: String,
    updated_at: String,
}

fn meal_record(row: &Row<'_>) -> rusqlite::Result<MealRecord> {
    let id: String = row.get("id")?;
    let slot_id: String = row.get("slot_id")?;
    let recipe_id: String = row.get("recipe_id")?;
    Ok(MealRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        plan_date: row.get("plan_date")?,
        slot_id: slot_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        recipe_id: recipe_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(error))
        })?,
        servings: row.get("servings")?,
        note: row.get("note")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_meal(record: MealRecord) -> Result<MealPlanEntry> {
    Ok(MealPlanEntry {
        id: record.id,
        plan_date: parse_date(&record.plan_date, "meal plan")?,
        slot_id: record.slot_id,
        recipe_id: record.recipe_id,
        servings: record.servings,
        note: record.note,
        created_at: parse_timestamp(&record.created_at, "meal plan creation")?,
        updated_at: parse_timestamp(&record.updated_at, "meal plan update")?,
    })
}

struct SupplementRecord {
    id: SupplementId,
    name: String,
    dosage: f64,
    unit: String,
    schedule: String,
    notes: String,
    active: bool,
    created_at: String,
    updated_at: String,
}

fn supplement_record(row: &Row<'_>) -> rusqlite::Result<SupplementRecord> {
    let id: String = row.get("id")?;
    Ok(SupplementRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        dosage: row.get("dosage")?,
        unit: row.get("unit")?,
        schedule: row.get("schedule")?,
        notes: row.get("notes")?,
        active: row.get("active")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_supplement(record: SupplementRecord) -> Result<Supplement> {
    Ok(Supplement {
        id: record.id,
        name: record.name,
        dosage: record.dosage,
        unit: record.unit,
        schedule: record.schedule,
        notes: record.notes,
        active: record.active,
        created_at: parse_timestamp(&record.created_at, "supplement creation")?,
        updated_at: parse_timestamp(&record.updated_at, "supplement update")?,
    })
}

struct ShoppingRecord {
    id: ShoppingItemId,
    name: String,
    quantity: f64,
    unit: String,
    checked: bool,
    ingredient_id: Option<String>,
    created_at: String,
    updated_at: String,
}

fn shopping_record(row: &Row<'_>) -> rusqlite::Result<ShoppingRecord> {
    let id: String = row.get("id")?;
    Ok(ShoppingRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        quantity: row.get("quantity")?,
        unit: row.get("unit")?,
        checked: row.get("checked")?,
        ingredient_id: row.get("ingredient_id")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_shopping(record: ShoppingRecord) -> Result<ShoppingItem> {
    let ingredient_id = record
        .ingredient_id
        .as_deref()
        .map(|value| {
            value.parse().map_err(|error| {
                PccError::Database(format!("Invalid shopping ingredient id: {error}"))
            })
        })
        .transpose()?;
    Ok(ShoppingItem {
        id: record.id,
        name: record.name,
        quantity: record.quantity,
        unit: record.unit,
        checked: record.checked,
        ingredient_id,
        created_at: parse_timestamp(&record.created_at, "shopping item creation")?,
        updated_at: parse_timestamp(&record.updated_at, "shopping item update")?,
    })
}

struct IntakeRecord {
    id: SupplementIntakeId,
    supplement_id: SupplementId,
    taken_on: String,
    note: String,
    created_at: String,
}

fn intake_record(row: &Row<'_>) -> rusqlite::Result<IntakeRecord> {
    let id: String = row.get("id")?;
    let supplement_id: String = row.get("supplement_id")?;
    Ok(IntakeRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        supplement_id: supplement_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        taken_on: row.get("taken_on")?,
        note: row.get("note")?,
        created_at: row.get("created_at")?,
    })
}

fn hydrate_intake(record: IntakeRecord) -> Result<SupplementIntake> {
    Ok(SupplementIntake {
        id: record.id,
        supplement_id: record.supplement_id,
        taken_on: parse_date(&record.taken_on, "supplement intake")?,
        note: record.note,
        created_at: parse_timestamp(&record.created_at, "supplement intake")?,
    })
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}
