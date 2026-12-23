# Module and dashboard registry

The central registry lives in [crates/core/src/modules.rs](../crates/core/src/modules.rs). It is the single source of truth for navigation and dashboard metadata.

## Why a registry exists

The registry keeps these facts together:

- stable id;
- display name, description and glyph;
- default visibility and essential flag;
- implementation status and truthful phase note;
- navigation order;
- dashboard widget metadata, availability, default enabled state and default width.

This is configuration-driven navigation, not a plugin system. A module becomes available by adding real domain/storage/services/UI, updating its metadata and dispatch; settings and the shell do not need a hand-written navigation list.

## Module IDs and statuses

Status meanings:

- **Available** — the initial feature set is implemented, usable and tested to the documented scope.
- **Partial** — some real functionality exists and the remaining scope is clearly stated.
- **Planned** — no production functionality exists; the page explains the roadmap and stores no data.

Current registry (default order):

| Id | Name | Icon | Default visible | Essential | Status | Phase | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `home` | Home | ⌂ | yes | yes | Available | Phase 1 | Implemented data-backed widgets. |
| `planning` | Planning | ✓ | yes | no | Available | Phase 2 | Tasks, goals, milestones, saved views, bulk actions and shared tags. |
| `calendar` | Calendar | ▦ | yes | no | Available | Phase 4 | Events, recurrence, views, task due dates and in-app/desktop reminders while the app runs; no external sync. |
| `reminders` | Reminders | ⏰ | yes | no | Available | Phase 4 | One-time/daily/weekly/monthly check-ins, target modules, one completion per local date, history and due indicators. |
| `wellness` | Wellness | ♡ | yes | no | Available | Phase 4 | Daily/weekly routines and completion history. |
| `kitchen` | Kitchen | ◉ | yes | no | Available | Phase 5 | Pantry with aliases/expiry, recipes/scaling, multi-recipe meal plan, supplements/history and shopping. |
| `projects` | Projects | ◈ | yes | no | Available | Phase 3 | Project records, pause/resume timer segments, session correction, frozen completion wrap-ups, read-only local Git. |
| `journal` | Journal | ✎ | yes | no | Available | Phase 2 | Daily Markdown entries, links, prompts and export. |
| `inventory` | Inventory | ▣ | yes | no | Available | Phase 5 | Items, low-stock filters and maintenance history. |
| `ai` | AI Assistant | ✦ | yes | no | Partial | Phase 6 | Explicit chat with OS-keyring credentials, full-app read/write data tools with confirmation-gated writes and deletes, and DeepSeek ASR voice; system operations remain manual. |
| `settings` | Settings | ⚙ | yes | yes | Available | Phase 1 | Appearance, sound effects, navigation, dashboard, data, GitHub backup, journal prompts, startup, AI, configurable shortcuts and about. |

Icons are typographic glyphs; system font fallback may vary rendering.

### Navigation rules

- Home and Settings are essential and cannot be hidden.
- Every module is visible on a fresh configuration.
- Users can hide non-essential modules and reorder all entries in Settings.
- The last visited module is stored in `config.navigation.last_module`; normalization falls back to Home when necessary.
- Unknown ids from a future build remain in config and are ignored by this build.
- Partial modules show an accent dot; planned modules show a muted dot; hover shows description, status and status detail.

## Dashboard widget registry

| Id | Name | Available | Default enabled | Default width | Phase |
| --- | --- | --- | --- | --- | --- |
| `quick_capture` | Quick capture | yes | yes | full | 1 |
| `today_tasks` | Today's tasks | yes | yes | half | 1 |
| `upcoming_tasks` | Upcoming tasks | yes | yes | half | 1 |
| `task_summary` | Task overview | yes | yes | full | 1 |
| `goal_progress` | Goal progress | yes | yes | half | 2 |
| `journal_entry` | Journal entry | yes | yes | half | 2 |
| `active_projects` | Active projects | yes | yes | half | 3 |
| `active_timer` | Active project timer | yes | yes | half | 3 |
| `upcoming_events` | Upcoming events | yes | yes | half | 4 |
| `daily_routines` | Daily routines | yes | yes | half | 4 |
| `wellness_ritual` | Wellness rhythm | yes | yes | half | 4 |
| `meal_plan` | Meal plan | yes | yes | half | 5 |
| `stock_alerts` | Ingredient stock alerts | yes | yes | half | 5 |
| `recent_activity` | Recent activity | yes | yes | full | 6 |

Implementation notes:

- `dashboard.widgets` order is display order.
- Users may enable/disable available widgets and choose half/full width.
- Unavailable widgets remain registered for forward-compatible configuration but are forced disabled by normalization.
- Schema 2 migration enables the newly available Home widgets once for schema-1 users without changing order/width; it does not re-enable a widget a schema-2 user later disables.
- Home layout uses two half-width cards per row when available width is at least 820 logical points; full-width cards flush the row. Narrow layouts use one column.
- The Home renderer implements every available id above, including the derived six-source recent-activity feed and seven-day wellness rhythm.

## Configuration relationship

- Modules are `[[navigation.modules]]` with `id` and `visible`.
- Widgets are `[[dashboard.widgets]]` with `id`, `enabled` and `size`.
- Built-ins are appended when missing, duplicates removed, unknown ids preserved.
- Essential modules are forced visible; unavailable widgets are forced disabled.
- The registry is static compile-time code.

## Adding a module or widget

1. Add domain and repository contract in `pcc-life` (or `pcc-tasks`) if substantial.
2. Add an append-only migration, repository implementation and tests.
3. Add service validation/business rules and tests.
4. Add app cache state, load/version keys, actions and dialogs.
5. Add the view and dispatch branch; add a module README.
6. Add a registry entry with honest status and phase.
7. Add a Home widget only if it has real data, a renderer branch and a registry entry.
8. Update this document, `DATA_MODEL.md`, `IMPLEMENTATION_STATUS.md` and `AI_CONTEXT.md`.
9. Run format/check/clippy/tests and a UI smoke check.

## Invariants and tests

- Module ids unique, widget ids unique.
- Essential modules default visible.
- Unavailable/planned widgets, if any are registered later, cannot be enabled.
- Config defaults include every registered module/widget.
- Missing built-ins are appended, essential visibility enforced, unknown entries preserved.
- Schema-2 upgrade enables newly available widgets once.
- Every available widget has a Home renderer branch; unknown/planned enabled ids cannot be stored through normalization.
