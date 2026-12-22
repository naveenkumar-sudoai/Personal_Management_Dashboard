# ADR 0004 — One task entity, aggregate writes and recurrence provenance

- Status: Accepted
- Date: 2026-12-23

## Context

Tasks need daily/weekly/custom-list views but should not be artificially limited to those record types. They need tags, categories, subtasks and recurrence. Completing a recurring task and generating the next instance must not leave half-applied data or generate duplicates.

## Decision

- Store every task as one `tasks` row with dates/properties; daily/weekly views are `TaskFilter` combinations, not separate tables.
- Store tags through `tags` + `task_tags` and subtasks in `task_subtasks`; the domain aggregate is loaded and validated by `TaskService`.
- Keep validation, tag normalization, subtask id handling and recurrence rules in `pcc-tasks`, not UI/SQL.
- Use `save_completion(task, successor)` in a single transaction. Completion and successor creation commit together or not at all.
- Give generated successors a fresh UUID and set `recurrence_source_id` to the completing task. A unique partial index and a service lookup prevent duplicate successors for one source.
- When reopening, do not delete a generated successor. When re-completing, reuse the existing successor instead of creating another.
- Advance daily/weekly/monthly due dates from the current occurrence and skip to a date strictly after the completion day.

## Alternatives considered

- Separate daily/weekly tables: rejected because it restricts the data model and duplicates logic.
- Marking recurring tasks with a schedule string only and generating at display time: rejected because the next instance would not exist as a durable record and completions could duplicate.
- Using date-only storage for timestamps: rejected because completion/creation times are event times and need UTC.
- A general ORM: no concrete need; explicit SQL gives control over transactions and constraints.

## Consequences

- Views are flexible and can later support saved filters.
- Aggregate saves and completion have clear transactional boundaries.
- The recurrence source link prevents duplicate instances and provides provenance.
- Subtasks are replaced as part of aggregate saves; stable ids preserve created timestamps.
- Monthly recurrence has no series anchor yet, so month-end series can drift after short months. A future migration can add an anchor date/series identity.
- Deleting a source task sets a successor's source id to null via the database FK; re-creating the series is then impossible from that link, which is acceptable until series management is designed.
