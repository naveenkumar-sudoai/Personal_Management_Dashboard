# Calendar

## Purpose

Independent local calendar for events and task due dates. It does not depend on external services.

## Status

Available for the in-app scope. Events, recurrence, month/week/day views, task due dates and in-app reminders are available; external sync is not.

## Implemented

- Event CRUD with title, notes, location, date, optional times, recurrence and recurrence end date.
- Daily/weekly/monthly recurrence expansion with deterministic month-end clamping.
- Month, week and day views with previous/today/next navigation.
- Open task due dates displayed in the grid and agendas; editing applies to the recurrence series.
- Upcoming-events Home widget.
- Optional timed-event reminders with bounded lead times and in-app toast notifications.

## Data

- `calendar_events`.
- Task due dates are projected from tasks, not copied into calendar rows.

## UI and code

- `crates/life/src/calendar.rs`
- `crates/storage/src/sqlite_calendar_repository.rs`
- `crates/app/src/views/calendar.rs`, `calendar_actions.rs`, `calendar_editor.rs`

## Remaining / known gaps

- OS notifications, per-occurrence exceptions, timezone-aware events, external sync and calendar preferences.

## Tests

- Domain tests for recurrence bounds, month-end clamping and reminder timing/validation.
- Storage tests for event CRUD, recurrence expansion, reminder persistence and time validation.
- Manual UI smoke verified event creation and task due markers.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
