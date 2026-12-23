# Settings

## Purpose

Application preferences and operational controls.

## Status

Available; automated backup restore and configurable keyboard shortcuts remain gaps.

## Implemented

- Appearance, navigation visibility/order and Home widget layout.
- Journal prompt editing.
- AI provider/endpoint/model, session key controls and endpoint-secret warning.
- Startup autostart opt-in, backup controls, integrity check, update check/download/install/rollback, shortcuts and about.

## Data

- `AppConfig` / `config.toml` (schema 2).
- Backups and update cache under the data directory.

## UI and code

- `crates/app/src/views/settings/`
- `crates/core/src/config.rs`
- `crates/app/src/background.rs`, `update.rs`

## Remaining / known gaps

- Automated backup restore, keyboard-shortcut editing and OS keyring.

## Tests

- Config normalization/upgrade/corruption tests; backup/integrity/update tests; Settings was manually smoke-checked for several cards.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
