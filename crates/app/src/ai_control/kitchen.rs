//! Kitchen, meal-plan, supplement and shopping actions for the AI layer.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use pcc_life::{
    Ingredient, IngredientDraft, IngredientId, MealPlanEntry, MealPlanEntryId, MealSlotId, Recipe,
    RecipeDraft, RecipeId, RecipeIngredientDraft, ShoppingItem, ShoppingItemId, Supplement,
    SupplementDraft, SupplementId, SupplementIntake, SupplementIntakeDraft, SupplementIntakeId,
};
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_bool, apply_f64, apply_optional_date, apply_string,
    apply_u32, ensure_allowed, error_text, required_f64, required_text, required_u32,
};
use crate::state::Workspace;

const INGREDIENT_FIELDS: &[&str] = &[
    "name",
    "category",
    "stock_quantity",
    "stock_unit",
    "reorder_threshold",
    "notes",
    "aliases",
    "location",
    "expires_on",
];
const RECIPE_FIELDS: &[&str] = &[
    "name",
    "description",
    "base_servings",
    "prep_minutes",
    "cook_minutes",
    "notes",
    "ingredients",
];
const SUPPLEMENT_FIELDS: &[&str] = &["name", "dosage", "unit", "schedule", "notes", "active"];

/// A validated kitchen operation.
#[derive(Clone, Debug)]
pub(crate) enum KitchenOp {
    IngredientCreate(IngredientDraft),
    IngredientUpdate {
        id: IngredientId,
        draft: IngredientDraft,
    },
    IngredientDelete {
        id: IngredientId,
    },
    RecipeCreate(RecipeDraft),
    RecipeUpdate {
        id: RecipeId,
        draft: RecipeDraft,
    },
    RecipeDelete {
        id: RecipeId,
    },
    MealSlotCreate {
        name: String,
    },
    MealSlotUpdate {
        id: MealSlotId,
        name: String,
    },
    MealSlotDelete {
        id: MealSlotId,
    },
    MealPlanSet {
        date: NaiveDate,
        slot_id: MealSlotId,
        recipe_id: Option<RecipeId>,
        servings: u32,
        note: String,
    },
    MealPlanAdd {
        date: NaiveDate,
        slot_id: MealSlotId,
        recipe_id: RecipeId,
        servings: u32,
        note: String,
    },
    MealPlanDelete {
        id: MealPlanEntryId,
    },
    SupplementCreate(SupplementDraft),
    SupplementUpdate {
        id: SupplementId,
        draft: SupplementDraft,
    },
    SupplementDelete {
        id: SupplementId,
    },
    SupplementIntakeLog {
        supplement_id: SupplementId,
        taken_on: NaiveDate,
        note: String,
    },
    SupplementIntakeDelete {
        id: SupplementIntakeId,
    },
    ShoppingAdd {
        name: String,
        quantity: f64,
        unit: String,
    },
    ShoppingCheck {
        id: ShoppingItemId,
        checked: bool,
    },
    ShoppingDelete {
        id: ShoppingItemId,
    },
    CookRecipe {
        recipe_id: RecipeId,
        servings: u32,
    },
    AddMissingToShopping {
        recipe_id: RecipeId,
        servings: u32,
    },
}

/// Read kitchen resources. The parent applies id/query/limit filters.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    today: NaiveDate,
    query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "kitchen_ingredients" => workspace
            .kitchen
            .ingredients()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "kitchen_recipes" => workspace
            .kitchen
            .recipes()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "kitchen_meal_slots" => workspace
            .kitchen
            .meal_slots()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "kitchen_meal_plan" => {
            let start = query.from.unwrap_or(today);
            let end = query.to.unwrap_or(today + Duration::days(14));
            if end < start {
                return Err(
                    "The kitchen_meal_plan start date must not be after the end date.".to_owned(),
                );
            }
            workspace
                .kitchen
                .meal_plan_entries(start, end)
                .map_err(error_text)?
                .iter()
                .map(to_value)
                .collect::<Result<Vec<_>, _>>()?
        }
        "kitchen_supplements" => workspace
            .kitchen
            .supplements()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "kitchen_supplement_intakes" => {
            let supplements = workspace.kitchen.supplements().map_err(error_text)?;
            let mut intakes = Vec::new();
            for supplement in supplements {
                for intake in workspace
                    .kitchen
                    .supplement_intakes(supplement.id)
                    .map_err(error_text)?
                {
                    intakes.push(to_value(&intake)?);
                }
            }
            intakes
        }
        "kitchen_shopping" => workspace
            .kitchen
            .shopping_items()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(format!(
                "Unknown kitchen resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one kitchen operation from app_apply.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "kitchen.ingredient.create" => plan_ingredient_create(arguments)?,
        "kitchen.ingredient.update" => plan_ingredient_update(arguments, workspace)?,
        "kitchen.ingredient.delete" => plan_ingredient_delete(arguments, workspace)?,
        "kitchen.recipe.create" => plan_recipe_create(arguments)?,
        "kitchen.recipe.update" => plan_recipe_update(arguments, workspace)?,
        "kitchen.recipe.delete" => plan_recipe_delete(arguments, workspace)?,
        "kitchen.meal_slot.create" => {
            let name = required_text(arguments, "name")?;
            AppOp {
                action: AppAction::Kitchen(KitchenOp::MealSlotCreate { name: name.clone() }),
                preview: format!("Create meal slot '{name}'"),
                destructive: false,
            }
        }
        "kitchen.meal_slot.update" => {
            let id = super::required_id(arguments, "id")?;
            let name = required_text(arguments, "name")?;
            let slot = workspace
                .kitchen
                .meal_slots()
                .map_err(error_text)?
                .into_iter()
                .find(|slot| slot.id == id)
                .ok_or_else(|| "That meal slot no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Kitchen(KitchenOp::MealSlotUpdate {
                    id,
                    name: name.clone(),
                }),
                preview: format!("Rename meal slot '{}' to '{name}'", slot.name),
                destructive: false,
            }
        }
        "kitchen.meal_slot.delete" => {
            let id = super::required_id(arguments, "id")?;
            let slot = workspace
                .kitchen
                .meal_slots()
                .map_err(error_text)?
                .into_iter()
                .find(|slot| slot.id == id)
                .ok_or_else(|| "That meal slot no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Kitchen(KitchenOp::MealSlotDelete { id }),
                preview: format!(
                    "Delete meal slot '{}' and its planned meals. This cannot be undone.",
                    slot.name
                ),
                destructive: true,
            }
        }
        "kitchen.meal_plan.set" => plan_meal_plan_set(arguments, workspace)?,
        "kitchen.meal_plan.add" => plan_meal_plan_add(arguments, workspace)?,
        "kitchen.meal_plan.delete" => plan_meal_plan_delete(arguments, workspace)?,
        "kitchen.supplement.create" => plan_supplement_create(arguments)?,
        "kitchen.supplement.update" => plan_supplement_update(arguments, workspace)?,
        "kitchen.supplement.delete" => plan_supplement_delete(arguments, workspace)?,
        "kitchen.supplement_intake.log" => plan_intake_log(arguments, workspace)?,
        "kitchen.supplement_intake.delete" => plan_intake_delete(arguments, workspace)?,
        "kitchen.shopping.add" => plan_shopping_add(arguments)?,
        "kitchen.shopping.check" => plan_shopping_check(arguments, workspace)?,
        "kitchen.shopping.delete" => plan_shopping_delete(arguments, workspace)?,
        "kitchen.recipe.cook" => plan_cook(arguments, workspace)?,
        "kitchen.recipe.add_missing_to_shopping" => plan_add_missing(arguments, workspace)?,
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved kitchen operation.
pub(crate) fn execute(
    operation: KitchenOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        KitchenOp::IngredientCreate(draft) => {
            let item = workspace
                .kitchen
                .create_ingredient(draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": item.id.to_string(),
                "name": item.name,
            }))
        }
        KitchenOp::IngredientUpdate { id, draft } => {
            let item = workspace
                .kitchen
                .update_ingredient(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": item.id.to_string(),
                "name": item.name,
            }))
        }
        KitchenOp::IngredientDelete { id } => {
            workspace
                .kitchen
                .delete_ingredient(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::RecipeCreate(draft) => {
            let item = workspace
                .kitchen
                .create_recipe(draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": item.id.to_string(),
                "name": item.name,
                "ingredient_lines": item.ingredients.len(),
            }))
        }
        KitchenOp::RecipeUpdate { id, draft } => {
            let item = workspace
                .kitchen
                .update_recipe(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": item.id.to_string(),
                "name": item.name,
                "ingredient_lines": item.ingredients.len(),
            }))
        }
        KitchenOp::RecipeDelete { id } => {
            workspace.kitchen.delete_recipe(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::MealSlotCreate { name } => {
            let slot = workspace
                .kitchen
                .create_meal_slot(&name, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": slot.id.to_string(),
                "name": slot.name,
            }))
        }
        KitchenOp::MealSlotUpdate { id, name } => {
            workspace
                .kitchen
                .update_meal_slot(id, &name, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": id.to_string(), "name": name}))
        }
        KitchenOp::MealSlotDelete { id } => {
            workspace.kitchen.delete_meal_slot(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::MealPlanSet {
            date,
            slot_id,
            recipe_id,
            servings,
            note,
        } => {
            workspace
                .kitchen
                .set_meal_plan_entry(date, slot_id, recipe_id, servings, &note, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": if recipe_id.is_some() { "set" } else { "cleared" },
                "date": date.to_string(),
                "slot_id": slot_id.to_string(),
                "recipe_id": recipe_id.map(|id| id.to_string()),
            }))
        }
        KitchenOp::MealPlanAdd {
            date,
            slot_id,
            recipe_id,
            servings,
            note,
        } => {
            let entry = workspace
                .kitchen
                .add_meal_plan_entry(date, slot_id, recipe_id, servings, &note, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "added",
                "id": entry.id.to_string(),
                "date": entry.plan_date.to_string(),
                "slot_id": entry.slot_id.to_string(),
                "recipe_id": entry.recipe_id.to_string(),
            }))
        }
        KitchenOp::MealPlanDelete { id } => {
            workspace
                .kitchen
                .delete_meal_plan_entry(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::SupplementCreate(draft) => {
            let item = workspace
                .kitchen
                .create_supplement(draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": item.id.to_string(),
                "name": item.name,
            }))
        }
        KitchenOp::SupplementUpdate { id, draft } => {
            let item = workspace
                .kitchen
                .update_supplement(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": item.id.to_string(),
                "name": item.name,
            }))
        }
        KitchenOp::SupplementDelete { id } => {
            workspace
                .kitchen
                .delete_supplement(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::SupplementIntakeLog {
            supplement_id,
            taken_on,
            note,
        } => {
            let intake = workspace
                .kitchen
                .log_supplement_intake(supplement_id, SupplementIntakeDraft { taken_on, note }, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "logged",
                "id": intake.id.to_string(),
                "supplement_id": intake.supplement_id.to_string(),
                "taken_on": intake.taken_on.to_string(),
            }))
        }
        KitchenOp::SupplementIntakeDelete { id } => {
            workspace
                .kitchen
                .delete_supplement_intake(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::ShoppingAdd {
            name,
            quantity,
            unit,
        } => {
            let item = workspace
                .kitchen
                .create_shopping_item(&name, quantity, &unit, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": item.id.to_string(),
                "name": item.name,
                "quantity": item.quantity,
                "unit": item.unit,
            }))
        }
        KitchenOp::ShoppingCheck { id, checked } => {
            let item = find_shopping_item(workspace, id)
                .ok_or_else(|| "That shopping item no longer exists.".to_owned())?;
            workspace
                .kitchen
                .set_shopping_checked(&item, checked, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": id.to_string(), "checked": checked}))
        }
        KitchenOp::ShoppingDelete { id } => {
            workspace
                .kitchen
                .delete_shopping_item(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        KitchenOp::CookRecipe {
            recipe_id,
            servings,
        } => {
            workspace
                .kitchen
                .cook_recipe(recipe_id, servings, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "cooked",
                "recipe_id": recipe_id.to_string(),
                "servings": servings,
                "stock_deducted": true,
            }))
        }
        KitchenOp::AddMissingToShopping {
            recipe_id,
            servings,
        } => {
            let added = workspace
                .kitchen
                .add_missing_to_shopping_list(recipe_id, servings, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "shopping_updated",
                "recipe_id": recipe_id.to_string(),
                "servings": servings,
                "missing_lines": added,
            }))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"kitchen.ingredient.create","access":"confirmation","fields":"name (required), category, stock_quantity, stock_unit (required), reorder_threshold, notes, aliases, location, expires_on (YYYY-MM-DD)","description":"Create a pantry ingredient."},
            {"type":"kitchen.ingredient.update","access":"confirmation","fields":"id (required) plus any ingredient field","description":"Update only the supplied ingredient fields; all other fields are preserved."},
            {"type":"kitchen.ingredient.delete","access":"destructive","fields":"id (required)","description":"Delete an ingredient. Fails if a recipe still references it."},
            {"type":"kitchen.recipe.create","access":"confirmation","fields":"name (required), description, base_servings, prep_minutes, cook_minutes, notes, ingredients: [{ingredient_id, quantity, unit, note}] (at least one)","description":"Create a recipe with ingredient lines."},
            {"type":"kitchen.recipe.update","access":"confirmation","fields":"id (required) plus any recipe field; ingredients replaces all lines if supplied","description":"Update a recipe; unspecified fields and lines are preserved."},
            {"type":"kitchen.recipe.delete","access":"destructive","fields":"id (required)","description":"Delete a recipe and its meal-plan entries."},
            {"type":"kitchen.meal_slot.create","access":"confirmation","fields":"name (required)","description":"Create a meal-plan slot."},
            {"type":"kitchen.meal_slot.update","access":"confirmation","fields":"id (required), name (required)","description":"Rename a meal-plan slot."},
            {"type":"kitchen.meal_slot.delete","access":"destructive","fields":"id (required)","description":"Delete a meal slot and its planned meals."},
            {"type":"kitchen.meal_plan.set","access":"confirmation","fields":"date (required), slot_id (required), recipe_id (UUID or null), servings (0 uses recipe base), note","description":"Replace one date+slot with one recipe, or clear the whole slot when recipe_id is null."},
            {"type":"kitchen.meal_plan.add","access":"confirmation","fields":"date (required), slot_id (required), recipe_id (required UUID), servings (0 uses recipe base), note","description":"Add another recipe to a date+slot without removing existing recipes. Slots can hold multiple recipes."},
            {"type":"kitchen.meal_plan.delete","access":"destructive","fields":"id (required)","description":"Delete a meal-plan entry."},
            {"type":"kitchen.supplement.create","access":"confirmation","fields":"name (required), dosage, unit (required), schedule, notes, active","description":"Create a supplement record."},
            {"type":"kitchen.supplement.update","access":"confirmation","fields":"id (required) plus any supplement field","description":"Update only supplied supplement fields."},
            {"type":"kitchen.supplement.delete","access":"destructive","fields":"id (required)","description":"Delete a supplement and its intake history."},
            {"type":"kitchen.supplement_intake.log","access":"confirmation","fields":"supplement_id (required), taken_on (required YYYY-MM-DD), note","description":"Record a supplement intake; duplicate dates are rejected."},
            {"type":"kitchen.supplement_intake.delete","access":"destructive","fields":"id (required)","description":"Delete a supplement intake record."},
            {"type":"kitchen.shopping.add","access":"confirmation","fields":"name (required), quantity (required number), unit (required)","description":"Add a manual shopping-list item."},
            {"type":"kitchen.shopping.check","access":"confirmation","fields":"id (required), checked (required boolean)","description":"Mark a shopping item purchased or unpurchased."},
            {"type":"kitchen.shopping.delete","access":"destructive","fields":"id (required)","description":"Delete a shopping-list item."},
            {"type":"kitchen.recipe.cook","access":"destructive","fields":"recipe_id (required), servings (required, >0)","description":"Cook a recipe and deduct pantry stock. Requires enough stock and compatible units."},
            {"type":"kitchen.recipe.add_missing_to_shopping","access":"confirmation","fields":"recipe_id (required), servings (required, >0)","description":"Add a recipe's missing ingredients to the shopping list."}
        ]
    })
}

fn plan_ingredient_create(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, INGREDIENT_FIELDS)?;
    let name = required_text(arguments, "name")?;
    let unit = required_text(arguments, "stock_unit")?;
    let mut draft = IngredientDraft::new();
    draft.name = name.clone();
    draft.stock_unit = unit;
    apply_ingredient_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::IngredientCreate(draft)),
        preview: format!("Create ingredient '{name}'"),
        destructive: false,
    })
}

fn plan_ingredient_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, INGREDIENT_FIELDS)?;
    let id = super::required_id(arguments, "id")?;
    let existing = workspace
        .kitchen
        .ingredient(id)
        .map_err(error_text)?
        .ok_or_else(|| "That ingredient no longer exists.".to_owned())?;
    let mut draft = ingredient_draft_from(&existing);
    let fields = apply_ingredient_fields(arguments, &mut draft)?;
    let preview = format!(
        "Update ingredient '{}'{}",
        existing.name,
        field_summary(&fields)
    );
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::IngredientUpdate { id, draft }),
        preview,
        destructive: false,
    })
}

fn plan_ingredient_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = super::required_id(arguments, "id")?;
    let item = workspace
        .kitchen
        .ingredient(id)
        .map_err(error_text)?
        .ok_or_else(|| "That ingredient no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::IngredientDelete { id }),
        preview: format!("Delete ingredient '{}'. This cannot be undone.", item.name),
        destructive: true,
    })
}

fn plan_recipe_create(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, RECIPE_FIELDS)?;
    let name = required_text(arguments, "name")?;
    let mut draft = RecipeDraft::new();
    draft.name = name.clone();
    let fields = apply_recipe_fields(arguments, &mut draft)?;
    let _ = fields;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::RecipeCreate(draft)),
        preview: format!("Create recipe '{name}'"),
        destructive: false,
    })
}

fn plan_recipe_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, RECIPE_FIELDS)?;
    let id = super::required_id(arguments, "id")?;
    let existing = workspace
        .kitchen
        .recipe(id)
        .map_err(error_text)?
        .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
    let mut draft = recipe_draft_from(&existing);
    let fields = apply_recipe_fields(arguments, &mut draft)?;
    let preview = format!(
        "Update recipe '{}'{}",
        existing.name,
        field_summary(&fields)
    );
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::RecipeUpdate { id, draft }),
        preview,
        destructive: false,
    })
}

fn plan_recipe_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = super::required_id(arguments, "id")?;
    let item = workspace
        .kitchen
        .recipe(id)
        .map_err(error_text)?
        .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::RecipeDelete { id }),
        preview: format!(
            "Delete recipe '{}' and its meal-plan entries. This cannot be undone.",
            item.name
        ),
        destructive: true,
    })
}

fn plan_meal_plan_add(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(
        arguments,
        &["date", "slot_id", "recipe_id", "servings", "note"],
    )?;
    let date = super::optional_date(arguments, "date")?.ok_or("The field 'date' is required.")?;
    let slot_id = super::required_id(arguments, "slot_id")?;
    let slot = workspace
        .kitchen
        .meal_slots()
        .map_err(error_text)?
        .into_iter()
        .find(|slot| slot.id == slot_id)
        .ok_or_else(|| "That meal slot no longer exists.".to_owned())?;
    let recipe_id = super::required_id(arguments, "recipe_id")?;
    let recipe = workspace
        .kitchen
        .recipe(recipe_id)
        .map_err(error_text)?
        .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
    let servings = super::optional_u32(arguments, "servings")?.unwrap_or(0);
    let note = super::optional_text(arguments, "note").unwrap_or_default();
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::MealPlanAdd {
            date,
            slot_id,
            recipe_id,
            servings,
            note,
        }),
        preview: format!(
            "Add recipe '{}' to slot '{}' on {date} (keeps other planned recipes)",
            recipe.name, slot.name
        ),
        destructive: false,
    })
}

fn plan_meal_plan_set(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(
        arguments,
        &["date", "slot_id", "recipe_id", "servings", "note"],
    )?;
    let date = super::optional_date(arguments, "date")?.ok_or("The field 'date' is required.")?;
    let slot_id = super::required_id(arguments, "slot_id")?;
    let slot = workspace
        .kitchen
        .meal_slots()
        .map_err(error_text)?
        .into_iter()
        .find(|slot| slot.id == slot_id)
        .ok_or_else(|| "That meal slot no longer exists.".to_owned())?;
    let recipe_id =
        match arguments.get("recipe_id") {
            None => return Err(
                "The field 'recipe_id' is required for kitchen.meal_plan.set; use null to clear."
                    .to_owned(),
            ),
            Some(Value::Null) => None,
            Some(Value::String(value)) => Some(
                value
                    .parse::<RecipeId>()
                    .map_err(|_| "The field 'recipe_id' is not a valid id.".to_owned())?,
            ),
            Some(_) => return Err("The field 'recipe_id' must be an id string or null.".to_owned()),
        };
    let servings = super::optional_u32(arguments, "servings")?.unwrap_or(0);
    let note = super::optional_text(arguments, "note").unwrap_or_default();
    let preview = if let Some(recipe_id) = recipe_id {
        let recipe = workspace
            .kitchen
            .recipe(recipe_id)
            .map_err(error_text)?
            .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
        format!(
            "Plan recipe '{}' in slot '{}' on {date}",
            recipe.name, slot.name
        )
    } else {
        format!("Clear planned meal in slot '{}' on {date}", slot.name)
    };
    let destructive = recipe_id.is_none();
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::MealPlanSet {
            date,
            slot_id,
            recipe_id,
            servings,
            note,
        }),
        preview,
        destructive,
    })
}

fn plan_meal_plan_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = super::required_id(arguments, "id")?;
    let start = NaiveDate::from_ymd_opt(2000, 1, 1).expect("valid date");
    let end = NaiveDate::from_ymd_opt(2100, 1, 1).expect("valid date");
    let entry: Option<MealPlanEntry> = workspace
        .kitchen
        .meal_plan_entries(start, end)
        .map_err(error_text)?
        .into_iter()
        .find(|entry| entry.id == id);
    let Some(entry) = entry else {
        return Err("That meal-plan entry no longer exists.".to_owned());
    };
    let recipe = workspace
        .kitchen
        .recipe(entry.recipe_id)
        .map_err(error_text)?
        .map(|recipe| recipe.name)
        .unwrap_or_else(|| "unknown recipe".to_owned());
    let slot = workspace
        .kitchen
        .meal_slots()
        .map_err(error_text)?
        .into_iter()
        .find(|slot| slot.id == entry.slot_id)
        .map(|slot| slot.name)
        .unwrap_or_else(|| "unknown slot".to_owned());
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::MealPlanDelete { id }),
        preview: format!(
            "Delete planned meal '{}' in '{}' on {}. This cannot be undone.",
            recipe, slot, entry.plan_date
        ),
        destructive: true,
    })
}

fn plan_supplement_create(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, SUPPLEMENT_FIELDS)?;
    let name = required_text(arguments, "name")?;
    let _unit = required_text(arguments, "unit")?;
    let mut draft = SupplementDraft::new();
    draft.name = name.clone();
    apply_supplement_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::SupplementCreate(draft)),
        preview: format!("Create supplement '{name}'"),
        destructive: false,
    })
}

fn plan_supplement_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, SUPPLEMENT_FIELDS)?;
    let id = super::required_id(arguments, "id")?;
    let existing = workspace
        .kitchen
        .supplements()
        .map_err(error_text)?
        .into_iter()
        .find(|supplement| supplement.id == id)
        .ok_or_else(|| "That supplement no longer exists.".to_owned())?;
    let mut draft = supplement_draft_from(&existing);
    let fields = apply_supplement_fields(arguments, &mut draft)?;
    let preview = format!(
        "Update supplement '{}'{}",
        existing.name,
        field_summary(&fields)
    );
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::SupplementUpdate { id, draft }),
        preview,
        destructive: false,
    })
}

fn plan_supplement_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = super::required_id(arguments, "id")?;
    let item = workspace
        .kitchen
        .supplements()
        .map_err(error_text)?
        .into_iter()
        .find(|supplement| supplement.id == id)
        .ok_or_else(|| "That supplement no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::SupplementDelete { id }),
        preview: format!(
            "Delete supplement '{}' and its intake history. This cannot be undone.",
            item.name
        ),
        destructive: true,
    })
}

fn plan_intake_log(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["supplement_id", "taken_on", "note"])?;
    let supplement_id = super::required_id(arguments, "supplement_id")?;
    let supplement = workspace
        .kitchen
        .supplements()
        .map_err(error_text)?
        .into_iter()
        .find(|supplement| supplement.id == supplement_id)
        .ok_or_else(|| "That supplement no longer exists.".to_owned())?;
    let taken_on =
        super::optional_date(arguments, "taken_on")?.ok_or("The field 'taken_on' is required.")?;
    let note = super::optional_text(arguments, "note").unwrap_or_default();
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::SupplementIntakeLog {
            supplement_id,
            taken_on,
            note,
        }),
        preview: format!("Log supplement '{}' taken on {taken_on}", supplement.name),
        destructive: false,
    })
}

fn plan_intake_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id: SupplementIntakeId = super::required_id(arguments, "id")?;
    let intake = find_intake(workspace, id);
    let preview = match intake {
        Some((intake, name)) => format!(
            "Delete supplement intake '{}' from {} (id {}). This cannot be undone.",
            name, intake.taken_on, id
        ),
        None => format!("Delete supplement intake {id}. This cannot be undone."),
    };
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::SupplementIntakeDelete { id }),
        preview,
        destructive: true,
    })
}

fn plan_shopping_add(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["name", "quantity", "unit"])?;
    let name = required_text(arguments, "name")?;
    let quantity = required_f64(arguments, "quantity")?;
    let unit = required_text(arguments, "unit")?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::ShoppingAdd {
            name: name.clone(),
            quantity,
            unit: unit.clone(),
        }),
        preview: format!("Add '{name}' ({quantity} {unit}) to the shopping list"),
        destructive: false,
    })
}

fn plan_shopping_check(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["id", "checked"])?;
    let id = super::required_id(arguments, "id")?;
    let checked = arguments
        .get("checked")
        .and_then(Value::as_bool)
        .ok_or_else(|| "The field 'checked' is required and must be true or false.".to_owned())?;
    let item = find_shopping_item(workspace, id)
        .ok_or_else(|| "That shopping item no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::ShoppingCheck { id, checked }),
        preview: format!(
            "Mark shopping item '{}' as {}",
            item.name,
            if checked {
                "purchased"
            } else {
                "not purchased"
            }
        ),
        destructive: false,
    })
}

fn plan_shopping_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = super::required_id(arguments, "id")?;
    let item = find_shopping_item(workspace, id)
        .ok_or_else(|| "That shopping item no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::ShoppingDelete { id }),
        preview: format!(
            "Delete shopping item '{}'. This cannot be undone.",
            item.name
        ),
        destructive: true,
    })
}

fn plan_cook(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["recipe_id", "servings"])?;
    let recipe_id = super::required_id(arguments, "recipe_id")?;
    let recipe = workspace
        .kitchen
        .recipe(recipe_id)
        .map_err(error_text)?
        .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
    let servings = required_u32(arguments, "servings")?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::CookRecipe {
            recipe_id,
            servings,
        }),
        preview: format!(
            "Cook recipe '{}' for {servings} serving(s) and deduct pantry stock. This cannot be undone.",
            recipe.name
        ),
        destructive: true,
    })
}

fn plan_add_missing(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["recipe_id", "servings"])?;
    let recipe_id = super::required_id(arguments, "recipe_id")?;
    let recipe = workspace
        .kitchen
        .recipe(recipe_id)
        .map_err(error_text)?
        .ok_or_else(|| "That recipe no longer exists.".to_owned())?;
    let servings = required_u32(arguments, "servings")?;
    Ok(AppOp {
        action: AppAction::Kitchen(KitchenOp::AddMissingToShopping {
            recipe_id,
            servings,
        }),
        preview: format!(
            "Add missing ingredients for '{}' ({servings} serving(s)) to the shopping list",
            recipe.name
        ),
        destructive: false,
    })
}

fn apply_ingredient_fields(
    arguments: &Value,
    draft: &mut IngredientDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if apply_string(arguments, "category", &mut draft.category)? {
        fields.push("category".to_owned());
    }
    if apply_f64(arguments, "stock_quantity", &mut draft.stock_quantity)? {
        fields.push("stock_quantity".to_owned());
    }
    if apply_string(arguments, "stock_unit", &mut draft.stock_unit)? {
        fields.push("stock_unit".to_owned());
    }
    if apply_f64(arguments, "reorder_threshold", &mut draft.reorder_threshold)? {
        fields.push("reorder_threshold".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    if apply_string(arguments, "aliases", &mut draft.aliases)? {
        fields.push("aliases".to_owned());
    }
    if apply_string(arguments, "location", &mut draft.location)? {
        fields.push("location".to_owned());
    }
    if apply_optional_date(arguments, "expires_on", &mut draft.expires_on)? {
        fields.push("expires_on".to_owned());
    }
    Ok(fields)
}

fn apply_recipe_fields(arguments: &Value, draft: &mut RecipeDraft) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if apply_string(arguments, "description", &mut draft.description)? {
        fields.push("description".to_owned());
    }
    if apply_u32(arguments, "base_servings", &mut draft.base_servings)? {
        fields.push("base_servings".to_owned());
    }
    if apply_u32(arguments, "prep_minutes", &mut draft.prep_minutes)? {
        fields.push("prep_minutes".to_owned());
    }
    if apply_u32(arguments, "cook_minutes", &mut draft.cook_minutes)? {
        fields.push("cook_minutes".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    if arguments.get("ingredients").is_some() {
        draft.ingredients = parse_recipe_ingredients(arguments)?;
        fields.push("ingredients".to_owned());
    }
    Ok(fields)
}

fn apply_supplement_fields(
    arguments: &Value,
    draft: &mut SupplementDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if apply_f64(arguments, "dosage", &mut draft.dosage)? {
        fields.push("dosage".to_owned());
    }
    if apply_string(arguments, "unit", &mut draft.unit)? {
        fields.push("unit".to_owned());
    }
    if apply_string(arguments, "schedule", &mut draft.schedule)? {
        fields.push("schedule".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    if apply_bool(arguments, "active", &mut draft.active)? {
        fields.push("active".to_owned());
    }
    Ok(fields)
}

fn parse_recipe_ingredients(arguments: &Value) -> Result<Vec<RecipeIngredientDraft>, String> {
    let lines = arguments
        .get("ingredients")
        .and_then(Value::as_array)
        .ok_or_else(|| "The field 'ingredients' must be an array.".to_owned())?;
    let mut result = Vec::with_capacity(lines.len());
    for line in lines {
        ensure_allowed(line, &["ingredient_id", "quantity", "unit", "note"])?;
        let ingredient_id = super::required_id(line, "ingredient_id")?;
        let quantity = required_f64(line, "quantity")?;
        let unit = required_text(line, "unit")?;
        let note = super::optional_text(line, "note").unwrap_or_default();
        result.push(RecipeIngredientDraft {
            ingredient_id,
            quantity,
            unit,
            note,
        });
    }
    Ok(result)
}

fn ingredient_draft_from(item: &Ingredient) -> IngredientDraft {
    IngredientDraft {
        name: item.name.clone(),
        category: item.category.clone(),
        stock_quantity: item.stock_quantity,
        stock_unit: item.stock_unit.clone(),
        reorder_threshold: item.reorder_threshold,
        notes: item.notes.clone(),
        aliases: item.aliases.clone(),
        location: item.location.clone(),
        expires_on: item.expires_on,
    }
}

fn recipe_draft_from(item: &Recipe) -> RecipeDraft {
    RecipeDraft {
        name: item.name.clone(),
        description: item.description.clone(),
        base_servings: item.base_servings,
        prep_minutes: item.prep_minutes,
        cook_minutes: item.cook_minutes,
        notes: item.notes.clone(),
        ingredients: item
            .ingredients
            .iter()
            .map(|line| RecipeIngredientDraft {
                ingredient_id: line.ingredient_id,
                quantity: line.quantity,
                unit: line.unit.clone(),
                note: line.note.clone(),
            })
            .collect(),
    }
}

fn supplement_draft_from(item: &Supplement) -> SupplementDraft {
    SupplementDraft {
        name: item.name.clone(),
        dosage: item.dosage,
        unit: item.unit.clone(),
        schedule: item.schedule.clone(),
        notes: item.notes.clone(),
        active: item.active,
    }
}

fn find_shopping_item(workspace: &Workspace, id: ShoppingItemId) -> Option<ShoppingItem> {
    workspace
        .kitchen
        .shopping_items()
        .ok()?
        .into_iter()
        .find(|item| item.id == id)
}

fn find_intake(
    workspace: &Workspace,
    id: SupplementIntakeId,
) -> Option<(SupplementIntake, String)> {
    let supplements = workspace.kitchen.supplements().ok()?;
    for supplement in supplements {
        for intake in workspace.kitchen.supplement_intakes(supplement.id).ok()? {
            if intake.id == id {
                return Some((intake, supplement.name));
            }
        }
    }
    None
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value)
        .map_err(|error| format!("Could not serialize local record: {error}"))
}

fn field_summary(fields: &[String]) -> String {
    if fields.is_empty() {
        String::new()
    } else {
        format!(" (fields: {})", fields.join(", "))
    }
}
