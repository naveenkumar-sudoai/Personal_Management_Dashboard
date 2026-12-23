# AI Assistant

## Purpose

Optional explicit AI chat. Ordinary app functionality never depends on a provider or key.

## Status

Partial. DeepSeek/OpenAI-compatible chat and read-only local tools are available; write/delete tools and OS keyring integration are not.

## Implemented

- Provider contracts and metadata.
- Explicit Send-only HTTP chat with no redirects and no background requests.
- Session-only API key store; endpoint validation and a safe move-key-from-endpoint action.
- Chat panel with visible conversation, busy/error states and current-module context.

## Data

- No AI chat transcript storage.
- Config stores provider/endpoint/model only; endpoint must be a URL.
- Keys live in memory for the session.

## UI and code

- `crates/integrations/src/ai.rs`, `ai_http.rs`
- `crates/app/src/views/ai_panel.rs`, `views/assistant.rs`, `ai_actions.rs`

## Remaining / known gaps

- Write/delete tools with permission classes, data minimisation and confirmations.
- OS credential-manager adapter.
- Streaming, persisted chat history and local model serving.
- Tool calls are executed only for the read-only allow-list; provider calls still require explicit Send.

## Tests

- Provider metadata, endpoint validation, session credential store, chat URL and tool wire-format tests.
- App tests verify read-only tool descriptors and data minimisation (for example task notes are not returned).
- A localhost HTTP test verifies bearer auth, request shape and response parsing.
- The UI is not end-to-end tested against a real provider/key.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
