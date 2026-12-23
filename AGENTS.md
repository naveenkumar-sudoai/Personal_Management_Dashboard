# AGENTS.md — working agreement for coding agents

This file is the operational contract for anyone (human or AI) changing Personal Command Center. Read [docs/AI_CONTEXT.md](docs/AI_CONTEXT.md) next.

## Project intent

Personal Command Center is a long-lived, local-first personal desktop environment. It must remain reliable, maintainable, reasonably fast and pleasant to use as it grows module by module. It is not a generic dashboard, not a Notion clone, and not a web application wrapped in a WebView.

Favor working, tested features over broad but empty interfaces. Never describe a placeholder, contract or settings shell as a completed integration.

## Hard boundaries

1. Treat this repository as the only project write root. Do not edit files outside it.
2. Do not run `sudo`. Do not install system packages. Do not change global Cargo, GNOME, Hyprland, shell, Git, Obsidian, startup or desktop configuration.
3. Use project-local Cargo storage:
   ```bash
   export CARGO_HOME="$PWD/.cargo-home"
   export CARGO_TARGET_DIR="$PWD/target"
   ```
   `./scripts/local-cargo` does both and finds project-local `rustfmt`/`clippy` when present. When the user has requested missing Rust components, `./scripts/install-dev-tools.sh` installs matching Fedora RPMs into `.tools/rust-components` (no `sudo`, no global toolchain change). Do not install toolchains or system packages.
4. Do not enable the application's own autostart feature during development or testing with production configuration. Tests use a temp/injected autostart directory. Remember the setting is off by default.
5. Do not push to GitHub or create/push release tags unless the user explicitly asks in the current conversation. Do not implement cloud synchronization or make GitHub the database. Release publication is a maintainer action.
6. Git integration is read-only. Never automatically commit, push, pull, reset or check out a user's repositories. Repository inspection must require a repository root and must not use network credentials.
7. AI is explicit-request only. Never send the user's data or prompt without an explicit user action. Never make background AI requests. Never put API keys in TOML, logs, source or error messages; the current app stores API keys in the OS keyring with a session-only fallback, and exposes full-app read/write data tools. Every write or delete is previewed and confirmation-gated; destructive operations are visibly marked. System settings, backups/restores, updates and API-key management remain manual.
8. Do not silently overwrite user data. Configuration writes are atomic; database writes use transactions; destructive UI actions require confirmation.
9. Preserve unrelated existing files. Read a file before replacing it.

## Read before changing

- [docs/AI_CONTEXT.md](docs/AI_CONTEXT.md) — current state and exact next task.
- [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) — what is real versus planned.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crate boundaries and data flow.
- [docs/DATA_MODEL.md](docs/DATA_MODEL.md) — schema and configuration.
- For UI work: [docs/DEVELOPMENT_GUIDE.md](docs/DEVELOPMENT_GUIDE.md) and [docs/MODULE_REGISTRY.md](docs/MODULE_REGISTRY.md).

## Build, test and verification

```bash
./scripts/local-cargo check --workspace --all-targets
./scripts/local-cargo test --workspace
./scripts/verify.sh
```

`./scripts/verify.sh` runs `cargo fmt --check`, `cargo check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`. If the components are missing, run `./scripts/install-dev-tools.sh` or report the gap. Do not use `sudo` or modify a global toolchain.

- Run `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings` through the project-local wrapper.
- Do not suppress warnings without a written justification. The project must remain warning-free under check and clippy.
- Tests must not write outside the repository. Integration tests use Cargo's `CARGO_TARGET_TMPDIR` under `target/`; unit tests use `target/test-tmp/`. Use `Database::open_in_memory()` when a file is not required.

To run the application against disposable data:

```bash
PCC_CONFIG_DIR="$PWD/target/manual-dev/config" \
PCC_DATA_DIR="$PWD/target/manual-dev/data" \
./target/debug/personal-command-center
```

The helper `scripts/local-cargo` does not isolate runtime data by itself.

## Architecture rules

- Keep dependency direction: `app → core, tasks, life, storage, integrations, updates`; `life → tasks, core`; `storage → life, tasks, core`; `tasks → core`; `integrations → core`. `pcc-updates` is UI-independent and currently has no workspace dependency. Do not introduce cycles.
- Domain models and business rules belong in `pcc-tasks` (tasks/lists/views) or `pcc-life` (goals, calendar, reminders, journal, projects, wellness, kitchen, inventory). UI code must not issue SQL. AI tools must not issue SQL either.
- SQL, pragmas, migrations and repositories belong in `pcc-storage`.
- Shared errors, configuration, paths, settings and the module/widget registry belong in `pcc-core`.
- AI contracts, credential contracts, autostart and future Git/GitHub adapters belong in `pcc-integrations`.
- Release discovery, checksum verification, archive validation, installed-layout detection and atomic version replacement belong in `pcc-updates`.
- Desktop composition, dialogs, views, theme and background-job orchestration belong in `pcc-app`; update UI state and worker/restart orchestration have their own app module.
- Define a new Cargo crate only for a meaningful architectural boundary.
- Avoid circular dependencies, giant source files and unnecessary abstractions. Split a file when it starts coordinating several concerns.
- Keep desktop/window code out of domain crates so future mobile and sync adapters can reuse the domain and storage interfaces.

## Packaging and update rules

- Distribution is a request to package for the current user, not a system install. Use `./scripts/package-linux.sh`, and test installers only with disposable `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `PCC_INSTALL_ROOT` and `PCC_BIN_DIR` under `target/`.
- Uninstall removes only managed application integration; it must preserve user databases, settings, backups and attachments.
- Never run an installer against the real user profile during development. Never modify desktop startup or menu files outside the application's own managed markers.
- The install layout is `versions/<version>`, `current` and `previous`. User data (config, database, backups, attachments) is never under the install root.
- The update source is derived from the Cargo package repository (currently the real GitHub remote). Do not hardcode an invented release URL or claim updates work when no release exists.
- Update checks and downloads require explicit user actions. Installation requires a confirmation dialog after checksum verification. Never add silent/automatic installation.
- Require the release's `SHA256SUMS` asset. Missing checksums, mismatches, unsafe archive paths, missing package assets or version mismatches must refuse the install.
- Development/source builds must not self-replace. Do not bypass `InstallLayout` detection for convenience.
- Preserve the previous version and never make an installation switch non-atomic. Rollback requires explicit confirmation.
- Do not push branches, tags or releases unless the user explicitly asks. Do not disable checksum or confirmation checks in tests to make a test pass.

## Data and migrations

- SQLite is the local source of truth. Use `tracing`/logging or user-visible errors as appropriate, but never log secrets.
- UUIDs are the stable identifiers. Timestamps are stored in UTC; dates that are inherently local calendar dates (task due dates) are stored as `YYYY-MM-DD`.
- Foreign keys are enabled on every connection. Each write that touches multiple tables is transactional.
- **Never edit a released migration in place.** Add a new append-only entry to `MIGRATIONS`. Update [docs/DATA_MODEL.md](docs/DATA_MODEL.md) with a migration-log entry.
- Default structural data (the Inbox list) is allowed. Do not seed sample tasks, recipes, projects or other fake personal data into production.
- Keep binary attachments in `attachments/`, outside SQLite, unless there is a strong technical reason.
- Downloaded update archives belong under the application's `updates/` data subdirectory. They are not user records; never delete or replace user databases, configuration, backups or attachments from the updater.

## Schema and storage extension recipe

1. Write the requirement and acceptance cases.
2. Add or extend domain types and validation in the owning module crate.
3. Extend the repository trait.
4. Add a new SQLite migration and test it, including foreign-key behavior.
5. Implement the repository operation in `pcc-storage`; use transactions and map constraints to actionable errors.
6. Add service methods and tests.
7. Add UI, loading/empty/error states and dialogs.
8. Update the module README, status docs and (if needed) an ADR.
9. Run check, tests and a launch smoke test.

## UI rules

- Dark theme by default; visual language is built in `crates/app/src/theme.rs` and `ui.rs`.
- All user-visible operations need clear empty, loading and failure states.
- Updates must be explicit: show current version, latest release notes, verification status and clear failure states; disable automatic installation for source builds; ask before replacing anything; restart only after the old process exits.
- Use theme-aware colors, not hard-coded ad-hoc colors, except for model-level priority/status semantics.
- Never block the UI on file operations, Git inspection or network operations. Use the existing background worker pattern (`std::thread` + `mpsc` + `ctx.request_repaint`) until an async runtime is genuinely needed. Tokio is not used in this milestone.
- Data deletion requires explicit confirmation. Destructive controls show the record name where practical.
- A background worker must not hold the live SQLite connection while a user can interact. Backups use a separate read connection; integrity checks must also avoid unnecessary lock contention.
- Window geometry is persisted by eframe. AI panel visibility, navigation order/visibility and dashboard settings are persisted in config TOML.
- A new dashboard widget must be added to the registry and to the Home renderer. A new module needs a registry entry, view dispatch and a module README.

## AI rules

- AI is optional. Ordinary functionality must work without a key or network.
- The provider interface is explicit-request only. Do not add ambient or background AI calls. User-triggered update network work is separate and must stay explicit.
- Use the OS credential manager; if unavailable, session-only credentials are the fallback. No plaintext storage.
- Tools are classified read-only / requires confirmation / destructive. Enforce permissions in the tool implementation, not only in the UI.
- The data minimisation rule applies to prompts and tool results. Do not send unrelated records.

## Documentation and truthfulness

Update these after every meaningful milestone:

- `docs/IMPLEMENTATION_STATUS.md` (required every milestone).
- `docs/AI_CONTEXT.md` (current state, next task).
- The relevant module README.
- `docs/DATA_MODEL.md` for schema/config changes.
- `docs/ARCHITECTURE.md` for boundary/threading changes.
- An ADR under `docs/decisions/` when a significant decision is revised.

Do not use TODO comments as a substitute for a documented, tracked gap. If a feature is incomplete, say exactly what works and what does not. Do not claim tests or tools ran when they did not.

## Handoff format

At the end of a milestone report:

- files created and modified;
- behavior actually implemented;
- tests/checks run and exact results;
- known errors, missing tools and unfinished requirements;
- next recommended task;
- exact build and run commands.

The next agent should be able to continue by reading this file, `docs/AI_CONTEXT.md` and `docs/IMPLEMENTATION_STATUS.md`.
