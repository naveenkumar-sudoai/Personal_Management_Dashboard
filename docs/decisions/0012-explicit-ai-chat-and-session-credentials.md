# ADR 0012 — Explicit AI chat with session-only credentials and no tools

- Status: Accepted; the "no tools" restriction was superseded for read-only tools by ADR 0020 and for confirmed task writes by ADR 0021.
- Date: 2026-12-23

## Context

An optional assistant is only useful if it can reach a provider and be trusted with credentials. The earlier contracts deliberately deferred networking. Adding it must not introduce ambient requests, plaintext key storage, or unpermissioned local-data access.

## Decision

- Implement explicit DeepSeek/OpenAI-compatible chat-completions requests in `pcc-integrations`.
- Trigger requests only from a user’s Send action; never from startup, timers or background automation.
- Keep API keys in memory via `SessionCredentialStore`. Do not write them to TOML, logs, errors or source. OS keyring integration remains future work behind the same trait.
- Treat the configured endpoint as a URL. Reject/mask key-like endpoint values and provide an explicit move-to-session-key action rather than attempting to use the value as an API key silently.
- Do not expose application tools in this build. Requests contain only the visible conversation and current module name. Tool calls in provider responses are not executed.
- Disable redirects and do not follow them with credentials. Cap provider error text; never include the key.
- Leave ordinary functionality fully available without AI or network access.

## Consequences

- Chat is usable with a provider but cannot inspect or mutate user records.
- Provider keys do not survive app restart until a credential-manager adapter exists.
- Tool execution and permission checks remain a separate, testable milestone.
- The provider implementation still satisfies the “explicit request only” privacy boundary.
