# ADR 0023 — OS-keyring credential persistence

- Status: Accepted
- Date: 2026-12-23

## Context

The assistant previously kept API keys only in memory, so users had to paste the key again after every restart. The user asked for the key to persist. Storing it in `config.toml`, the SQLite database or a local plaintext file would violate the project's secret-handling rules.

## Decision

- Persist provider keys in the OS Secret Service through the system `secret-tool` command (libsecret), using the service `personal-command-center` and a provider attribute. The secret is passed on stdin, never in command arguments.
- Wrap the keyring with a memory cache. Load a key once per provider on demand; cache misses and failures so the UI thread cannot repeatedly block on a locked keyring.
- Keep `SessionCredentialStore` as the in-memory fallback. If saving or loading through the keyring fails, use the key for the current run, preserve a clear error, and do not silently write a plaintext copy.
- Keep the API key out of `config.toml`, logs, error messages and SQLite. The UI uses the label **Save key** and a **Forget** action that removes both the cache and the keyring entry.
- Leave the endpoint as a URL. The existing move-to-keyring action moves a legacy key-like endpoint value into the keyring, then resets the endpoint.
- Use an injected vault in tests (in-memory) rather than writing test secrets into the real keyring. The manual smoke check stores and clears a throwaway `pcc-credential-test` entry.

## Alternatives considered

- Store the key in TOML or SQLite: rejected; plaintext secrets would be readable by any process with file access.
- Add a full Rust keyring/Secret Service dependency: deferred; `secret-tool` is already the desktop's standard CLI and keeps the dependency graph small. A future change can replace the adapter behind `AiCredentialStore`.
- Encrypt the key in config with a locally stored key: rejected; it only obfuscates the secret.
- Keep session-only behavior: rejected by the user's explicit request.

## Consequences

- Keys survive app restarts when the OS keyring is available and unlocked.
- The app now depends at runtime on `secret-tool` (libsecret-tools) for persistence; the session fallback still works without it.
- A locked or unavailable keyring can fail to load/save. The UI reports this instead of claiming persistence succeeded.
- Audio transcription and chat both use the same saved DeepSeek key when the provider is DeepSeek.
