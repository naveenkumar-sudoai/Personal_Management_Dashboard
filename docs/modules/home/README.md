# Home

## Purpose

Home is the configurable daily overview. It should make the next action obvious without becoming an overcrowded dashboard. On a fresh install it shows Quick capture, Today's tasks, Upcoming tasks and Task overview.

## Status

Available for the four implemented widgets. Planned widgets are registered in the central registry but disabled and store no data. There are no fake sample widgets.

## Features

Implemented:

- Greeting based on local time.
- Customize dashboard shortcut to Settings.
- Quick capture into the default Inbox.
- Today's tasks with checkboxes, overflow-aware "View all", and an overdue review link.
- Upcoming dated tasks with due labels.
- Task overview counters: open, due today, overdue and completed.
- Configurable widget enabled state, order and half/full width.
- Responsive layout: two half cards per row above 820 logical points; single column below.
- Widget order/size persisted in `config.toml`.

Planned widgets (registered, unavailable):

- goal progress;
- journal entry;
- active projects;
- active project timer;
- upcoming events;
- daily routines;
- exercise/meditation;
- meal plan;
- ingredient stock alerts;
- recent activity.

## Data models

Home itself owns no database entities.

- `TaskSummary` is an in-memory cache in `crates/app/src/state.rs` with:
  - lists and categories;
  - tags;
  - `TaskCounts`;
  - today's task snapshot (up to 6);
  - upcoming task snapshot (up to 5);
  - default list id.
- Widget metadata: `DashboardWidgetDefinition` in `pcc-core`.
- User widget placement: `DashboardWidgetPreference { id, enabled, size }` in `AppConfig`.
- `WidgetSize::{Half, Full}`.

The cache refreshes when `data_version` changes. Widgets only render available ids.

## Database tables read

Home does not write SQL. Through `TaskService` it reads:

- `tasks`, `task_lists`, `task_categories`, `task_tags`, `tags`
- aggregates from `TaskCounts` and `TaskFilter` queries.

It does not own schema.

## Interfaces

- `PccApp::home_view` / `render_dashboard_widgets` / widget methods in `crates/app/src/views/home.rs`
- `TaskSummary::load` in `app::state`
- `PccApp::quick_capture`, `set_task_completed`, `open_editor_for`, `go_to_planning`, `open_new_task`
- `DashboardConfig::enabled_available_widgets` in `pcc-core`

## Dependencies

- `pcc-core` for registry and configuration.
- `pcc-tasks` for tasks and filters.
- `pcc-storage` indirectly through the application service.
- eframe/egui for rendering and helpers.
- No new external dependencies.

## Tests

Automated coverage lives in:

- `pcc-core` registry/config tests (defaults, uniqueness, planned widgets disabled, essential visibility).
- `pcc-storage` task filters/counts and completion tests.
- `pcc-app` backup tests are unrelated to Home painting.

There is no headless UI test; a manual smoke run is required after visual changes.

## Extension instructions

To add an available widget:

1. Add/update a `DashboardWidgetDefinition`.
2. Ensure its data is loaded into a cache keyed to a data/version change or a module-specific summary.
3. Implement the branch in `HomeView`'s widget dispatch.
4. Add tests for the underlying data and registry; update Settings descriptions if needed.
5. Update the module README and registry doc.
6. Verify both narrow and wide layouts, plus the saved/restored widget order.
