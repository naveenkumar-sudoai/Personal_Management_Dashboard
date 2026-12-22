# AI Assistant

## Purpose

An optional assistant that can eventually search and organise personal records through explicit application tools. The project must remain fully usable without a provider, API key or network connection.

## Status

**Partial — shell and contracts only.** Implemented:

- collapsible AI panel reachable from every module;
- dedicated AI module page;
- provider choice/preferences UI;
- safety/status messaging;
- provider-independent contracts, tool permission contracts and credential-store abstraction in `pcc-integrations`.

Not implemented:

- any HTTP/DeepSeek/OpenAI-compatible/local provider adapter;
- API key input, OS credential-manager adapter or session-only credential UI;
- actual AI conversation;
- tool implementations and confirmation flow;
- any networking.

## Features

- Provider metadata for DeepSeek, OpenAI-compatible endpoints and future local providers.
- Explicit provider/endpoint/model preferences in TOML.
- `external_requests_enabled` is forced false in this milestone.
- AI panel shows context and safety boundaries and can be toggled with `Ctrl+J`.
- The AI module page shows provider status, safety contract and planned tools.
- Tool access classes: read-only, requires confirmation, destructive.
- No automatic or background AI calls.
- No API secrets in configuration.

## Data models

Configuration only (`AppConfig.ai`):

- panel open/closed;
- provider id;
- endpoint;
- model;
- reserved external-request flag (forced false).

Contracts in `pcc-integrations/src/ai.rs`:

- `AiProviderKind`, `AiProviderDescriptor`, `CredentialRequirement`;
- `AiCompletionRequest`, `AiCompletionResponse`, `AiMessage`, `AiRole`, `AiToolCall`;
- `AiProvider`;
- `AiCredentialStore`;
- `AiToolDescriptor`, `AiToolAccess`, `AiToolResult`, `AiTool`.

Planned tool implementations will call task/goal/kitchen journal/project/inventory application services. They must not query SQLite.

## Database tables

No AI-specific database tables. Future conversation history, tool audit records or provider metadata would need a migration and privacy review. Do not store API keys in SQLite.

## Interfaces

- `PccApp::toggle_ai_panel`, `show_ai_panel`, `assistant_view`
- `AppConfig.ai`
- `pcc_integrations::ai` contracts
- `AiCredentialStore` for a future credential-manager adapter

The application layer must supply tool implementations and confirmation UI. The UI toggle only controls panel visibility; it does not trigger network activity.

## Dependencies

- `pcc-core` for errors/config.
- `pcc-integrations` for AI contracts.
- eframe/egui for UI and panel rendering.
- No AI HTTP/client SDK, keyring, or Tokio dependency in this module. The separate in-app updater has its own HTTP dependency and does not connect to an AI provider.

## Tests

- Provider ids are unique and resolvable.
- Local provider requires no credential.
- Network providers are disabled in Phase 1.
- `provider_not_implemented` returns a clear error.
- Config normalization forces `external_requests_enabled=false` (core config tests).
- Autostart tests are unrelated but use injected directories; no real config is touched.

## Extension instructions (Phase 6)

1. Choose and implement HTTP provider(s) behind `AiProvider`; do not make calls from UI directly.
2. Add an OS credential-manager implementation of `AiCredentialStore`; fallback to session-only memory if unavailable. Never persist plaintext.
3. Add an explicit user-triggered request flow with a clear external-data notice and minimal context.
4. Implement tools that call public application services and enforce permissions inside each tool.
5. Add confirmation UI for writes and explicit confirmation for deletes; never silently overwrite personal records.
6. Add tests for access classification, confirmations, data minimisation and provider errors.
7. Do not add background calls, telemetry or automatic API requests.
8. Keep ordinary functionality fully usable when no provider is configured.
