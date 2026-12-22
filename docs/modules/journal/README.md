# Journal

## Purpose

A clean personal Markdown journal with daily entries, date navigation, custom prompts, search, tags, project links, activity references and optional export/Obsidian linking. The journal should remain personal and local; existing Obsidian vaults are never modified without explicit configuration.

## Status

**Planned — not implemented.** No journal files, tables, editor or prompts exist. The module page is informational.

## Planned features

- Daily entries with date-based navigation.
- Markdown editing and preview.
- Autosave with safe error handling.
- Search and tags.
- Project-linked and activity-linked entries.
- Previous-entry navigation.
- Customisable end-of-day prompts, defaulting to:
  1. What did I accomplish?
  2. What did I learn?
  3. What problems did I encounter?
  4. What should I do tomorrow?
  5. Additional personal notes.
- Export to Markdown files.
- Optional Obsidian link/open, without modifying an existing vault unless explicitly configured.
- Journal dashboard widget `journal_entry`.
- Project session linking from Projects.

## Storage decision still required

The project brief calls for Markdown-based journaling and Markdown export. The storage strategy must be chosen and documented before implementation. Two viable directions:

1. **Markdown files as source of truth** in a managed journal directory, with SQLite metadata/index for search, tags and links. This fits Obsidian-friendly portability but requires atomic file writes, index rebuild/recovery and careful consistency between file and metadata.
2. **Markdown content in SQLite** with Markdown export to files. This simplifies transactions/search but makes the user's journal less directly file-portable.

Whichever is selected, document it in an ADR and tests. Do not mix a fragile bidirectional sync between DB and arbitrary Obsidian files for V1. The safest optional Obsidian behaviour is "open file" or an explicit configured managed export, not silently rewriting a vault.

## Proposed data models (not yet implemented)

- Journal entry keyed by local date and id; Markdown content; created/updated UTC timestamps.
- Entry tags and custom prompt definitions/responses.
- Project/activity links (references by stable ids, not duplicated data).
- Optional journal settings: prompt list, export directory, Obsidian bridge mode.
- Autosave journal/draft state with explicit error and recovery messages.

## Database tables

**None yet.** The future schema depends on the storage decision above.

## Interfaces

**None yet.** Planned:

- Journal service: read/save by date, autosave/versioning, tags, search, prompt configuration, export.
- Project/session link methods through stable ids.
- Markdown rendering/preview component.
- File export without changing unrelated vaults.

## Dependencies

Planned: `pcc-core`, chrono, and a Markdown renderer (not present yet). Avoid adding a browser/WebView Markdown renderer. A Rust-native renderer is preferred.

## Tests

None yet. Future tests must include Markdown round-trip, date navigation around timezones/DST boundaries, autosave failure handling, search/tag behavior, prompt customisation, project links, export path protection and "never modify unrelated vault" behavior.

## Extension instructions

1. Decide and document the storage model before writing the schema.
2. Define how a day boundary is determined and display vs stored timestamps.
3. Build autosave with atomic file/DB operations and visible errors; never silently lose a draft.
4. Add Markdown preview using a native Rust renderer.
5. Support prompt customisation as user data, not hardcoded text only.
6. Use stable project/session ids for links; do not duplicate project data.
7. Treat Obsidian as optional read/open/link and never assume vault ownership.
