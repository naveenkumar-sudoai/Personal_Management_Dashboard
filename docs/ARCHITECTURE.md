# Architecture

Last updated: 2026-12-23

## 1. Workspace shape

```text
Personal_Management_Dashboard/
├── Cargo.toml
├── Cargo.lock
├── AGENTS.md
├── README.md
├── assets/
├── packaging/linux/
├── docs/
├── scripts/
├── .github/workflows/
└── crates/
    ├── core/          pcc-core
    ├── tasks/         pcc-tasks
    ├── life/          pcc-life
    ├── storage/       pcc-storage
    ├── integrations/  pcc-integrations
    ├── updates/       pcc-updates
    └── app/           pcc-app
```

Dependency direction is acyclic:

```text
pcc-app
 ├── pcc-core
 ├── pcc-tasks
 ├── pcc-life
 ├── pcc-storage
 ├── pcc-integrations
 └── pcc-updates

pcc-life
 ├── pcc-tasks
 └── pcc-core

pcc-storage
 ├── pcc-life
 ├── pcc-tasks
 └── pcc-core

pcc-tasks        → pcc-core
pcc-integrations → pcc-core
pcc-updates      → external crates only
```

Boundaries:

- `pcc-core`: no egui, windowing or SQLite.
- `pcc-tasks`: task domain and repository trait; no egui/SQLite.
- `pcc-life`: personal-life domain (goals, calendar, journal, projects, wellness, kitchen, inventory) and repository traits; may depend on task ids/types but not on desktop or SQLite.
- `pcc-storage`: every SQL statement, migration and SQLite repository implementation.
- `pcc-integrations`: read-only Git, explicit AI HTTP/credentials, autostart contracts.
- `pcc-updates`: GitHub release discovery, verified download, archive validation, installed-layout detection and atomic version replacement; no egui or workspace dependency.
- `pcc-app`: desktop composition, dialogs, views, theme, caches, background orchestration and update-facing state.

Do not add a new crate for a small feature; add one only for a meaningful reusable boundary. Do not introduce cycles.

## 2. Crate responsibilities

### pcc-core

- `config.rs` — `AppConfig`, config schema 4, atomic TOML store, normalization, schema-upgrade widget/shortcut defaults, corruption protection.
- `paths.rs` — XDG paths, overrides and derived directories (database, backups, attachments, journal exports, updates, state).
- `modules.rs` — central navigation and dashboard widget registry with honest status/availability metadata.
- `error.rs` — shared `PccError`.
- `lib.rs` — re-exports.

Config normalization adds missing built-ins, preserves unknown ids, deduplicates, forces essential modules visible and unavailable widgets disabled, clamps numeric values and enables newly available widgets once when migrating schema 1 → 2. Malformed/newer files are never rewritten.

### pcc-tasks

- `ids.rs` — `TaskId`, `TaskListId`, `TaskCategoryId`, `SubtaskId`, `SavedTaskViewId`.
- `models.rs` — task entities, filters, status/priority/recurrence enums and limits.
- `saved_views.rs` — named saved views and mapping to `TaskFilter`.
- `dates.rs` — calendar-week and task recurrence dates.
- `repository.rs` — `TaskRepository` port (tasks, lists, categories, tags, saved views).
- `service.rs` — validation, CRUD, completion/recurrence and saved-view rules.

Design points:

- Tasks are a single entity; daily/weekly/list views are filter combinations.
- Tags, subtasks and recurrence completion are normalized and transactional.
- Completion + optional successor commit in one call.
- Recurring completion is duplicate-safe; reopening does not delete an existing successor.
- Monthly task recurrence has no series-anchor field and can drift after short months.
- Saved views store base kind, search, category, priority and tag; a list view requires a valid list. The same filter mapping is reusable by future mobile/sync clients.

### pcc-life

- `ids.rs` — typed UUIDs for goals, milestones, events, journal, projects, sessions, routines, ingredients, recipes, meal slots/entries, supplements, shopping, inventory, maintenance, labels and stock movements.
- `goals.rs` — goals, milestones, task links, weighted progress, filters.
- `calendar.rs` — events, recurrence expansion, validation, occurrences, reminder timing helpers.
- `journal.rs` — daily entries, tags, polymorphic links, search, Markdown rendering.
- `projects.rs` — projects, milestones, single-active-session timer, manual sessions, task links, filters.
- `wellness.rs` — routines, weekday schedules, completion marks/history.
- `kitchen.rs` — ingredients (aliases/location/expiry), recipes, unit conversion, scaling/missing plans, meal slots/planning, supplements and intake history, shopping, confirmed stock deduction.
- `inventory.rs` — inventory items, low-stock rules, maintenance records.
- Each module exposes a repository trait; SQLite implementations live in `pcc-storage`.

Service rules worth preserving:

- Goal/task and project/task links are separate join tables; the task table has no goal/project columns. Task save coordinates both links in the application layer.
- Calendar occurrences expand from base events at read time; editing applies to the series. Timed-event reminders are computed from the occurrence date, start minute and bounded lead time.
- Journal links intentionally have no target foreign key; the target may be in different tables. The UI must handle missing targets.
- Project timers enforce at most one active session. Session duration is derived from UTC timestamps.
- Recipe scaling aggregates requirements per ingredient and converts compatible units to stock units. Incompatible units are reported. Stock deduction is explicit and atomic.
- Kitchen deletion rules protect ingredients referenced by recipes; recipe deletion cascades meal-plan appearances.
- Inventory low stock is derived. Maintenance is separate and cascades with the item.
- No module service issues SQL or depends on egui.

### pcc-storage

- `database.rs` — SQLite handle, pragmas, migration entry, integrity check, backup and validated restore with safety copy.
- `migrations.rs` — append-only migrations 1–13.
- `sqlite_task_repository.rs`, `sqlite_goal_repository.rs`, `sqlite_calendar_repository.rs`, `sqlite_journal_repository.rs`, `sqlite_project_repository.rs`, `sqlite_wellness_repository.rs`, `sqlite_kitchen_repository.rs`, `sqlite_inventory_repository.rs`.
- `time.rs` — UTC timestamp formatting/parsing.
- `tests/` — end-to-end service/storage tests.

Connection model:

- One `rusqlite::Connection` in `Arc<Mutex<Connection>>`, shared by `Database` clones.
- `foreign_keys=ON`; WAL + synchronous NORMAL for files; 5-second busy timeout.
- In-memory databases use the same foreign-key/transaction behavior.
- Multi-table writes use transactions.
- Backup and file-backed integrity checks use separate connections.
- Migrations are recorded; newer schemas are refused.

Notable repository behavior:

- Task filtering runs in SQL; saved views are persisted as their own table.
- Goals load milestones with the aggregate; task links use joins.
- Calendar reads all base events and expands occurrences in the service; task due dates are projected in the UI.
- Journal save replaces tags and links transactionally; tags reuse the global tag table.
- Project `projects_for_task` releases the connection before loading per-project details to avoid recursive lock acquisition.
- Kitchen stock deduction is a single transaction that re-checks current quantity.
- The database holds no AI chat transcript and no API key.

### pcc-integrations

- `ai.rs` — provider contracts, metadata, credential store trait, tool contracts. `network_providers_enabled()` is true for explicit requests; local model serving is not implemented.
- `ai_http.rs` — `HttpAiProvider` for DeepSeek/OpenAI-compatible chat completions, session-only credential store, endpoint validation, no-redirect agent, explicit user-triggered request.
- `git.rs` — read-only local Git inspection (`rev-parse`, `status`, `symbolic-ref`, `log`); root-only, no redirects/network, optional locks disabled, fsmonitor disabled.
- `autostart.rs` — opt-in XDG autostart with managed-marker protection and stable-launcher refresh.
- `lib.rs` — re-exports.

AI details:

- The provider accepts an endpoint URL and a credential-store reference. It retrieves the key only when `complete` runs.
- Endpoints must begin with `http://` or `https://`. A key-like value is rejected as an endpoint.
- Session keys are in memory. There is no persistence and no OS keyring adapter yet.
- The HTTP client sends a JSON chat-completions body and parses content/tool calls. It does not stream.
- Tool calls are parsed but **not executed**. The app has no AI application tools.
- Requests only run when the UI calls the provider from an explicit Send action. No automatic/background AI calls exist.
- Redirects are disabled to avoid bearing credentials to another location. Errors cap provider response text at 500 characters and do not include the key.

Git details:

- Inspection requires the path to be the repository root (canonical comparison).
- Commands never mutate: no fetch, commit, checkout, reset, pull or push.
- `core.fsmonitor=false`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`.
- The app invokes it from a background thread and never holds the database while doing so.

### pcc-updates

- `github.rs` — GitHub release source, latest stable release metadata, asset selection, `SHA256SUMS` parsing, verified download.
- `install.rs` — installed-layout detection, safe archive extraction, permission normalization, atomic `current`/`previous` switch and rollback.
- `target.rs` — target-triple/asset contract.
- `error.rs` — updater error categories.
- `lib.rs` — UI-independent public API.

It refuses source builds, requires checksums, validates paths and never touches user data. Integration tests use a localhost release server.

### pcc-app

- `main.rs` — CLI, path/config boot, eframe startup.
- `app.rs` — `PccApp` construction, caches, module dispatch, fatal screen, exit hooks.
- `state.rs` — workspace services and module cache states (planning, goals, calendar, journal, projects, wellness, kitchen, inventory, AI chat).
- `session_editor.rs` — local-time correction modal for completed project sessions.
- `actions.rs`, `goal_actions.rs`, `calendar_actions.rs` (including the periodic in-app reminder check), `journal_actions.rs`, `project_actions.rs`, `wellness_actions.rs`, `kitchen_actions.rs`, `inventory_actions.rs`, `saved_view_actions.rs`, `ai_actions.rs` — mutation/load/orchestration logic.
- `background.rs` — backup, integrity and restore workers plus the blocked restore screen.
- `dialogs.rs` — modal orchestration for tasks, goals, calendar, journal, projects, session correction, wellness, kitchen, inventory, saved views and confirmations.
- `task_editor.rs`, `goal_editor.rs`, `calendar_editor.rs`, `project_editor.rs`, `routine_editor.rs`, `kitchen_editors.rs`, `inventory_editors.rs`, `saved_view_editor.rs` — module editor UI.
- `update.rs` — update phases, worker channels, install/rollback and restart helper.
- `views/` — Home, Planning (Tasks/Goals), Calendar, Journal, Projects, Wellness, Kitchen, Inventory, AI Assistant, Settings, shell.
- `views/home.rs` — configurable Home widgets, including derived recent activity and seven-day wellness rhythm.
- `inventory_label.rs` — local QR preview, label text wrapping and SVG export for inventory items.
- `views/ai_panel.rs` — explicit chat panel.
- `views/settings/` — appearance/navigation/dashboard, journal prompts, AI, startup, local data with backup restore, updates, configurable global shortcuts, about.

`PccApp` owns paths/config, current module, workspace services, per-module caches, modal state, toast state, background jobs (backup, integrity, restore, Git inspection, AI chat), startup service/status and installed-layout detection. Module views call actions that delegate to services; they do not issue SQL.

Background jobs use `std::thread` + `mpsc` and request repaints. Backup/integrity/restore workers are joined on exit because they may write data. While a restore owns the live SQLite lock, the app renders only a blocked progress screen and ignores close requests; restored data invalidates all caches and returns to Home. Read-only Git and AI jobs are dropped rather than delaying exit. The update/restart helper waits for the old process before launching the new binary.

## 3. UI and interaction rules

- Dark theme default; colors come from `theme.rs`/`ui.rs` (except model-level priority/status semantics).
- All destructive actions use `confirm.rs` dialogs showing the record name where practical.
- Unavailable widgets/modules are honest about their state; planned pages do not pretend to store data.
- Home layout is responsive; full-width widgets flush rows.
- AI panel is optional and can be toggled from the top bar or Ctrl+J.
- No code in this workspace uses a WebView, React, Electron or JavaScript.

## 4. Data flow

```text
UI view/editor
  → PccApp action/cache
    → pcc-life / pcc-tasks service
      → repository trait
        → pcc-storage SQLite repository
          → SQLite
```

- `data_version` increments after mutations; module caches reload against it.
- Some caches also key on selected item/settings (e.g., selected project detail, visible calendar range, recipe plan).
- Journal autosave updates its own entry cache and does not require a global `data_version` bump on every keystroke.
- The AI chat is in memory only; it does not touch SQLite.
- Saved views reload through the task repository when `data_version` changes.

## 5. Schema and module extension recipe

1. Define acceptance cases and the user-visible behavior.
2. Add domain models/validation and a repository trait in the owning domain crate.
3. Add an append-only migration and test migration/upgrade behavior.
4. Implement the repository with transactions and FK handling.
5. Implement service methods and tests.
6. Add cache state and load keys in `pcc-app`.
7. Add views/dialogs, empty/loading/error states, and deletion confirmations.
8. Add Home widget/registry entry only if a real data-backed widget exists.
9. Update module READMEs, `DATA_MODEL.md`, `IMPLEMENTATION_STATUS.md`, `AI_CONTEXT.md` and registry docs.
10. Run format/check/clippy/tests and a launch smoke test.

## 6. Security boundaries

- API keys: session memory only; no TOML, logs, source, errors; no background AI requests.
- Git: read-only, root-only, no network/auth prompts; no remote management.
- Updates: explicit check/download, required checksums, confirmation before install; source builds cannot self-replace.
- Filesystem: user-owned XDG directories, mode-0600 config, no sudo, no system package installs.
- Distribution uninstall preserves databases/config/backups/attachments.
