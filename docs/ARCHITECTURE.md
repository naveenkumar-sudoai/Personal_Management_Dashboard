# Architecture

## 1. Workspace shape

```text
Personal_Management_Dashboard/
├── Cargo.toml                  workspace manifest and dependency versions
├── Cargo.lock                  pinned application dependency graph
├── AGENTS.md                   coding-agent rules
├── README.md
├── assets/                     application icon for desktop packaging
├── packaging/linux/             user-level install/uninstall scripts
├── docs/
├── scripts/                     local Cargo, tooling, verification and package scripts
├── .github/workflows/           CI and tagged-release workflows
└── crates/
    ├── core/                   pcc-core
    ├── tasks/                  pcc-tasks
    ├── storage/                pcc-storage
    ├── integrations/           pcc-integrations
    ├── updates/                pcc-updates
    └── app/                    pcc-app (binary personal-command-center)
```

Dependency direction is acyclic:

```text
pcc-app
 ├── pcc-core
 ├── pcc-tasks
 ├── pcc-storage
 ├── pcc-integrations
 └── pcc-updates

pcc-storage
 ├── pcc-tasks
 └── pcc-core

pcc-tasks
 └── pcc-core

pcc-integrations
 └── pcc-core

pcc-updates
 └── (external crates only)
```

The crate boundaries are intentionally conservative:

- `pcc-core` has no egui, windowing or SQLite dependency.
- `pcc-tasks` has no egui or SQLite dependency; it owns task business rules and a repository trait.
- `pcc-storage` owns every SQL statement and migration.
- `pcc-integrations` owns OS startup, AI contracts and future external integrations.
- `pcc-updates` owns GitHub release discovery, verified download, package/archive validation, installed-layout detection and atomic version replacement. It has no egui or workspace-crate dependency.
- `pcc-app` composes them and owns desktop UI, update-facing state and background orchestration.

Do not add a new crate for a trivial feature. Add one only when the boundary is meaningful (for example a large new module with its own domain and reusable storage contract).

## 2. Crate responsibilities

### pcc-core

Files:

- `config.rs` — serialisable `AppConfig` with serde defaults, atomic `ConfigStore`, normalization, corruption/schema protection and tests.
- `paths.rs` — XDG/application-owned paths and environment overrides.
- `modules.rs` — central module and dashboard-widget registry.
- `error.rs` — shared `PccError` and `Result<T>`.
- `lib.rs` — public re-exports.

Important types:

- `AppConfig`: appearance, window seed, navigation, dashboard, AI, backup, startup.
- `ConfigStore`: loads/saves TOML atomically (mode 0600 on Unix, temp file + sync + rename).
- `ModuleDefinition` / `DashboardWidgetDefinition`: metadata, phase, availability and honest status.
- `AppPaths`: config, data, database, backups, attachments and eframe state.
- `ThemeMode`, `Accent`, `Density`, `WidgetSize`.

Config normalization:

- adds missing built-ins but preserves unknown ids for forward compatibility;
- prevents duplicate entries;
- forces essential modules (Home, Settings) visible;
- forces unavailable/planned widgets disabled;
- clamps window/backup values;
- never modifies `external_requests_enabled` away from false in this phase.

`ConfigStore::load` returns `Ok(None)` only when no file exists. A malformed or newer-schema file is an error, and the app starts with in-memory defaults without writing over it.

### pcc-tasks

Files:

- `ids.rs` — typed UUID newtypes (`TaskId`, `TaskListId`, `TaskCategoryId`, `SubtaskId`).
- `models.rs` — entities, enums, drafts, filters and constants.
- `dates.rs` — local calendar week and recurrence due-date calculation.
- `repository.rs` — storage port (`TaskRepository`).
- `service.rs` — `TaskService<R>` validation, CRUD and completion rules.
- `lib.rs` — public API.

Design points:

- Every task is a single entity with dates/properties. Daily, weekly and other views are filter combinations; there is no artificial daily/weekly record type.
- Tags are normalised, trimmed, trimmed of leading `#`, de-duplicated case-insensitively and sorted.
- Subtasks keep stable IDs; editing preserves created timestamps when an existing id is supplied.
- Completion and recurrence successor generation use `save_completion(task, successor)` so the state change and next occurrence commit in one database transaction.
- `recurrence_source_id` on the generated instance prevents duplicate successor creation.
- Reopening a completed task preserves any already-generated successor; re-completing finds the existing successor instead of creating another.
- Recurrence is daily, weekly or monthly; monthly drift has no anchor yet and is documented as a known limitation.
- The repository trait is the boundary future mobile/sync adapters can reuse. It must stay free of SQL/desktop concerns.

### pcc-storage

Files:

- `database.rs` — SQLite connection ownership, pragmas, migration entry, integrity checks and backup.
- `migrations.rs` — append-only migration list and runner.
- `sqlite_task_repository.rs` — implementation of `TaskRepository`.
- `time.rs` — canonical UTC timestamp formatting/parsing.
- `tests/` — end-to-end service/storage tests.

Connection model:

- One `rusqlite::Connection` owned by `Database` inside `Arc<Mutex<Connection>>`.
- `Database` is cheap to clone; clones share the connection.
- File databases use `foreign_keys=ON`, busy timeout, WAL, synchronous NORMAL.
- In-memory databases use the same pragmas where relevant, without WAL.
- Migrations are recorded in `schema_migrations`; an unknown/newer schema is refused.
- Task writes and completion/successor writes are transactional.
- Foreign keys are enabled on every opened connection.
- Backup/integrity for file databases open a separate connection so the UI connection is not held.

Repository behavior highlights:

- Task reads load tags sorted case-insensitively and subtasks ordered by position.
- Dynamic task filtering is executed in SQL, including due windows and search.
- Constraint errors are mapped to actionable validation/conflict errors.
- Deleting a list with tasks is refused; deleting the default list is refused.
- Deleting a category sets `category_id` null on tasks via the foreign key.
- Tag rows unused after task updates/deletes are removed.

### pcc-integrations

Files:

- `ai.rs` — provider-independent contracts and provider metadata.
- `autostart.rs` — opt-in XDG autostart service.
- `lib.rs` — re-exports.

AI contracts:

- `AiProviderKind`: DeepSeek, OpenAI-compatible, Local.
- `AiProviderDescriptor`: display name, description, default endpoint/model, credential expectation, locality.
- `AiCompletionRequest` / `AiCompletionResponse`, messages and tool calls.
- `AiProvider` trait for future implementations. It is explicit-request oriented.
- `AiCredentialStore` abstraction for future OS credential-manager use.
- `AiToolDescriptor` / `AiTool`: application-level tool contract with read-only / requires-confirmation / destructive access classification.
- No provider implementation or HTTP client in this crate; the explicit GitHub release updater uses its own HTTP dependency in `pcc-updates`.
- `network_providers_enabled()` is false and `provider_not_implemented()` returns a clear error rather than faking a connection.

Autostart:

- Only touches `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop`.
- Checks a managed marker before overwriting or removing.
- Refuses to overwrite a file it does not own.
- Default configuration is disabled.
- An installed build points the entry at the stable `current` launcher; at startup an existing managed entry is refreshed if it still points at a versioned path.
- Hyprland support is a copyable snippet only and also uses the stable path when installed.

### pcc-updates

Files:

- `github.rs` — GitHub repository source, latest-release query, asset selection, SHA256SUMS parsing and verified download.
- `install.rs` — versioned install-layout detection, archive extraction with path/link/size checks, permission normalization, atomic `current`/`previous` symlink replacement and rollback.
- `target.rs` — release target-triple and asset-name contract.
- `error.rs` — updater error categories used by the UI and tests.
- `lib.rs` — UI-independent public API.

The crate rejects source builds, refuses missing checksum assets, validates archive content and never touches the database, configuration or attachments. Its integration tests run against a localhost release server.

### pcc-app

Files:

- `main.rs` — CLI `--help`/`--version`, path discovery, config boot, eframe options, runtime startup.
- `app.rs` — `PccApp` composition, caches and panel/central orchestration.
- `actions.rs` — task, organizer and startup mutations called by views/dialogs.
- `background.rs` — backup/integrity workers.
- `dialogs.rs` — task editor, organizer, confirmation and search modal orchestration.
- `shortcuts.rs` — global keyboard shortcuts.
- `toast.rs` — transient operation messages.
- `state.rs` — workspace, UI caches, planning state, background job channels.
- `update.rs` — update phases, worker channels, install/rollback orchestration and after-exit restart helper.
- `theme.rs` — semantic palette, egui style and generated icon.
- `ui.rs` — reusable themed widgets and painter helpers.
- `task_editor.rs` — task creation/editing modal.
- `organizer.rs` — list/category modal with inline delete confirmation.
- `search.rs` — global search/command palette.
- `confirm.rs` — task deletion dialog.
- `backup.rs` — backup naming/discovery/formatting.
- `formatting.rs` — date and text formatting.
- `views/` — module UI:
  - `home.rs`, `planning/`, `settings/`, `assistant.rs`, `planned.rs`, `shell.rs`, `ai_panel.rs`.
- `views/settings/system.rs` — AI, startup and data settings.
- `views/settings/updates.rs` — explicit update check, download/install/rollback UI and release notes.

`PccApp` owns:

- paths, configuration and config store;
- current module and active workspace;
- application-level task summary cache and planning filter cache;
- dialog/modal state;
- toast and background jobs;
- startup service/status;
- last backup and last integrity result;
- optional installed-layout detection, update state and the update worker channel.

UI dispatch is a single match on the current module id. Adding a module requires a registry entry, a dispatch branch, a view and a module README.

## 3. Runtime flow

```text
main
  ├── parse --help/--version
  ├── AppPaths::discover() (XDG or PCC_CONFIG_DIR/PCC_DATA_DIR)
  ├── ConfigStore::load() (errors are preserved, defaults used in memory)
  ├── build eframe NativeOptions (theme-neutral window, icon, persistence path)
  └── eframe::run_native
        └── PccApp::new(Boot)
              ├── Workspace::open() (create dirs, open SQLite, migrate)
              ├── load config-driven current module
              ├── theme::apply()
              ├── load task summary / settings-derived state
              └── schedule automatic startup backup if due
```

The first frame:

1. applies config theme if changed;
2. sends a one-time maximize command if there was no stored window-state file and `start_maximized` is true;
3. refreshes the current calendar date;
4. polls background jobs and expiring toasts;
5. handles global shortcuts;
6. shows the fatal screen if the workspace could not open;
7. refreshes cached task data if the data version or filter key changed;
8. draws sidebar, top bar, configuration notice, optional AI panel and current module;
9. shows modal dialogs, saves dirty configuration after its debounce, and shows toasts.

Panel order matters: sidebar → top bar → config notice → optional right AI panel → central module panel. Panels are drawn in this order so the top bar spans the working area and the assistant panel remains collapsible from any module.

### UI data caches

- `data_version` increments after any task/list/category mutation.
- `summary` (lists, categories, tags, counts, today/upcoming task snapshots) reloads when `summary_version != data_version`.
- Planning loads visible tasks when `PlanningLoadedKey` (view + search + filters + data version) changes.
- Global search reloads only when open, non-empty and its `(query, data_version)` key changes.
- This prevents a database query on every 60 fps frame while keeping views responsive.

### UI state and visibility

- `ThemeMode`, `Accent`, `Density` are applied to both egui theme styles.
- Window geometry is stored by eframe in `window-state.ron`; first-run maximize is explicit because the initial window manager request can vary across sessions.
- The current module, module order/visibility and dashboard order/size/visibility are in `config.toml`.
- The AI panel open/closed state is in `[ai] panel_open`.
- A malformed config disables saving for the session and displays a warning rather than destroying the file.
- A fatal workspace error renders a recovery page with Retry/Quit. No panic path is used for normal database failures.

### Dialogs

- Task editor: modal form, validation, tag/due parsing, subtask rows, Ctrl+Enter save, Esc/Cancel/close. Delete is deliberately not placed inside the editor; task deletion is a row action with confirmation.
- Organizer: custom lists/categories, rename and inline delete confirmation.
- Confirm: explicit task deletion with title and subtask count.
- Search: modal command palette for modules and task title/note search.
- Backdrop clicks do not close the task editor or organizer, protecting unsaved edits. Search and confirmation can close via backdrop/Esc.

### Background jobs

No Tokio dependency is needed for the current workload.

- Backup and integrity work use `std::thread::Builder`.
- The worker sends a result over `std::sync::mpsc` and calls `ctx.request_repaint()`.
- The UI polls channels each frame and displays progress/result.
- Thread handles are kept and joined on completion or exit.
- Backup workers use `Database::backup_to`, which for file DBs opens a separate read connection.
- Integrity checks for file DBs also use a separate read connection.
- Automatic backups run during startup only when `auto_backup` is on and the last backup is older than the configured interval.
- There are no background AI network jobs and no automatic update checks.
- Update workers are user-triggered: one check, download or install/rollback at a time, using the same thread + mpsc + repaint pattern. The install worker never opens the database.

### Error strategy

`pcc_core::PccError` categories:

- `Config`, `Database`, `Validation`, `NotFound`, `Conflict`, `Io`, `Integration`, `Internal`.

Mapping rules:

- storage translates rusqlite errors and constraints into contextual `Database`/`Validation`/`Conflict` errors;
- service validation errors are human-readable;
- the UI displays inline errors where the user is editing and toasts/banners otherwise;
- configuration load/save errors are persistent and never silently discarded;
- startup workspace errors use the recovery page;
- no secrets are included in errors/logs.

### Distribution and update flow

```text
Settings → Updates
  → explicit Check for updates
  → pcc-updates GitHub release query (worker thread)
  → release notes/asset metadata in the Updates card
  → explicit Download update
  → HTTPS download + SHA256SUMS verification into the app data cache
  → explicit Install update + confirmation
  → staging extraction and validation (versions/.staging-*)
  → atomic current/previous symlink switch
  → after-exit restart helper waits for old PID, execs stable launcher
```

- The install layout is `~/.local/opt/pcc` by default, with version directories and `current`/`previous` symlinks.
- `InstallLayout` accepts only the matching versioned layout; `cargo run` and target builds cannot self-update.
- Desktop integration (managed menu entry/icon/stable launcher) is created by `packaging/linux/install.sh`. The update path never touches XDG user data.
- `scripts/package-linux.sh` creates `pcc-<version>-<target>.tar.gz` and `SHA256SUMS`.
- The release workflow only runs when a maintainer pushes a matching `v*` tag. The actual repository had no release at this checkpoint.

## 4. Configuration and persistence

`AppConfig` (TOML) includes:

- `schema_version`;
- appearance (theme, accent, density);
- seed window size/maximized flag;
- navigation (ordered module visibility, last module);
- dashboard (ordered widget enabled/size);
- AI provider, endpoint, model, panel visibility, external-request flag;
- backup auto/interval;
- startup preference.

Config safety:

- pretty TOML;
- atomic temp-write/sync/rename;
- mode 0600 on Unix;
- no API secrets;
- unknown module/widget ids preserved;
- unavailable widgets forced disabled;
- newer schema refused rather than downgraded.

Eframe state is separate from TOML:

- window geometry/state (normal geometry, maximized, fullscreen) in `window-state.ron`;
- egui memory is also persisted there. This is framework state rather than application configuration.

## 5. AI boundary

The current build is intentionally "contracts + shell". Nothing in `pcc-integrations` makes an AI network call, and no AI request is sent automatically. User-initiated update traffic belongs to `pcc-updates`, not to the AI layer.

Future provider flow must be:

```text
User action in AI panel
  → explicit completion request
  → provider adapter (DeepSeek/OpenAI-compatible/local)
  → model may request tool calls
  → application validates tool access
  → read: permissioned; write: confirmation; delete: explicit confirmation
  → tool calls public service methods
  → minimal result returned to model
```

Rules:

- Never give the AI a database handle.
- Never bypass service validation.
- Tool implementations enforce permissions again, not just the UI.
- No automatic/background calls.
- Credential storage uses OS credential manager where supported; otherwise session-only.
- Send only data needed for the user's request.
- Provider selection, endpoint/model and future tool permissions live behind the AI settings UI.

## 6. Extensibility and module boundaries

A new feature module should be able to live with:

- domain types and business logic in its own crate (if it is large enough) or in the owning module crate;
- repository trait/implementation boundaries;
- a view module under `crates/app/src/views/`;
- a registry entry;
- a dashboard widget registry entry if it needs Home presence;
- a module README.

Avoid:

- UI calling SQL;
- cross-module direct table access;
- cyclic crate dependencies;
- speculative plugin loaders;
- giant UI files; split by concern (as the app shell/dialogs/actions/workers are split);
- duplicating business rules in the UI or AI tools.

## 7. Future mobile and sync direction

The following must remain independent of egui/windows:

- domain models and validation (`pcc-tasks` and future module crates);
- repository traits;
- configuration/path model where possible;
- business services.

Future sync should use repository/sync adapters with stable UUIDs and UTC event timestamps. Do not couple business logic directly to a cloud database. Attachments are already kept outside the database, making future file sync possible. No sync implementation is authorized in this phase.

## 8. Deliberate technical choices and risks

- **Glow vs wgpu:** glow is sufficient and lighter for this UI; no custom GPU rendering is needed.
- **One SQLite connection plus backup/secondary connections:** simple UI data path; background backups avoid locking the main connection.
- **std::thread rather than Tokio:** avoids an async runtime for two file/DB workers. The chatty network layer can revisit this later.
- **TOML + RON:** human-readable app preferences remain TOML; eframe's window/egui state stays framework-owned RON. This avoids vendoring framework state into app settings.
- **No secrets in config:** security boundary matters more than convenience.
- **Monthly recurrence drift:** accepted and documented; fix with a series anchor in a future migration.
- **No automated restore yet:** the biggest reliability gap; see status and next task.
- **No UI framework-level persistence for dashboard:** dashboard config is app-owned TOML, not egui memory, so it is inspectable and portable.
- **Fixed shortcuts:** exposed clearly in Settings/docs, customization deferred.
- **User-level tarball:** chosen over AppImage/system packages for the V1 update path; it relies on system graphics/windowing/font libraries. An AppImage/RPM/Flatpak can be added later. See ADR 0010.
- **Checksums rather than signatures:** the updater requires SHA256SUMS, which verifies integrity against the same release but is not an independent signature. Signed releases are a future improvement.
- **No publish from agents:** the release workflow and API source are ready, but no release or tag is pushed by development sessions. The actual repository had no releases at this checkpoint.

This file must be revised whenever these boundaries, thread/backup decisions, the installation layout or the update source change.
