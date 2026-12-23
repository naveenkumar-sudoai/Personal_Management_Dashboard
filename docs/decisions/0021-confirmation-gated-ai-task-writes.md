# ADR 0021 — Confirmation-gated AI task write tools

- Status: Accepted; tool names amended by ADR 0024 and full-app write/delete scope by ADR 0029. Preview-and-approve remains the gate.
- Date: 2026-12-23

## Context

Read-only AI tools made the assistant useful for inspection, but the user also wants to add and adjust tasks without typing. Direct write tools would create a risk of unwanted changes, while a purely textual proposal would not actually update the task system. The existing tool-call protocol can carry structured write operations, but it has no built-in human confirmation step.

## Decision

- Add `tasks_create`, `tasks_update` and `tasks_complete` as `RequiresConfirmation` tools. No delete or destructive tools are added.
- Validate write arguments and build a task draft/plan without mutating the database. A `tasks_search` result now includes the task id so update/complete can reference an existing task.
- Return a human-readable preview to the UI. The AI panel shows the pending proposal(s) and requires an explicit **Apply changes** action; **Cancel** sends a denial result back to the provider.
- Execute approved plans through `TaskService`, inside the normal application transaction and validation path. No SQL is issued by AI tools.
- Keep pending proposals in memory only and keep the tool-round cap. A user cannot send a new message while a proposal is awaiting a decision.
- Every write result is returned to the model as a tool message. A user denial is sent as a denied tool result so the conversation can continue honestly.

## Alternatives considered

- Execute write calls immediately: rejected because the model could change records without a human check.
- Let the model only describe changes in text: rejected because the user asked for actual task creation.
- Add delete immediately: rejected; deletion needs a stricter confirmation and a later pass.

## Consequences

- A voice or typed request can now create, update or complete tasks after the user reviews the exact proposed changes.
- The write surface is deliberately narrow (tasks only). Goals, calendar, journal and inventory mutations remain out of scope for this pass.
- The Web/HTTP provider sees only proposals and results; local writes happen only after the UI decision.
- Tests cover validation, previews, approval execution and the no-write-before-approval rule; the live provider round-trip still needs a real key.
