# ADR 0024 — Provider-safe AI tool names and preflight validation

- Status: Accepted
- Date: 2026-12-23

## Context

DeepSeek rejected the first tool-enabled request with HTTP 400 because tool names such as `tasks_search` contain dots. Its function-name rule (and the OpenAI-compatible rule) is `^[a-zA-Z0-9_-]{1,64}$`. The failure happened before any local tool ran, so task creation via the assistant was unusable.

## Decision

- Rename every tool to a provider-safe name using underscores: `tasks_search`, `goals_list`, `calendar_upcoming`, `projects_list`, `journal_recent`, `inventory_low_stock`, `tasks_create`, `tasks_update` and `tasks_complete`.
- Add `tool_name_is_valid` in `pcc-integrations` and enforce it in `request_body` before sending a request. Invalid names now produce a local validation error instead of a provider round-trip.
- Validate every registered app tool in tests so a future dotted name cannot reach a provider.
- Reuse the same names in the system prompt, tool results, UI and documentation.
- Improve provider error display by extracting `error.message` from JSON responses. The user sees the actionable message instead of the raw JSON envelope.
- Add prompt guidance to call task tools directly on explicit add/change requests and to resolve relative dates against the supplied local date.

## Alternatives considered

- Keep dotted internal names and translate at the HTTP boundary: more mapping state and risk of mismatched tool ids/results.
- Rely only on the provider to reject bad names: causes avoidable 400 errors and poor UX.
- Sanitize names silently at runtime: would make the tool called by the model diverge from the tool result lookup.

## Consequences

- DeepSeek and other OpenAI-compatible APIs accept the tool definitions.
- All tool names are covered by app and integration tests.
- The system prompt, UI and docs use the same underscore names.
- Existing conversations cannot replay old dotted tool calls; they are in memory only and do not persist across app restarts.
