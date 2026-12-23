# ADR 0020 — Explicit read-only AI application tools with data minimisation

- Status: Accepted; amended for task writes by ADR 0021, provider-safe names by ADR 0024 and full-app read/write control by ADR 0029. Explicit-request and data-minimisation principles remain.
- Date: 2026-12-23

## Context

The AI chat previously could not inspect local records. A tool layer could make the assistant more useful, but it also creates a route for local data to reach a provider. The application must stay local-first, avoid ambient calls, keep credentials safe and never grant unpermissioned writes or deletes.

## Decision

- Add the OpenAI-compatible tool-call wire shape: tool descriptors with JSON schemas, assistant tool-call messages and tool-result messages. Local provider serving remains unimplemented.
- Expose only six read-only tools through a hard allow-list: `tasks_search`, `goals_list`, `calendar_upcoming`, `projects_list`, `journal_recent` and `inventory_low_stock`.
- Implement tools in `pcc-app` against public services, never SQLite. Return bounded JSON with selected fields. Task notes, subtasks, journal bodies, descriptions and unrelated records are omitted.
- Execute tools only after an explicit Send. Cap the loop at four tool rounds. Append tool calls/results to the in-memory protocol and send them back to the same provider for the current answer.
- Keep write/delete tools absent. Future write tools must add confirmation classes, audit behaviour and tests before being exposed.
- Keep chat transcripts, tool messages and tool results in memory only.

## Alternatives considered

- Preloading all local data into the prompt: violates data minimisation and quickly grows context.
- Giving the model direct database access: bypasses validation and ownership boundaries.
- Adding write tools immediately: increases risk and requires confirmation/preview UX that is not yet built.
- Tool execution in the network worker: the app must validate and route through services on the UI side; keeping the service call in the main process avoids exposing database handles to the integration layer.

## Consequences

- The assistant can answer questions about selected local data, and the user can see which tools are available.
- Local records selected by a tool result are sent to the configured provider; this is part of the explicit Send and is documented.
- No write/delete capability or background monitoring is introduced.
- Tool-loop behaviour is unit-tested at the service/tool level and wire shape at the HTTP layer; a live-provider tool round-trip still needs manual verification with a real key.
