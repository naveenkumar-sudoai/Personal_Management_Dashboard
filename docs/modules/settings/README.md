# Settings

## Purpose

Application preferences and operational controls.

## Status

Available; several refinements remain gaps.

## Implemented

- Appearance, sound effects (on/off, volume and eight previews), navigation visibility/order and Home widget layout.
- Journal prompt editing.
- GitHub backup: repository, branch, schedule, token (OS keyring), Back up now, last success/commit link and last error. The full export plus attachments is committed to a managed `pcc-backup/` folder in the user's own repo.
- AI provider/endpoint/model, OS-keyring key controls and endpoint-secret warning.
- Startup autostart opt-in, backup creation, backup list and confirmed restore, integrity check, update check/download/install/rollback, configurable global shortcuts and about.

## Data

- `AppConfig` / `config.toml` (schema 7).
- Backups, update cache and synthesized sound cache under the data directory.
- GitHub backup token lives in the OS keyring, never in config; `[github_backup]` stores repository, branch, schedule, last success and last commit.
- `[sounds]` stores only `enabled` and `volume`; sound WAVs are generated locally and can be deleted.

## UI and code

- `crates/app/src/views/settings/`
- `crates/core/src/config.rs`
- `crates/app/src/background.rs`, `update.rs`, `sound.rs`

## Remaining / known gaps

- Sound packs, per-event sound selection and offline notifications are not implemented. Sound playback depends on a local player and audio server.
- GitHub backup is not restored automatically and only schedules while PCC is open. Empty repositories are bootstrapped with a README; private repos are strongly recommended because the backup contains personal data.


## Tests

- Config normalization/upgrade/corruption tests; backup/integrity/update tests; Settings was manually smoke-checked for several cards.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
