# Projects

## Purpose

Local engineering-project records, milestones, focused work sessions and read-only local Git awareness.

## Status

Available for local Git scope; no GitHub remote API.

## Implemented

- Project records, status, dates, repository path, notes and milestones.
- Task-project primary link from the task editor.
- One active timer globally, pause/resume segments, persisted paused state, session history, total tracked time and Home active-timer widget.
- Completed projects get a frozen **wrap-up**: total tracked time, session count, active days, average/longest session, first/last worked, milestones, linked-task completion and a closing note. Completing stops the project timer and clears its paused timer; reopening keeps the old snapshot and re-completing replaces it.
- Completed-session correction modal (local start/end/note).
- Background read-only Git inspection of branch, HEAD, working-tree changes, ahead/behind and recent commits.
- Root-only, no-redirect/no-fetch Git policy with fsmonitor and optional locks disabled.

## Data

- `projects`, `project_milestones`, `project_sessions`, `project_tasks`, `project_wrapups`.

## UI and code

- `crates/life/src/projects.rs`
- `crates/storage/src/sqlite_project_repository.rs`
- `crates/integrations/src/git.rs`
- `crates/app/src/views/projects.rs`, `project_actions.rs`, `project_editor.rs`, `project_wrapup.rs`

## Remaining / known gaps

- Commit/session correlation, activity feed and GitHub API.
- Project milestone/session calendar projection.
- Wrap-up history across multiple completion/reopen cycles; one current snapshot is stored per project. Reassigning linked tasks after completion does not update the frozen task stats.

## Tests

- Project service storage tests for milestones, status completion time, task links, single active timer, pause/resume segments, session correction, session history and cleanup.
- Wrap-up service test: auto-stop, frozen totals, active days, task/milestone stats, note edit, later-edit immutability and delete cascade.
- AI test: completing a project captures the wrap-up and exposes it through `app_read`; the full export test includes `projects.wrapups`.
- Git tests use a disposable repo and verify branch/HEAD/clean/dirty inspection without modifying files.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
