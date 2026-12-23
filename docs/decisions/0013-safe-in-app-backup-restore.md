# ADR 0013 — Safe in-app backup restore

- Status: Accepted
- Date: 2026-12-23

## Context

Backups were already created with integrity verification, but restoring required closing the app and replacing the database file. A user-facing restore must not silently overwrite data, accept arbitrary/corrupt files, or race the desktop UI. The live `Database` connection is shared through a mutex by all repositories.

## Decision

- Offer backup listing and a confirmed restore from Settings.
- Validate the selected source as a readable SQLite database with `PRAGMA integrity_check` and a supported `schema_migrations` version before touching live data.
- Create a safety backup of the current database through the existing verified backup path before copying.
- Copy source pages through SQLite's backup API into the live connection, apply pending migrations, and verify integrity afterwards. If the final check fails, restore the safety copy and return an error.
- Refuse in-memory databases, the live database path, non-PCC SQLite files, newer-schema backups, and concurrent backup/integrity jobs.
- While the restore worker owns the live connection, render a blocking restore screen, ignore window-close requests, and skip database-backed views. On success invalidate all caches and return to Home.
- Keep the safety backup path in the success/error message and never delete it automatically.

## Alternatives considered

- Replace the database file with the app closed: simple, but not user-accessible and easy to do with the wrong file.
- Swap the file while the app is running: unsafe with an open connection and WAL state.
- Restore through SQL from the UI: duplicating schema logic, slower and harder to validate.
- Silent automatic restore: violates the explicit-action and safety requirements.

## Consequences

- Restore is immediate and does not require a restart, but temporarily blocks the UI because it owns the live SQLite lock.
- A safety backup is always produced before a valid restore copy starts; it remains available for manual recovery even after success.
- Restore requires explicit confirmation showing the source file name.
- Tests cover data replacement, safety-backup contents, invalid-source rejection and integrity after restore.
