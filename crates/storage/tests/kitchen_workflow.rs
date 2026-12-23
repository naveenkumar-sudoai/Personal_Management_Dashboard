//! Kitchen stock, recipe scaling, meal plan, supplements and shopping over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{
    IngredientDraft, KitchenService, RecipeDraft, RecipeIngredientDraft, SupplementDraft,
    SupplementIntakeDraft,
};
use pcc_storage::{Database, SqliteKitchenRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn kitchen() -> KitchenService<SqliteKitchenRepository> {
    let database = Database::open_in_memory().expect("open database");
    KitchenService::new(SqliteKitchenRepository::new(database))
}

fn ingredient(name: &str, quantity: f64, unit: &str) -> IngredientDraft {
    IngredientDraft {
        name: name.to_owned(),
        category: "Pantry".to_owned(),
        stock_quantity: quantity,
        stock_unit: unit.to_owned(),
        reorder_threshold: 0.0,
        notes: String::new(),
        aliases: String::new(),
        location: "Pantry".to_owned(),
        expires_on: None,
    }
}

#[test]
fn recipes_scale_convert_units_and_deduct_only_with_stock() {
    let kitchen = kitchen();
    let rice = kitchen
        .create_ingredient(ingredient("Rice", 0.5, "kg"), now())
        .expect("rice");
    let milk = kitchen
        .create_ingredient(ingredient("Milk", 500.0, "ml"), now())
        .expect("milk");
    let recipe = kitchen
        .create_recipe(
            RecipeDraft {
                name: "Rice pudding".to_owned(),
                description: "Test recipe".to_owned(),
                base_servings: 2,
                prep_minutes: 5,
                cook_minutes: 20,
                notes: String::new(),
                ingredients: vec![
                    RecipeIngredientDraft {
                        ingredient_id: rice.id,
                        quantity: 0.4,
                        unit: "kg".to_owned(),
                        note: String::new(),
                    },
                    RecipeIngredientDraft {
                        ingredient_id: milk.id,
                        quantity: 250.0,
                        unit: "ml".to_owned(),
                        note: String::new(),
                    },
                ],
            },
            now(),
        )
        .expect("recipe");
    let plan = kitchen.recipe_plan(recipe.id, 4).expect("plan");
    assert_eq!(plan.requirements.len(), 2);
    let rice_line = plan
        .requirements
        .iter()
        .find(|line| line.ingredient_id == rice.id)
        .expect("rice line");
    assert!((rice_line.required - 0.8).abs() < 0.0001);
    assert!((rice_line.missing - 0.3).abs() < 0.0001);
    assert!(!plan.can_cook());
    assert!(kitchen.cook_recipe(recipe.id, 4, now()).is_err());

    let added = kitchen
        .add_missing_to_shopping_list(recipe.id, 4, now())
        .expect("shopping");
    assert_eq!(added, 1);
    let shopping = kitchen.shopping_items().expect("items");
    assert_eq!(shopping.len(), 1);
    assert_eq!(shopping[0].name, "Rice");
    assert!((shopping[0].quantity - 0.3).abs() < 0.0001);
    assert_eq!(
        kitchen
            .shopping_items()
            .expect("items")
            .first()
            .and_then(|item| item.ingredient_id),
        Some(rice.id)
    );

    let stocked = kitchen
        .update_ingredient(
            rice.id,
            IngredientDraft {
                stock_quantity: 1.0,
                ..ingredient("Rice", 1.0, "kg")
            },
            now(),
        )
        .expect("restock");
    assert_eq!(stocked.stock_quantity, 1.0);
    let plan = kitchen.recipe_plan(recipe.id, 4).expect("plan");
    assert!(plan.can_cook());
    kitchen.cook_recipe(recipe.id, 4, now()).expect("cook");
    let rice = kitchen.ingredient(rice.id).expect("load").expect("rice");
    let milk = kitchen.ingredient(milk.id).expect("load").expect("milk");
    assert!((rice.stock_quantity - 0.2).abs() < 0.0001);
    assert!(milk.stock_quantity.abs() < 0.0001);
    assert!(
        kitchen.delete_ingredient(rice.id).is_err(),
        "ingredients referenced by recipes must be protected"
    );
}

#[test]
fn ingredient_aliases_location_and_expiry_are_normalized_and_stored() {
    let kitchen = kitchen();
    let ingredient = kitchen
        .create_ingredient(
            IngredientDraft {
                name: "Basmati".to_owned(),
                aliases: " Paddy, rice , RICE ,  Grain , ".to_owned(),
                location: "Pantry shelf 2".to_owned(),
                expires_on: Some(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()),
                ..ingredient("Basmati", 1.0, "kg")
            },
            now(),
        )
        .expect("ingredient");
    assert_eq!(ingredient.aliases, "Grain, Paddy, rice");
    assert_eq!(ingredient.location, "Pantry shelf 2");
    assert!(ingredient.is_expiring_soon(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(), 7));
    assert!(!ingredient.is_expired(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));
    assert!(ingredient.is_expired(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()));
}

#[test]
fn meal_slots_planning_supplements_and_shopping_round_trip() {
    let kitchen = kitchen();
    let slots = kitchen.meal_slots().expect("default slots");
    assert_eq!(slots.len(), 4);
    let custom = kitchen
        .create_meal_slot("Midnight snack", now())
        .expect("custom slot");
    assert_eq!(custom.position, 4);
    let recipe = kitchen
        .create_recipe(
            RecipeDraft {
                name: "Toast".to_owned(),
                base_servings: 1,
                ingredients: vec![RecipeIngredientDraft {
                    ingredient_id: kitchen
                        .create_ingredient(ingredient("Bread", 4.0, "pcs"), now())
                        .expect("bread")
                        .id,
                    quantity: 2.0,
                    unit: "pcs".to_owned(),
                    note: String::new(),
                }],
                ..RecipeDraft::new()
            },
            now(),
        )
        .expect("recipe");
    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    kitchen
        .set_meal_plan_entry(date, custom.id, Some(recipe.id), 2, "late", now())
        .expect("plan");
    let entries = kitchen
        .meal_plan_entries(date, date)
        .expect("planned entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].servings, 2);
    kitchen
        .set_meal_plan_entry(date, custom.id, None, 0, "", now())
        .expect("clear");
    assert!(
        kitchen
            .meal_plan_entries(date, date)
            .expect("entries")
            .is_empty()
    );

    let supplement = kitchen
        .create_supplement(
            SupplementDraft {
                name: "Vitamin D".to_owned(),
                dosage: 1000.0,
                unit: "IU".to_owned(),
                schedule: "After breakfast".to_owned(),
                notes: String::new(),
                active: true,
            },
            now(),
        )
        .expect("supplement");
    let intake = kitchen
        .log_supplement_intake(
            supplement.id,
            SupplementIntakeDraft {
                taken_on: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                note: "With breakfast".to_owned(),
            },
            now(),
        )
        .expect("intake");
    assert_eq!(
        kitchen
            .supplement_intakes(supplement.id)
            .expect("intakes")
            .len(),
        1
    );
    assert!(
        kitchen
            .log_supplement_intake(
                supplement.id,
                SupplementIntakeDraft {
                    taken_on: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                    note: String::new(),
                },
                now(),
            )
            .is_err()
    );
    kitchen
        .delete_supplement_intake(intake.id)
        .expect("delete intake");
    assert!(
        kitchen
            .supplement_intakes(supplement.id)
            .expect("intakes")
            .is_empty()
    );
    assert_eq!(
        kitchen.supplements().expect("supplements")[0].name,
        "Vitamin D"
    );
    kitchen
        .update_supplement(
            supplement.id,
            SupplementDraft {
                name: "Vitamin D".to_owned(),
                dosage: 2000.0,
                unit: "IU".to_owned(),
                schedule: "After breakfast".to_owned(),
                notes: "Winter dose".to_owned(),
                active: true,
            },
            now(),
        )
        .expect("update supplement");
    assert_eq!(
        kitchen.supplements().expect("supplements")[0].dosage,
        2000.0
    );
    kitchen
        .log_supplement_intake(
            supplement.id,
            SupplementIntakeDraft {
                taken_on: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
                note: String::new(),
            },
            now(),
        )
        .expect("second intake");
    kitchen
        .delete_supplement(supplement.id)
        .expect("delete supplement");
    assert!(
        kitchen
            .supplement_intakes(supplement.id)
            .expect("intakes after delete")
            .is_empty(),
        "supplement intake history must cascade with its supplement"
    );

    let item = kitchen
        .create_shopping_item("Coffee", 2.0, "pcs", now())
        .expect("shopping item");
    kitchen
        .set_shopping_checked(&item, true, now())
        .expect("check item");
    assert!(kitchen.shopping_items().expect("items")[0].checked);
    kitchen.delete_shopping_item(item.id).expect("delete item");
    kitchen.delete_meal_slot(custom.id).expect("delete slot");
}

#[test]
fn meal_slots_support_multiple_recipes_and_set_replaces_the_slot() {
    let kitchen = kitchen();
    let ingredient = kitchen
        .create_ingredient(ingredient("Oats", 500.0, "g"), now())
        .expect("oats");
    let first = kitchen
        .create_recipe(
            RecipeDraft {
                name: "Oats bowl".to_owned(),
                base_servings: 1,
                ingredients: vec![RecipeIngredientDraft {
                    ingredient_id: ingredient.id,
                    quantity: 80.0,
                    unit: "g".to_owned(),
                    note: String::new(),
                }],
                ..RecipeDraft::new()
            },
            now(),
        )
        .expect("first recipe");
    let second = kitchen
        .create_recipe(
            RecipeDraft {
                name: "Banana".to_owned(),
                base_servings: 1,
                ingredients: vec![RecipeIngredientDraft {
                    ingredient_id: ingredient.id,
                    quantity: 100.0,
                    unit: "g".to_owned(),
                    note: String::new(),
                }],
                ..RecipeDraft::new()
            },
            now(),
        )
        .expect("second recipe");
    let slot = kitchen.create_meal_slot("Breakfast", now()).expect("slot");
    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    kitchen
        .add_meal_plan_entry(date, slot.id, first.id, 1, "first", now())
        .expect("add first");
    kitchen
        .add_meal_plan_entry(date, slot.id, second.id, 1, "second", now())
        .expect("add second");
    let entries = kitchen.meal_plan_entries(date, date).expect("entries");
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().any(|entry| entry.recipe_id == first.id));
    assert!(entries.iter().any(|entry| entry.recipe_id == second.id));

    kitchen
        .set_meal_plan_entry(date, slot.id, Some(first.id), 2, "replace", now())
        .expect("replace slot");
    let entries = kitchen.meal_plan_entries(date, date).expect("entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].recipe_id, first.id);
    assert_eq!(entries[0].servings, 2);

    kitchen
        .clear_meal_plan_slot(date, slot.id)
        .expect("clear slot");
    assert!(
        kitchen
            .meal_plan_entries(date, date)
            .expect("entries")
            .is_empty()
    );
}
