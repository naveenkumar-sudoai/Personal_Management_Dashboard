# ADR 0019 — Optional Obsidian journal write/open with non-overwrite guarantees

- Status: Accepted
- Date: 2026-12-23

## Context

Some users keep a daily journal in an Obsidian vault. Writing into a vault can be useful, but it is an external file tree the application must not modify silently. Markdown needs to remain portable, and an existing note must not be clobbered.

## Decision

- Add `journal.obsidian_vault` (absolute path) and `journal.obsidian_folder` (relative subfolder, default `PCC Journal`) to config schema 5.
- The journal toolbar exposes an explicit **Obsidian** button. If configured, it saves the current journal, writes `YYYY-MM-DD.md` only when it does not already exist, then opens the note with `obsidian://open?path=…`.
- Refuse relative vault paths, missing/non-directory vaults, and folder components that are absolute or contain `..`.
- Do not create the configured vault itself; create only the relative subfolder inside it.
- Existing files are opened but never overwritten or deleted.
- Do not auto-sync or watch the vault.

## Alternatives considered

- Silent two-way sync: too easy to lose edits and requires conflict policy.
- Overwriting a configured daily-note path: convenient but risks destroying user content.
- A plugin-specific Obsidian integration: unnecessary coupling and a larger security surface.

## Consequences

- The integration is opt-in and explicit.
- Repeated clicks open the existing note rather than overwriting it; users must remove/rename a file if they want a fresh export.
- Vault path validation and URI encoding are unit-tested; actual Obsidian launch depends on the desktop application being installed.
