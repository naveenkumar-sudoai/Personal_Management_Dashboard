# ADR 0018 — Shared tag management and bulk task operations

- Status: Accepted
- Date: 2026-12-23

## Context

Tags are stored in one `tags` table shared by tasks and journal entries. Tasks only had per-task tag editing, and duplicates/case variants were difficult to clean up. Long task lists also need bulk completion/reopen/delete. Deleting a task must not remove a tag still used by a journal entry.

## Decision

- Keep one shared tag table. `TaskRepository::tags()` returns task-attached tags for filtering; `all_tags()` returns the shared list for management.
- Tag cleanup removes a tag only when no `task_tags` and no `journal_entry_tags` row references it.
- Rename merges into an existing case-insensitive target (deduplicating links) and updates saved-view tag filters. Delete removes tag links and clears saved-view tag filters.
- Tag management lives in the existing organizer, with explicit inline delete confirmation and a shared-usage warning.
- Bulk selection is a Planning mode: selected tasks can be completed, reopened or deleted after a confirmation dialog. Selection is pruned when tasks leave the current filtered view.

## Alternatives considered

- Separate task-only tags: duplicates the shared vocabulary and breaks cross-module consistency.
- Silent string replacement in tasks only: would leave journal tags inconsistent.
- Bulk delete without confirmation: unacceptable for user data.

## Consequences

- Renaming/deleting a tag affects both tasks and journal entries and is explained in the UI.
- The task filter does not display journal-only tags, while the organizer can manage them.
- Bulk operations are explicit and selection is visible before action.
