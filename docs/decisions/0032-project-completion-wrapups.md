# ADR 0032 — Frozen project completion wrap-ups

- Status: Accepted
- Date: 2026-12-23

## Context

The project timer already stored sessions and showed a live total, but marking a project Completed only changed its status. The user asked for a proper "wrap up" when a project finishes: all statistics in one place, not a live number that keeps moving after the fact. A running timer could also remain active after completion, and a project completed before this feature had no report at all.

## Decision

- Add a `project_wrapups` table (migration 15), keyed by project, holding a snapshot of the project name, start/target dates, completion time, session count, total tracked seconds, active days, first/last session, longest session, milestone stats and linked-task completion stats, plus a closing note.
- `ProjectService` captures the snapshot when any status path transitions a project to `Completed` (status change, project update/create). Before capture it stops that project's running timer through the normal session-stop path and clears its paused timer. The wrap-up is one row per project; reopening keeps the old snapshot, and a later re-completion replaces it.
- The snapshot is immutable to later session/task/milestone edits; only the closing note is editable. `ensure_wrapup` captures a snapshot lazily for projects completed before migration 15 on first view.
- The UI opens a wrap-up modal on completion and shows a Wrap-up card on the project detail with a View action. The note is editable in the modal and a text summary can be copied.
- The full export includes `projects.wrapups`; AI `app_read` exposes `project_wrapups`, and `projects.set_status` completion + `projects.wrapup.note` are available through the confirmation-gated control surface.
- The wrap-up stores stats rather than the full session/milestone lists; the existing sessions, tasks and milestones remain the detail records and are still exported separately.

## Consequences

- Completing a project no longer leaves its timer running; the completed timestamp and frozen totals are consistent.
- Later edits do not rewrite the report. Reopening and re-completing creates a new current snapshot; the previous one is replaced, not versioned.
- Schema version 15. Existing completed projects get a snapshot generated on first project-detail load; its timing is "now", not the historical completion date's original stats.
- Task completion at capture is the stored state; later task changes are visible in the task records but not in the frozen snapshot.
- The full export and AI read now include wrap-up notes; no API key or secret is involved.

## Alternatives considered

- Compute totals live in the UI: rejected because the user asked for a wrap-up that stays true after completion.
- Store a JSON-only blob: rejected in favor of explicit columns so SQL, exports and future reporting can query the stats.
- Version every wrap-up per completion event: deferred; one current snapshot per project is enough for the requested close-out, and a history table can be added later.
- Auto-complete the project when all tasks/milestones finish: rejected because project completion is a deliberate user decision.
