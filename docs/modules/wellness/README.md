# Wellness

## Purpose

Custom personal routines with daily or weekday schedules and completion history. No fixed exercise programme.

## Status

Available for routine/check-in scope.

## Implemented

- Daily and selected-weekday routines with notes and archive/restore.
- One completion mark per routine/date and completion history.
- Daily routines Home widget with today checkboxes.
- Wellness rhythm Home widget showing the last seven days of completion for due routines.

## Data

- `routines`, `wellness_logs`.

## UI and code

- `crates/life/src/wellness.rs`
- `crates/storage/src/sqlite_wellness_repository.rs`
- `crates/app/src/views/wellness.rs`, `wellness_actions.rs`, `routine_editor.rs`

## Remaining / known gaps

- Structured exercise sets/reps/duration and separate exercise/meditation history.
- Seven-day completion is shown; structured exercise sets/reps/duration are still not modeled.
- Completion notes are stored by the service but the current UI does not expose a note-entry field.

## Tests

- Schedule validation and due-date domain tests.
- Storage tests for completion, toggle-off, archiving, filtering and cascade.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
