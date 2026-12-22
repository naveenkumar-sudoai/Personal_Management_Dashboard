# ADR 0005 — Background workers with standard threads and staged backups

- Status: Accepted
- Date: 2026-12-23

## Context

Backup and integrity checks are file/database operations that must not freeze the UI. The current feature set has only two short local background tasks. Adding Tokio or a large async stack for this milestone would increase dependencies and complexity without a demonstrated need.

## Decision

- Use `std::thread::Builder` plus `std::sync::mpsc` for background backup and integrity checks.
- Request repaints through the egui context; poll channels on the UI thread.
- Keep join handles and join workers on completion or application exit.
- For file-backed databases, open a separate read connection for backup source and integrity checks. Do not hold the UI connection for the whole operation.
- Backups:
  1. refuse to overwrite an existing destination;
  2. write to a `.partial` file;
  3. close the destination;
  4. verify with `PRAGMA integrity_check`;
  5. publish by rename only after verification.
- Automatic startup backup only when enabled and the newest backup is older than the interval.
- Use UTC in backup file names; display local times.
- Restore is intentionally not implemented in this ADR/phase.

## Alternatives considered

- Synchronous backup: simpler, but violates the no-freeze requirement and is risky for larger databases.
- Tokio worker runtime: more machinery and network-oriented dependencies than current work needs. Revisit when provider/Git network operations require it.
- In-place or direct file copy of a WAL database: can miss WAL content and is less safe than SQLite's backup API.
- Automatic retention deletion: rejected for now to avoid deleting user backups without explicit policy/confirmation.

## Consequences

- The UI stays responsive while operations run.
- Backup files are portable SQLite databases with verified contents.
- A failed operation leaves the previous backups intact.
- There is still a manual-restore gap; restore needs careful pre-backup/restart semantics.
- Workers are deliberately simple; no cancellation/retention UI exists yet.
- Future long network/Git jobs may justify a different scheduler, but that is a new decision.

## Update — explicit update workers

The V1 distribution/update work added user-triggered update checks, downloads
and installations. They use the same thread + `mpsc` + repaint pattern described
above and do not introduce Tokio. They are not ambient network work: each starts
only from an explicit user action. No automatic update checks or background AI
requests were added. See [ADR 0010](0010-distribution-and-in-app-updates.md).
