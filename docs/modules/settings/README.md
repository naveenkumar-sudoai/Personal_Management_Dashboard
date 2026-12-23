# Settings

## Purpose

Application preferences and operational controls.

## Status

Available; several refinements remain gaps.

## Implemented

- Appearance, sound effects (on/off, volume and eight previews), navigation visibility/order and Home widget layout.
- Journal prompt editing.
- AI provider/endpoint/model, OS-keyring key controls and endpoint-secret warning.
- Startup autostart opt-in, backup creation, backup list and confirmed restore, integrity check, update check/download/install/rollback, configurable global shortcuts and about.

## Data

- `AppConfig` / `config.toml` (schema 6).
- Backups, update cache and synthesized sound cache under the data directory.
- `[sounds]` stores only `enabled` and `volume`; sound WAVs are generated locally and can be deleted.

## UI and code

- `crates/app/src/views/settings/`
- `crates/core/src/config.rs`
- `crates/app/src/background.rs`, `update.rs`, `sound.rs`

## Remaining / known gaps

- Sound packs, per-event sound selection and offline notifications are not implemented. Sound playback depends on a local player and audio server.


## Tests

- Config normalization/upgrade/corruption tests; backup/integrity/update tests; Settings was manually smoke-checked for several cards.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
