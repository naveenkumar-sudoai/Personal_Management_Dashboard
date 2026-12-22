# Kitchen

## Purpose

A flexible kitchen system suited to Indian cooking and changing ingredient inventories. It must not force a fixed ingredient catalogue, fixed unit list or fixed diet plan. Users enter their own ingredients, aliases, units, recipes, meals and personal supplement records.

## Status

**Planned — not implemented.** No ingredients, recipes, meal plans, supplements or shopping lists are stored. The page only describes the intended scope.

## Planned features

### Ingredients

- User-defined names, quantities, units and custom units.
- Categories, storage location, optional expiry and low-stock threshold.
- Notes and custom aliases.
- Practical Indian ingredient aliases without a forced catalogue.

### Recipes

- Name, ingredients and quantities, servings, preparation time and cooking instructions.
- Categories, tags, optional photos and personal modifications.
- Serving-size adjustment and ingredient quantity recalculation.
- Ingredient availability checks and missing-ingredient lists.

### Meal planner and diet planner

- Daily and weekly meal schedules.
- Breakfast, lunch, dinner and custom slots.
- Link meals to saved recipes.
- Allow custom diet plans; do not impose a fixed plan.

### Supplements

- Custom supplement records, user-entered schedules, personal notes and intake history.
- Store only information supplied by the user; provide no medical or dosage recommendations.

### Shopping list

- Generate lists from missing recipe ingredients and manually added purchases.
- Never deduct pantry stock unless the user explicitly confirms consumption/cooking.

## Proposed data models (not yet implemented)

- Ingredient, ingredient alias, unit definition.
- Recipe, recipe ingredient (ingredient, quantity, unit, note), recipe tag/category.
- Meal plan/occurrence and slots.
- Supplement, schedule and intake record.
- Shopping list and list items with provenance (manual ingredient/recipe/session).
- Optional attachments: recipe photos under the managed attachments directory, not as SQLite blobs.
- Stock movements: explicit consumption/adjustment records, so stock is auditable and never automatically deducted.

## Database tables

**None yet.** A future migration must be designed with FK/cascade rules and tests, especially for recipe ingredients and shopping-list provenance.

## Interfaces

**None yet.** Planned boundaries:

- Kitchen service for ingredients, recipes, serving scaling, availability and meal planning.
- Supplement service with user-entered data only.
- Shopping-list generation from an explicit missing-ingredient query plus manual items.
- Repository trait independent of egui.

## Dependencies

Planned: `pcc-core`, chrono, possibly a dedicated `pcc-kitchen` crate. Attachments may eventually use an image loader, but do not add one until photos are implemented.

## Tests

None yet. Future tests must cover serving arithmetic, unit conversion/custom units, availability/missing lists, alias matching, no automatic stock deduction, user-entered supplement data and import/export behavior.

## Extension instructions

1. Design an analysis of units/quantities before coding; avoid double-unit conversions that silently lose accuracy.
2. Keep aliases user-defined and searchable; do not seed a full ingredient catalogue.
3. Add migrations and tests for recipe ingredient deletion and historical meal references.
4. Store photos as files in `attachments/`; keep relative references and integrity checks.
5. Implement supplement fields without dosage advice or recommendations.
6. Do not implement cloud sync or external nutrition services for V1.
