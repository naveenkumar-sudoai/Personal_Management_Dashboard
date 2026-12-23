# Planning

## Purpose

Tasks, goals, saved views and their filters. Tasks remain one table; daily/weekly/list views are filter combinations.

## Status

Available for tasks, goals, milestones and saved task views.

## Implemented

- Task CRUD, lists, categories, tags, priorities, due dates, notes, subtasks, completion history.
- Recurring tasks with duplicate-safe successor generation.
- Goal and milestone records, task links, weighted progress and filters.
- Saved task views storing base view, search, category, priority and tag.
- Bulk selection with complete/reopen and confirmed delete.
- Shared tag rename/delete/merge from the organizer, with journal-tag preservation.
- Delete confirmations, empty/error states and global task search.

## Data

- `tasks`, `task_lists`, `task_categories`, `task_subtasks`, `tags`, `task_tags`.
- `goals`, `goal_milestones`, `goal_tasks`.
- `saved_task_views`.

## UI and code

- `crates/tasks/src/`
- `crates/life/src/goals.rs`
- `crates/app/src/views/planning/`
- `crates/app/src/task_editor.rs`, `goal_editor.rs`, `organizer.rs`, `saved_view_*.rs`

## Remaining / known gaps

- Task drag ordering.
- Configurable custom daily/weekly view definitions beyond the base-view plus filter model.
- Task monthly recurrence can drift after short months.

## Tests

- Task unit/integration tests cover CRUD, filters, recurrence, lists, categories and counts.
- Goal and saved-view storage integration tests cover links, progress, filters and cascade behavior.
- Shared-tag tests cover task/journal preservation, rename/merge, delete and saved-view cleanup.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
