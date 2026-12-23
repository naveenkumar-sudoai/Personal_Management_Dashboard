# AI Assistant

## Purpose

Optional explicit AI chat. Ordinary app functionality never depends on a provider or key.

## Status

Partial. DeepSeek/OpenAI-compatible chat, OS-keyring credentials, read-only local tools, confirmation-gated task writes and DeepSeek ASR voice are available; delete tools are not.

## Implemented

- Provider contracts and metadata.
- Explicit Send-only HTTP chat with no redirects and no background requests.
- OS-keyring API key store with session fallback; endpoint validation and a safe move-key-from-endpoint action.
- Chat panel with visible conversation, busy/error states and current-module context.

## Data

- No AI chat transcript storage.
- Config stores provider/endpoint/model only; endpoint must be a URL.
- Keys persist in the OS keyring and are cached in memory; if the keyring is unavailable they live for the session only.

## UI and code

- `crates/integrations/src/ai.rs`, `ai_http.rs`
- `crates/app/src/views/ai_panel.rs`, `views/assistant.rs`, `ai_actions.rs`

## Remaining / known gaps

- Delete/destructive tools with permission classes and confirmations. Voice currently requires the DeepSeek provider.
- Streaming, persisted chat history and local model serving.
- Read tools execute within explicit Send or Enter; task writes require explicit approval. Voice upload/transcription/auto-send starts only after explicit Stop.

## Tests

- Provider metadata, endpoint validation, OS-keyring/session credential store, chat URL and tool wire-format tests.
- App tests verify read-only tool descriptors and data minimisation (for example task notes are not returned).
- A localhost HTTP test verifies bearer auth, request shape and response parsing.
- The UI is not end-to-end tested against a real provider/key.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
