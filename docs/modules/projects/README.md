# Projects

## Purpose

Projects supports engineering work: electronics projects, KiCad boards, firmware, software and other projects. It must integrate project management, read-only local Git inspection and focused work timing without assuming that commit activity equals time worked.

## Status

**Planned — not implemented.** The page explains scope only. No project records, milestones, repository links, commits or time sessions exist.

## Planned features

- Project creation with descriptions, status, start/target dates, milestones, project tasks, repository URL, local repository path, notes and history.
- Read-only Git inspection of user-selected repositories:
  - recent commits, messages, authors and dates;
  - branch information;
  - changed-file summaries;
  - repository status;
  - commits made during the current day and association with project activity.
- Never commit, push, pull, reset, checkout or modify repository files.
- Optional GitHub API design for later; no required token at setup; never log/expose credentials.
- Focused project timer:
  - start, pause, resume, end;
  - persisted across restarts;
  - prevents accidental multiple active sessions;
  - manual corrections;
  - session notes;
  - association with commits during the session;
  - accumulated working time.
- Session review at end:
  - time spent, new commits, changed files, notes, completed tasks;
  - save a work summary;
  - optionally link the session to today's journal.
- Dashboard widgets: `active_projects`, `active_timer`.

## Proposed data models (not yet implemented)

- Project: id, name, description, status, start/target dates, repository URL/path, notes, timestamps.
- Milestone: project id, title, target date, completion, notes.
- Project-task links to the existing task aggregate; do not duplicate task data.
- Work session: project id, start/end UTC, pause intervals, state, notes, manual adjustments, optional journal link.
- Commit association: commit id/hash, repository, project/session, authored timestamp, summary/author (stored or queried); treat as read-only observed metadata.
- A unique partial index should enforce at most one active session globally (or per project if explicitly designed; prefer global to prevent accidents).

## Database tables

**None yet.** A future migration must be designed around a durable timer state machine and unique active-session invariant.

## Interfaces

**None yet.** Planned boundaries:

- Project service (CRUD, milestones, task relationships).
- Git inspection adapter that runs off the UI thread and returns read errors/empty states.
- Timer service with atomic transitions and restart recovery.
- Session review service; optional journal link through the journal service, not direct file/table access.
- Repository traits must remain independent of egui.

## Dependencies

Planned: `pcc-core`, `pcc-tasks`, chrono; a Git library or a carefully invoked read-only Git process chosen later. Do not add a GitHub SDK until the API integration is approved. Do not introduce cloud sync.

## Tests

None yet. Future tests must cover timer transitions, stale/restart recovery, no duplicate active sessions, Git read-only behavior on fixture repositories, no repository file mutations, and session review summary persistence.

## Extension instructions

1. Design Git operations first as read-only and test against a temporary fixture repository, not the user's repositories.
2. Never let UI or AI directly manipulate Git state. No automatic commit/push/pull/reset/checkout.
3. Implement the timer state machine transactionally; never infer work time solely from commits.
4. Store only minimal observed commit metadata if persistence is needed; avoid copying repository content.
5. Link sessions to journal entries only through the existing journal interface.
6. Keep GitHub integration optional and behind explicit configuration.
