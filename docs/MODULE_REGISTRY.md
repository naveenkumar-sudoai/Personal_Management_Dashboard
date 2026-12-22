# Module and dashboard registry

The central registry lives in [crates/core/src/modules.rs](../crates/core/src/modules.rs). It is the single source of truth for navigation and dashboard metadata. UI code must not maintain a separate hand-written navigation list.

## Why a registry exists

The registry keeps these facts together:

- stable id (`"home"`, `"planning"`, …);
- display name and description;
- glyph/icon;
- default visibility and essential flag;
- implementation status and truthful phase note;
- navigation order (array order);
- dashboard widget metadata, default enabled state, default width and availability.

This is configuration-driven navigation without a dynamic plugin system. A future module can become available by updating its metadata, adding a view and wiring providers/services; the shell, settings visibility list and planning pages no longer need a separate hardcoded list.

## Module IDs and statuses

Status meanings:

- **Available** — the initial feature set is usable and tested.
- **Partial** — some real functionality is available; the remaining scope is plainly stated.
- **Planned** — no production functionality exists. The navigation page only explains the roadmap; it stores no user data.

Current registry (default order):

| Id | Name | Icon | Default visible | Essential | Status | Phase | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `home` | Home | ⌂ | yes | yes | Available | Phase 1 | Implemented dashboard widgets. |
| `planning` | Planning | ✓ | yes | no | Partial | Phase 2 | Task management is usable; goals and saved views pending. |
| `calendar` | Calendar | ▦ | yes | no | Planned | Phase 4 | No event data stored. |
| `wellness` | Wellness | ♡ | yes | no | Planned | Phase 4 | No wellness data stored. |
| `kitchen` | Kitchen | ◉ | yes | no | Planned | Phase 5 | No ingredient/recipe data stored. |
| `projects` | Projects | ◈ | yes | no | Planned | Phase 3 | Git will be read-only initially. |
| `journal` | Journal | ✎ | yes | no | Planned | Phase 2 | No journal data stored. |
| `inventory` | Inventory | ▣ | yes | no | Planned | Phase 5 | No inventory data stored. |
| `ai` | AI Assistant | ✦ | yes | no | Partial | Phase 6 | Panel shell + provider/tool contracts; no networking. |
| `settings` | Settings | ⚙ | yes | yes | Available | Phase 1 | Appearance, navigation, dashboard, data, startup, AI and about. |

The icons are typographic glyphs, not external image assets. System font fallback is enabled, so rendering may vary slightly by desktop font set.

### Essential modules and navigation

- Home and Settings are essential and cannot be hidden.
- Every module is visible on a fresh configuration.
- Users can hide non-essential modules and reorder all entries in Settings.
- Sidebar draws modules in the normalized config order.
- The last visited module is stored in `config.navigation.last_module`. If it becomes hidden/unknown, normalization falls back to Home.
- Optional unmanaged/unknown ids from a future build remain in config but are ignored by this build.

### Status markers

- Available modules normally have no marker.
- Partial modules get an accent dot.
- Planned modules get a muted dot.
- Hovering a navigation item shows description, status and status detail.
- Planned pages explicitly say the module is not implemented and list intended capabilities. They are not fake demos.

## Dashboard widget registry

| Id | Name | Available | Default enabled | Default width | Phase |
| --- | --- | --- | --- | --- | --- |
| `quick_capture` | Quick capture | yes | yes | full | 1 |
| `today_tasks` | Today's tasks | yes | yes | half | 1 |
| `upcoming_tasks` | Upcoming tasks | yes | yes | half | 1 |
| `task_summary` | Task overview | yes | yes | full | 1 |
| `goal_progress` | Goal progress | no | no | half | 2 |
| `journal_entry` | Journal entry | no | no | half | 2 |
| `active_projects` | Active projects | no | no | half | 3 |
| `active_timer` | Active project timer | no | no | half | 3 |
| `upcoming_events` | Upcoming events | no | no | half | 4 |
| `daily_routines` | Daily routines | no | no | half | 4 |
| `wellness_ritual` | Exercise and meditation | no | no | half | 4 |
| `meal_plan` | Meal plan | no | no | half | 5 |
| `stock_alerts` | Ingredient stock alerts | no | no | half | 5 |
| `recent_activity` | Recent activity | no | no | full | 6 |

Implementation notes:

- `update.dashboard.widgets` order is display order.
- Users can enable/disable available widgets and switch a widget between half/full width.
- Planned widgets are registered so configuration compatibility exists ahead of implementation, but they cannot be enabled and normalization forces them off.
- Home layout uses two half-width cards per row when the available width is at least 820 logical points. A full-width widget flushes the row. Narrow layouts render every widget full-width.
- The Home renderer currently handles only the four available ids. Unknown/planned enabled ids would render nothing; normalization prevents planned ids from being enabled.
- A default config includes every registered widget (planned ones disabled), which is deliberate for future upgrade behavior.

## Configuration relationship

- Module entries live in `[[navigation.modules]]` with `id` and `visible`.
- Widget entries live in `[[dashboard.widgets]]` with `id`, `enabled` and `size`.
- Built-ins are appended if missing; duplicates are removed; unknown ids are preserved.
- Essential modules are forced visible.
- Unavailable widgets are forced disabled.
- Navigation order is the vector order after normalization.
- Dashboard order is the vector order after normalization.
- The module registry is static; it does not depend on the database. User visibility/order preference is separate.

## Adding a new module

1. Add a `pub const` id and a `ModuleDefinition` to `MODULES`.
2. Give it an honest `status`, `phase`, `status_detail`, icon and default visibility.
3. Add the module-specific crate/service if the domain is substantial; keep desktop code out of it.
4. Add the view under `crates/app/src/views/` and dispatch it in `PccApp::render_current_view`.
5. If it has a Home widget, add the widget definition and implement the Home renderer branch.
6. Add module README under `docs/modules/<id>/README.md`.
7. Update the registry tables here, the development plan and status docs.
8. Tests: unique ids, config defaults/normalization and the feature's own domain/storage tests.

Do not add a dynamic executable plugin loader in V1. The registry is intentionally compile-time code.

## Adding a dashboard widget

1. Add `DashboardWidgetDefinition` with a unique id, name, icon, description, available flag, default enabled/size and phase.
2. For an unavailable widget, leave `available=false`, `default_enabled=false` and tell the truth in the description.
3. For an available widget, implement the branch in `views/home.rs::render_dashboard_widget` and add the necessary data loading to `TaskSummary` or a module-specific summary.
4. Update tests that check ids/defaults.
5. Update this document and the Home module README.
6. Ensure configuration normalization still forces planned widgets off and preserves unknown future ids.

## Invariants and tests

- Module ids unique — tested.
- Dashboard widget ids unique — tested.
- Essential modules default visible — tested.
- Planned widgets default disabled — tested.
- Config defaults include every registered module/widget — tested.
- Missing built-ins appended and essential visibility enforced — tested.
- Unknown entries preserved — tested.
- Planned widgets forced disabled — tested.

If a module is hidden while it is the current module, the app should fall back to Home on normalization/next launch. Settings is essential so it cannot hide itself; Home is always available.
