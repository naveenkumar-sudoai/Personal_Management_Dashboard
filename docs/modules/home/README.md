# Home

## Purpose

Configurable daily overview of the workspace. Home owns no database records; each widget reads a real module cache or service-backed summary.

## Status

Available for all registered data-backed widgets.

## Implemented

- Quick capture into Inbox.
- Today, upcoming and task-overview widgets.
- Goal progress, journal, active projects and active project timer.
- Wellness rhythm (seven-day completion) and recent activity (derived from goals, journal, projects, kitchen, inventory, wellness and completed tasks).
- Upcoming events, daily routines, today's meal plan and ingredient stock alerts.
- Enable/disable, order and half/full width persisted in config; responsive two-column layout.

## Data

- Registry metadata: `pcc_core::modules`.
- Widget placement: `AppConfig.dashboard`.
- Caches: `TaskSummary`, `GoalState`, `CalendarState`, `JournalState`, `ProjectState`, `WellnessState`, `KitchenState`.

## UI and code

- `crates/app/src/views/home.rs`
- `crates/app/src/state.rs`
- `crates/core/src/modules.rs`

## Remaining / known gaps

- Recent activity and Wellness rhythm are derived from existing records; no extra activity table is stored.

## Tests

- Core registry/config tests cover ids, defaults, upgrade behavior and unavailable widgets.
- Module caches are covered by their service/storage tests.
- Home was visually smoke-checked, but there is no UI automation framework.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
