# Settings

## Purpose

A truthful, transparent settings surface for appearance, navigation, dashboard layout, AI preferences, startup, backups and integrity, explicit updates, shortcuts and about. Settings changes should be safe and persistent, never silently destroy malformed configuration and never expose secrets.

## Status

Available. Settings UI and persistence are implemented. AI provider networking is not. One-click backup restore and custom shortcut editing are not implemented and are labelled as gaps. The Updates card is implemented; the repository has no published release yet, so it accurately reports that no release is available.

## Features

- Appearance:
  - dark/light theme;
  - five accent choices;
  - comfortable/compact density;
  - auto-save note;
  - window geometry note.
- Navigation:
  - module visibility checkboxes (Home and Settings locked visible);
  - up/down ordering;
  - status/phase labels.
- Dashboard:
  - available widget enable/disable;
  - half/full width toggle;
  - reorder;
  - planned widgets visible in the list but disabled;
  - phase descriptions.
- AI Assistant:
  - provider choice (DeepSeek/OpenAI-compatible/local);
  - endpoint and model;
  - external-request checkbox disabled for this phase;
  - explicit statement that no connection/key storage exists.
- Startup:
  - opt-in launch-at-login;
  - actual status inspection, unmanaged-file protection;
  - installed builds use and refresh the stable version-independent launcher;
  - service error/mismatch display;
  - Hyprland copyable snippet, no config editing.
- Data and backups:
  - copyable config/database/backup/attachment paths;
  - automatic backup toggle and interval;
  - manual backup button with progress;
  - last backup metadata;
  - integrity check with last result;
  - clear note that automated restore is pending.
- Updates:
  - current version and installation root;
  - retained previous version/recovery copy;
  - release source link derived from the actual Cargo repository;
  - explicit **Check for updates** action (no startup check);
  - release version, date, notes, asset and checksum availability;
  - explicit download into the app data cache with SHA-256 verification;
  - confirmation before installation, with atomic switch/retained previous version/restart;
  - confirmed **Restore** action when a previous version exists;
  - development/source-build protection and clear no-release/network failure states.
- Keyboard shortcuts list (fixed in this milestone).
- About: version, config schema, SQLite schema, local-first statement.
- Configuration error/save-failure persistent warnings.
- Debounced atomic save; on-exit flush; unknown IDs preserved.
- Malformed/newer config protection.

## Data models

- `AppConfig` and nested config structs (see [DATA_MODEL.md](../../DATA_MODEL.md)).
- `ConfigStore` atomic TOML persistence.
- `AutostartStatus` and service state.
- Background `BackupJob`, `IntegrityJob`, `BackupFileInfo`, last integrity result in `PccApp`.
- Session-only `UpdateState` (phase, release, downloaded package, progress, error, retained previous version) and `UpdateJob`; no update settings are persisted in config.
- `InstallLayout` from `pcc-updates` identifies an installed release; source builds have no layout.
- No dedicated settings DB table.

## Database tables

No settings tables. The data section invokes backup/integrity through storage services, not raw SQL from the UI.

## Interfaces

- `PccApp::settings_view` and `settings_*` methods in `views/settings/`.
- `ConfigStore::load/save` in `pcc-core`.
- `PccApp::start_backup_manual`, `start_integrity_check`, `set_startup_enabled`.
- `PccApp::start_update_check`, `start_update_download`, `start_update_install`, `start_update_rollback`, `poll_update_job` in `update.rs`.
- `GitHubReleaseSource`, `InstallLayout`, `install_package`, `rollback_to_previous` in `pcc-updates`.
- `AutostartService` in `pcc-integrations`.
- `Database::backup_to`, `integrity_check` in `pcc-storage`.

## Dependencies

- `pcc-core` configuration and registry.
- `pcc-integrations` startup and AI contracts.
- `pcc-storage` backup/integrity via application services.
- `pcc-updates` release checks, verified download, safe package install and rollback.
- eframe/egui, chrono and semver for UI, displays and version labels.

## Tests

- Config round-trip, malformed-file protection, newer-schema rejection.
- Config defaults/normalization, unknown-id preservation, essential visibility, planned-widget disable.
- Autostart enable/disable, unmanaged-file protection, relative-path rejection, Hyprland snippet.
- Backup naming, discovery, interval behavior, file/memory backup and integrity checks.
- Manual UI smoke test of Settings including lower sections, installed Updates card and real no-release check, and AI panel footer.
- Update unit/integration tests in `pcc-updates`: release parsing, checksum mismatch, unsafe archive paths, install, previous retention and rollback; app restart-helper test.
- No dedicated UI automation tests.

## Extension instructions

- Add new settings to `AppConfig` with serde defaults and normalization.
- Decide whether state belongs in TOML (app preferences) or eframe RON (window/egui). Keep secrets out.
- Add UI with clear labels, help text, and failure handling.
- For destructive settings, require explicit confirmation and safety backups.
- Avoid adding a large settings form with no persistence; every control must have an effect.
- Update docs and tests whenever a setting affects behavior or migration.

## Known gaps

- Automated backup restore.
- Custom keyboard-shortcut editing.
- No published GitHub release, so no live update can be offered yet; installing from a real release is not exercised end-to-end.
- No signed releases; SHA256SUMS is same-origin integrity verification.
- No "reset to defaults" flow; deleting the config or fixing a malformed file is currently manual.
- No settings search (the list is manageable today).
- No multi-profile support.
