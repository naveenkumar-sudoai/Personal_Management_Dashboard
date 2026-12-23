# Kitchen

## Purpose

Flexible pantry, recipes, meal planning, supplements and shopping with user-defined units/categories. Stock is never deducted automatically.

## Status

Available for the documented scope.

## Implemented

- Ingredients with stock quantity/unit, category, low-stock threshold, notes, aliases, location and expiry.
- Pantry search across names, categories, locations and aliases; expired/expiring-soon markers.
- Recipes with ingredient lines, base servings, prep/cook time and notes.
- Serving scaling, unit-aware requirement aggregation and missing-ingredient detection.
- Confirmed stock deduction with atomic re-check; no automatic consumption.
- Meal plan with default and custom slots, rename/delete confirmation and weekly recipe assignment.
- Supplements with daily intake history, manual shopping list and missing-ingredient additions.
- Home meal-plan and ingredient-alert widgets.

## Data

- `ingredients`, `recipes`, `recipe_ingredients`, `meal_slots`, `meal_plan_entries`, `supplements`, `shopping_items`.

## UI and code

- `crates/life/src/kitchen.rs`
- `crates/storage/src/sqlite_kitchen_repository.rs`
- `crates/app/src/views/kitchen.rs`, `kitchen_actions.rs`, `kitchen_editors.rs`

## Remaining / known gaps

- Ingredient/recipe photos, recipe tags/categories, multiple recipes per slot, import/export and a stock-movement ledger.
- No stock-movement ledger.
- No nutrition calculations or cloud recipe service.

## Tests

- Unit-conversion and validation tests.
- Storage tests for scaling, missing items, shopping merge, atomic stock deduction, recipe protection, meal slots, alias normalization, expiry and supplement intake history/cascade.
- Stock deduction is only called after the confirmation dialog in the UI.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
