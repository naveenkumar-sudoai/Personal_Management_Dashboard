# ADR 0002 — Local-first SQLite with versioned migrations

- Status: Accepted
- Date: 2026-12-23

## Context

The application must work without an account or network connection, keep personal data under the user's control, support long-term schema evolution and still be portable to future clients/synchronization adapters.

## Decision

- Use **SQLite** as the local source of truth via `rusqlite` 0.44 with bundled SQLite.
- Put the application database under its own XDG data directory, with development overrides `PCC_DATA_DIR`/`PCC_CONFIG_DIR`.
- Enable `PRAGMA foreign_keys = ON`, WAL for file databases, a 5-second busy timeout and `synchronous=NORMAL`.
- Use an append-only `MIGRATIONS` list with `schema_migrations`; each migration is applied in its own transaction.
- Use stable UUIDs for records and UTC timestamps for events; local calendar dates for due dates.
- Use transactions for multi-table writes and never write SQL from UI/AI code.
- Use SQLite's backup API for backups, with staging, integrity verification and no destination overwrite.
- Keep attachments in a separate managed directory.

## Alternatives considered

- JSON/TOML files per record: simpler for tiny data but weak for joins, transactions and growing queries.
- A client/server database: unnecessary local infrastructure and conflicts with local-first/single-user portability.
- Cloud database as source of truth: violates the product's local-first and privacy goals.
- An ORM: adds abstraction and generated schema behavior without solving this project's concrete needs.

## Consequences

- ACID storage, referential integrity, efficient filters and a mature backup format.
- The packaged binary includes SQLite; no system SQLite development package is needed to run.
- The UI must not issue SQL; only repository/service layers touch it.
- Migrations are a long-lived compatibility discipline. Never edit a released migration.
- Restore is distinct from backup and still needs a safe implementation.
- Future sync will need repository/sync adapters; never couple domain logic directly to a hosted database.
- A plain SQLite file is not encrypted; filesystem protection is the current boundary.
