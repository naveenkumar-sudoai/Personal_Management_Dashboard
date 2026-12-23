# ADR 0029 — Full-app AI control through confirmation-gated app actions

- Status: Accepted
- Date: 2026-12-23

## Context

The 0.3.9 assistant could read six selected projections and propose task writes only. When the user asked it to record a diet and supplement schedule, it correctly refused because no kitchen/supplement read or write tool existed. The user's intent is that the assistant should be a first-class operator of every data module, not a task-only helper.

## Decision

- Add a generic full-app control surface:
  - `app_catalog` returns every read resource and write operation with field descriptions and access class.
  - `app_read` reads records from tasks, task lists/categories/tags/saved views, goals/milestones, calendar, journal (including bodies), projects/milestones/timer/sessions, wellness, kitchen/meal plan/supplements/shopping and inventory/maintenance. It returns ids required for follow-up actions.
  - `app_apply` accepts a batch of validated operations. Every operation is shown as a preview and requires the user to press **Apply changes**. Deletes are marked as destructive and trigger a warning in the confirmation card.
- Parse and apply updates as field patches over the current record where possible, so the model can change one field without wiping unspecified fields.
- Use the same domain services and validation as the native UI. The AI layer never executes SQL.
- Cover deletes through `app_apply` rather than auto-run tools. The tool itself is `RequiresConfirmation`; each proposed operation carries a destructive flag for the preview.
- Keep system operations outside this layer: appearance/navigation settings, module visibility, backups/restores, update installation and API-key management remain manual, explicit user actions.
- Journal bodies and task notes are now available to the assistant when the user explicitly asks it to inspect them. Tool results remain part of the explicit chat request only.
- Increase the bounded tool loop from four to twelve rounds to allow catalog → read → apply workflows.
- Keep the original `tasks_search` / `tasks_create` / `tasks_update` / `tasks_complete` tools as backward-compatible shortcuts.

## Alternatives considered

- Adding dozens of separate tool functions per module: rejected as unwieldy and more likely to drift from the service surface.
- Direct SQLite access from the AI layer: rejected; all writes must pass domain validation and transactions.
- Never enabling deletes: rejected by the user's explicit request for full control; confirmation and a visible destructive marker preserve a safety gate.
- Letting the AI manage backups, updates, API keys and app settings: deferred; those are system operations with different risk and audit requirements.

## Consequences

- The assistant can now create, update, complete, log, link and delete records across every user-data module, subject to the user's approval of the preview.
- The tool catalog is larger, so the model is instructed to call `app_catalog` before multi-step work.
- Deletes are possible for the first time through AI, but only inside an explicit preview and with a destructive warning.
- Full journal bodies and task notes can be sent to the configured provider during an explicit chat request. The UI now documents this.
- The data model and schema are unchanged. Future AI coverage of settings, updates, backups or credentials must be designed separately with their own confirmation and audit model.
