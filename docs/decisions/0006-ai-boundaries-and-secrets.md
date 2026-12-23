# ADR 0006 — Optional AI with explicit tools and no stored secrets

- Status: Accepted; networking/credential mechanics amended by ADR 0012 and 0023, read-only tools by ADR 0020, confirmed task writes by ADR 0021, voice ASR by ADR 0022 and full-app data control by ADR 0029. Secret-handling and confirmation policies remain in force.
- Date: 2026-12-23

## Context

An assistant can be useful for search/organisation, but it must not become a second data-access layer, leak personal data, require an API key for ordinary use or make background requests. Provider choices may change and a local model may eventually be preferred.

## Decision

- Provide an optional panel and module page, provider-independent contracts in `pcc-integrations`, and no provider networking in Phase 1.
- Provider metadata covers DeepSeek, OpenAI-compatible endpoints and future local providers.
- AI tools call documented application services and never SQLite directly.
- Classify tools as read-only, requires confirmation or destructive. Enforce permissions inside the tool implementation, not only in the UI.
- Make all provider calls explicit user actions. No automatic or background AI calls.
- Store no API keys in TOML, logs, source or error messages.
- Use the OS credential manager (implemented via `secret-tool`, ADR 0023); if unavailable, use a session-only credential. Never silently fall back to disk storage.
- Send only the minimum context needed for the request.
- Treat external request capability as off until implemented and enabled.

## Alternatives considered

- Provider SDKs directly in UI/domain crates: ties data access and secrets to a vendor and desktop layer.
- A database read tool: convenient but bypasses service validation and safe audit boundaries.
- Automatic background summarisation: saves user effort but violates privacy and predictability.
- Storing keys in config for convenience: rejected as a security anti-pattern.
- Choosing only one provider: unnecessary lock-in before the contracts are exercised.

## Consequences

- Ordinary functionality is unaffected by AI availability.
- The provider and tool surface is ready for Phase 6 without claiming it works now.
- Future implementation must design credential UI, consent, provider errors and tool audit behaviour.
- AI-dependent features must degrade gracefully and never be required for task/journal/project data.
