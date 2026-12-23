# Projects

## Purpose

Local engineering-project records, milestones, focused work sessions and read-only local Git awareness.

## Status

Available for local Git scope; no GitHub remote API.

## Implemented

- Project records, status, dates, repository path, notes and milestones.
- Task-project primary link from the task editor.
- One active timer globally, pause/resume segments, persisted paused state, session history, total tracked time and Home active-timer widget.
- Completed-session correction modal (local start/end/note).
- Background read-only Git inspection of branch, HEAD, working-tree changes, ahead/behind and recent commits.
- Root-only, no-redirect/no-fetch Git policy with fsmonitor and optional locks disabled.

## Data

- `projects`, `project_milestones`, `project_sessions`, `project_tasks`.

## UI and code

- `crates/life/src/projects.rs`
- `crates/storage/src/sqlite_project_repository.rs`
- `crates/integrations/src/git.rs`
- `crates/app/src/views/projects.rs`, `project_actions.rs`, `project_editor.rs`

## Remaining / known gaps

- Commit/session correlation, activity feed and GitHub API.
- Project milestone/session calendar projection.

## Tests

- Project service storage tests for milestones, status completion time, task links, single active timer, pause/resume segments, session correction, session history and cleanup.
- Git tests use a disposable repo and verify branch/HEAD/clean/dirty inspection without modifying files.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
