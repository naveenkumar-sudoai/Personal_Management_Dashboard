# AI_CONTEXT — start here

Last updated: 2026-12-23 (Asia/Kolkata)

This is the entry point for a coding agent continuing Personal Command Center. Read this file, then [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [DATA_MODEL.md](DATA_MODEL.md). Do not re-design the architecture before understanding the current boundaries.

## 1. What this application does

Personal Command Center is a native, local-first desktop environment for everyday life and engineering work. It is intended to eventually combine tasks and goals, a calendar, wellness routines, Indian-cooking-friendly kitchen records, engineering projects with read-only Git history and time tracking, a Markdown journal, personal tools/electronics inventory, and an optional AI assistant.

It is not a generic dashboard, Notion clone or WebView wrapper. Data is local SQLite, configuration is local TOML, and no account or cloud connection is required. Ordinary functionality must never depend on an API key.

## 2. What is currently implemented

### Working, tested functionality

- Native Rust/egui desktop application with:
  - persistent left navigation;
  - top bar with global search and AI-panel toggle;
  - configurable Home dashboard;
  - optional collapsible right-side AI panel;
  - Settings screen with appearance, navigation, dashboard, AI preferences, startup, backups and integrity controls;
  - dark theme by default, light theme, accent colors and density choices.
- Window geometry persistence through eframe. A first launch without stored geometry starts maximized; later launches restore the saved window state. AI-panel visibility, module visibility/order and dashboard configuration are persisted in TOML.
- Module registry with an honest status (`Available`, `Partial`, `Planned`) and phases for all ten main navigation modules.
- SQLite database initialization with:
  - versioned migrations;
  - `PRAGMA foreign_keys = ON`;
  - transactions for multi-table task writes;
  - UUID primary keys;
  - default structural Inbox list (no sample personal content).
- Task management:
  - create/edit/delete tasks (delete requires confirmation);
  - open/completed/all status, due filters: today, this Monday–Sunday week, upcoming, overdue, no-date;
  - priorities, due dates, notes, tags, categories, custom lists, subtasks;
  - search over title and notes, category/priority/tag filters, optional limits;
  - completion history;
  - daily, weekly and custom-list views;
  - recurring tasks with successor generation, duplicate protection and atomic completion;
  - list/category management, including rename and delete behavior;
  - due-date quick controls in the editor.
- Operational UI:
  - task editor with validation, subtask rows and autosave of configuration changes after a debounce;
  - global search (`Ctrl+K`);
  - keyboard shortcuts;
  - toasts for operation results and errors;
  - fatal startup screen with Retry/Quit instead of panicking;
  - background backup and integrity workers using `std::thread` + `mpsc`.
- Local backups:
  - manual and automatic-at-startup backups;
  - SQLite backup API, `.partial` staging, integrity verification, atomic publish;
  - backup names never overwrite existing files;
  - optional automatic backup interval (default 24 hours, default enabled).
- Upgrade-safe configuration loading:
  - malformed/newer-schema config files are not overwritten;
  - loading errors disable saving and are shown visibly;
  - unknown module/widget ids are preserved.
- AI architecture:
  - provider metadata and trait contracts for DeepSeek, OpenAI-compatible endpoints and future local providers;
  - tool contracts classified read-only / confirmation / destructive;
  - credential-store abstraction.
  - **No provider implementation, API key input or network request exists in this build.**
- Linux startup setting:
  - XDG autostart entry creation/removal only on explicit user action;
  - managed-marker protection against overwriting an unrelated file;
  - Hyprland snippet is copy-only; no Hyprland configuration is edited;
  - default is disabled.
- Documentation set and module READMEs.

### Not implemented (do not present it as working)

- One-click restore of a chosen backup. Manual restore is possible by closing the app and replacing the database file. README/Settings state this honestly.
- Custom keyboard-shortcut editing. Shortcuts are fixed and listed.
- Goals and milestones, saved custom task views.
- Calendar, wellness, kitchen and inventory modules.
- Projects, Git history, GitHub API and project timer.
- Markdown journal.
- AI provider networking and AI tool execution.
- Any cloud/mobile sync.
- A public JSON export format.
- PDF/photo/attachment ingestion. The attachments directory exists but is unused.

## 3. Code organization

Workspace members:

```text
crates/core         pcc-core          settings, paths, errors, module/widget registry
crates/tasks        pcc-tasks         task models, validation, recurrence, service, repository trait
crates/storage      pcc-storage       SQLite, migrations, task repository, backups
crates/integrations pcc-integrations  AI contracts, autostart
crates/app          pcc-app           desktop entry point, eframe UI, theme, dialogs, workers
```

Dependency direction:

```text
pcc-app → pcc-core, pcc-tasks, pcc-storage, pcc-integrations
pcc-storage → pcc-tasks → pcc-core
pcc-integrations → pcc-core
```

No UI code issues SQL. The task service is the write boundary for task records. The AI layer is not connected.

### Where each main module lives

| Module | Where |
| --- | --- |
| Home | `crates/app/src/views/home.rs` |
| Planning / tasks | `crates/app/src/views/planning/mod.rs`, `task_row.rs`; editor in `task_editor.rs`; organizer in `organizer.rs` |
| Calendar | Registry/planned page only (`modules.rs`, `views/planned.rs`) |
| Wellness | Registry/planned page only |
| Kitchen | Registry/planned page only |
| Projects | Registry/planned page only |
| Journal | Registry/planned page only |
| Inventory | Registry/planned page only |
| AI Assistant | `views/assistant.rs`, `views/ai_panel.rs`, `integrations/src/ai.rs` |
| Settings | `views/settings/mod.rs`, `views/settings/system.rs` |
| Navigation / shell | `views/shell.rs`, `theme.rs`, `ui.rs` |
| SQLite tasks | `storage/src/sqlite_task_repository.rs`, `migrations.rs` |
| Configuration | `core/src/config.rs`, `core/src/paths.rs` |

`crates/app/src/app.rs` owns application state construction, panel composition, caches, configuration persistence and fatality handling. Actions, background workers, shortcuts, modal orchestration and toasts are split into sibling files (`actions.rs`, `background.rs`, `shortcuts.rs`, `dialogs.rs`, `toast.rs`).

### Current database structure

Migration version 1 (`tasks_and_lists`) creates:

- `schema_migrations(version, name, applied_at)`
- `task_lists(id, name, color, is_default, created_at, updated_at)`
  - case-insensitive unique name;
  - unique partial index allowing at most one default list;
  - seeded with literal id `00000000-0000-4000-8000-000000000001` ("Inbox").
- `task_categories(id, name, created_at)`
- `tasks(id, title, notes, list_id, category_id, priority, due_date, recurrence, recurrence_source_id, completed_at, created_at, updated_at)`
  - list FK restrict delete; category FK set null; recurrence source self-FK set null;
  - `priority` in low/medium/high/urgent;
  - `recurrence` in none/daily/weekly/monthly;
  - CHECK requires a due date for recurring tasks;
  - unique partial index on `recurrence_source_id`.
- `task_subtasks(id, task_id, title, completed, position, created_at, updated_at)`
- `tags(id, name, created_at)`
- `task_tags(task_id, tag_id)` composite primary key.

Indexes cover task due dates, completion, list, category, recurrence source, subtask ordering, and tag lookup. Full details are in [DATA_MODEL.md](DATA_MODEL.md). Schema changes must be appended as new migrations, never edited in place.

## 4. How to build

Use only project-local Cargo state:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
cargo build -p pcc-app
```

or:

```bash
./scripts/local-cargo build -p pcc-app
```

Run:

```bash
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

The binary is `target/debug/personal-command-center`. A release build uses the same command with `--release`.

For an isolated manual smoke test:

```bash
PCC_CONFIG_DIR="$PWD/target/manual-dev/config" \
PCC_DATA_DIR="$PWD/target/manual-dev/data" \
./target/debug/personal-command-center
```

Do not use real user data for testing UI changes.

## 5. How to run tests and checks

```bash
./scripts/verify.sh
```

It runs, when available:

```bash
cargo fmt --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

This environment currently has **no `rustfmt` and no `clippy` components**. They were not installed automatically. `verify.sh` reports those two steps as skipped. Final development verification used `cargo check --workspace --all-targets` and `cargo test --workspace` with 44 passing tests.

Test locations:

- `crates/core/src/config.rs`, `modules.rs`, `paths.rs` unit tests.
- `crates/tasks/src/ids.rs`, `dates.rs`, `service.rs` unit tests.
- `crates/integrations/src/ai.rs`, `autostart.rs` unit tests.
- `crates/storage/tests/task_workflow.rs` end-to-end task service + SQLite/constraint tests.
- `crates/storage/tests/database_backup.rs` migration, reopen, backup and integrity tests.
- `crates/app/src/backup.rs` backup naming/retention tests.

Tests use in-memory databases or `target/` temp directories; they do not touch real XDG data. Autostart tests use an injected temp directory and never write the user's real autostart folder.

## 6. Current data locations

Default Linux paths (using `directories::ProjectDirs`):

- Config: `~/.config/personal-command-center/config.toml`
- Data: `~/.local/share/personal-command-center/`
- Database: `.../pcc.sqlite3`
- Backups: `.../backups/pcc-backup-YYYYMMDD-HHMMSS.sqlite3`
- Attachments (reserved): `.../attachments/`
- Eframe/egui state: `.../window-state.ron`

`PCC_CONFIG_DIR` and `PCC_DATA_DIR` override the roots and must be absolute. The application owns these directories; do not write user data anywhere else. The autostart entry, when explicitly enabled, is `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop`.

## 7. Outstanding issues and risks

1. **No automated restore.** Backups exist and are integrity-checked, but there is no UI/service to restore. A manual restore while the app is closed is the only supported path. This is the biggest remaining Phase 1 reliability gap.
2. **No configurable shortcuts.** Shortcuts work but are fixed.
3. **Monthly recurrence drift.** Recurrence advances from the current occurrence; month-end series can shift after short months. An explicit series anchor is a future refinement.
4. **No UI automation tests.** UI behavior was verified by build plus manual X11 smoke test; pure logic and storage have automated tests.
5. **No `rustfmt`/`clippy` run available** in this environment. Future agents should run them when installed.
6. **No restore, export JSON, attachment ingestion or encryption at rest.** The database is local plain SQLite.
7. **Background backup/integrity uses `std::thread`.** This is deliberate until an async runtime is justified. UI reads may still contend with an operation if SQLite needs the connection; background backups use a separate connection.
8. **Incomplete modules are honest placeholders.** Planned pages list future capabilities and store no data. Do not turn them into fake demos with sample content.
9. **The debug build is large and slow.** A release build is recommended for daily use.
10. **No local/session AI key UI exists.** That work belongs with Phase 6 provider implementation, together with the credential-manager adapter.

## 8. Next recommended implementation task

**Implement safe, confirmed backup restore.** This is the remaining Phase 1 reliability gap and should precede new feature modules.

Suggested approach:

- Add a storage-level restore operation that:
  1. verifies the chosen backup's SQLite integrity and schema compatibility;
  2. refuses a newer schema;
  3. creates a pre-restore safety backup of the current database;
  4. applies the restore with explicit confirmation and clear restart semantics;
  5. never partially replaces the database.
- A restart-marker approach is safer than replacing an open SQLite connection. The next agent should choose and document the mechanism, add tests that prove rollback/refusal behavior, and update Settings to list backups, show exactly what will be restored, and require explicit confirmation.
- Do not write an automatic restore that silently runs at startup.

After restore, the next feature milestone is goals and milestones in Planning, then the Markdown journal. Follow [DEVELOPMENT_PLAN.md](DEVELOPMENT_PLAN.md).

## 9. Rules that must not be relaxed

- No direct SQL from UI or AI.
- No secrets in TOML/logs/source; future AI credentials use OS credential storage or session-only memory.
- No automatic AI requests; no background network calls.
- Destructive actions require explicit confirmation; deleting is never silent.
- Migrations are append-only.
- No cloud sync/GitHub data storage. Git starts read-only.
- Use project-local Cargo storage and do not push.
- Update status/docs truthfully after each milestone.
