# Journal

## Purpose

Daily Markdown journal with local autosave, prompts, tags, links and export.

## Status

Available; optional Obsidian vault write/open included.

## Implemented

- One Markdown entry per local date with title/body/tags and stable id.
- Editor/preview, debounced autosave, save on date navigation and exit flush.
- Tags, search, previous/today/next navigation.
- Structured links to tasks, goals and projects.
- Configurable prompts in Settings; insert-prompt actions.
- Markdown export to the data directory.
- Optional Obsidian write/open: an absolute vault path and relative subfolder are configured in Settings; the current entry is written as a dated Markdown note and opened via Obsidian URI, never overwriting an existing file.
- Home journal widget.

## Data

- `journal_entries`, `journal_entry_tags`, `journal_entry_links`; links reuse task/goal/project ids.

## UI and code

- `crates/life/src/journal.rs`
- `crates/storage/src/sqlite_journal_repository.rs`
- `crates/app/src/views/journal.rs`, `journal_actions.rs`

## Remaining / known gaps

- Optional richer Markdown inline rendering (the preview handles block structure).

## Tests

- Journal domain Markdown/validation tests plus Obsidian path/URI safety tests.
- Storage tests for daily uniqueness, tag/links replacement, search, export rendering and deletion.
- Manual UI smoke verified typing, autosave, preview and Home widget.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
