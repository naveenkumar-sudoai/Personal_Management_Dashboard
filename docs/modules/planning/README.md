# Planning

## Purpose

Planning holds tasks, lists, categories, filters and (later) goals and milestones. Tasks are independent of the daily/weekly views; the views are filter combinations over one task table.

## Status

Partial. Task management is implemented and tested. Goals and milestones, saved custom views and a separate Goals interface are not implemented. The Planning page currently says that goals and saved custom filters are planned for the next Planning milestone.

## Features implemented

- Task create/edit/delete with explicit deletion confirmation.
- Single task entity with:
  - title, notes;
  - list, category;
  - low/medium/high/urgent priority;
  - optional due date;
  - daily/weekly/monthly recurrence (with a due date);
  - completion timestamp/history;
  - tags;
  - subtasks.
- Views: All open, Today, This week (Monday–Sunday), Upcoming, Overdue, Completed, and custom lists.
- Optional filters: search, category, priority, tag; SQL limit support.
- Default Inbox list protected from deletion; custom lists support rename/recolor/delete-when-empty.
- Custom categories support create/rename/delete; deleting a category uncategorises its tasks.
- Tag creation through task editing, case-insensitive display deduplication and cleanup of unused tags.
- Subtask add/remove/complete with stable ids and preserved creation timestamps.
- Due-date quick controls and validation.
- Row actions: complete/reopen, edit, delete confirmation.
- Task counts in the view switcher and Home overview.
- Empty states for empty views and filtered results.
- Recurring completion schedules the next occurrence and prevents duplicates.
- Organizer modal for lists/categories with inline delete confirmation.

## Features not implemented

- Goals, milestones, goal progress and goal widgets.
- Linked tasks to goals.
- Saved custom views (the current daily/weekly/custom-list views are fixed filters).
- Tag management/rename/delete as a standalone surface.
- Bulk task operations.
- Task drag-and-drop ordering (ordering is due date/priority/creation).
- Completed-history pagination/archiving.
- A separate Goals interface within Planning.

## Data models

In `pcc-tasks`:

- `Task`, `TaskDraft`, `Subtask`, `SubtaskDraft`.
- `TaskList`, `TaskCategory`.
- `TaskPriority`, `TaskRecurrence`.
- `TaskFilter`, `TaskStatusFilter`, `DueFilter`.
- `TaskCounts`, `CompleteTaskOutcome`.
- Typed ids: `TaskId`, `TaskListId`, `TaskCategoryId`, `SubtaskId`.
- Limits and normalization constants in `models`.
- `next_due_date` and `calendar_week_bounds` in `dates.rs`.

## Database tables

Read/written through `TaskRepository`:

- `tasks`
- `task_lists`
- `task_categories`
- `task_subtasks`
- `tags`
- `task_tags`

See [DATA_MODEL.md](../../DATA_MODEL.md) for columns, constraints and indexes.

## Interfaces

Storage port: `TaskRepository` in `crates/tasks/src/repository.rs`.

Service: `TaskService<R>` in `crates/tasks/src/service.rs` with:

- list CRUD: `create_list`, `update_list`, `delete_list`, `lists`, `default_list`;
- category CRUD: `create_category`, `update_category`, `delete_category`, `categories`;
- task operations: `create_task`, `update_task`, `delete_task`, `task`, `tasks`, `set_completed`;
- tag/count helpers: `tags`, `counts`.

Repository atomicity:

- `save_task` saves task fields, tags and subtasks transactionally.
- `save_completion` saves a completion and optional successor in one transaction.
- `find_recurrence_successor` supports duplicate prevention.

UI:

- `crates/app/src/views/planning/mod.rs`
- `task_row.rs`
- `crates/app/src/task_editor.rs`
- `crates/app/src/organizer.rs`
- `crates/app/src/confirm.rs`

## Dependencies

- `pcc-core` for errors, configuration, shared ids via core conventions.
- `chrono` for local dates/week arithmetic.
- `serde`/`uuid` for serializable domain types/ids.
- `rusqlite` only in `pcc-storage`.
- eframe/egui only in the UI crate.
- Existing crates only; no new dependency was needed for tasks.

## Tests

Unit tests in `pcc-tasks`:

- ids round-trip;
- calendar week bounds;
- daily/weekly/monthly recurrence;
- non-recurring behavior;
- tag normalization and rejection;
- duplicate subtask ids;
- color validation.

Integration tests in `pcc-storage/tests/task_workflow.rs`:

- task CRUD, tags, subtasks and history;
- invalid input;
- list/category management and FK integrity;
- all filters and counts;
- recurrence successor generation/idempotence/reopening;
- monthly weekly-reference behavior;
- foreign-key violation handling;
- stable IDs.

Backup/migration integration tests cover database reopen and persistence of tasks. A manual UI smoke test covered creating a task through the editor and global search.

## Extension instructions

### Goals and milestones

- Add new tables and migration(s) rather than reusing task tables.
- Add a goal service with validation and milestone operations.
- Add a goal service with semantic links to tasks (a separate task-goal relationship).
- Add a Planning subsection/tab and its own service, not a task subtype.
- Extend `TaskSummary` or add a goal summary; activate the `goal_progress` widget.
- Add storage integration tests for cascade/restrict behavior and progress consistency.

### Saved task views

- Add a `task_views` table/config structure with filter criteria and name.
- Render views in the Planning switcher.
- Never silently replace a task due date when a view is edited.

### Recurrence refinement

- Add a series anchor date/series id to fix month-end drift.
- Migrate existing generated chains carefully.
- Add tests for Jan 31 → Feb 28 → Mar 31 semantics.
