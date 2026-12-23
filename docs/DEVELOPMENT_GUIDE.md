# Development guide

## 1. Prerequisites

- Rust 1.95 or newer. This milestone was built with Rust/Cargo 1.100.1 and edition 2024.
- Linux with a graphical session. X11 and Wayland support are compiled into eframe.
- Linker, C compiler, pkg-config, X11/Wayland/xkbcommon, OpenGL/EGL and fontconfig development/runtime packages.
- No Node.js, React, WebView, SQLite server or cloud account is needed.
- `rustfmt` and `clippy` are required for the full quality gate. If the system toolchain lacks them, run `./scripts/install-dev-tools.sh`. On Fedora it unpacks matching RPMs into `.tools/rust-components` (no `sudo`); it does not alter system packages or the global toolchain.

On another Fedora machine, missing packages can be installed manually (not done by this project, and requires the user's own approval):

```text
sudo dnf install gcc pkgconf-pkg-config libxkbcommon-devel mesa-libGL-devel \
  libX11-devel libxcb-devel libXcursor-devel libXi-devel libXrandr-devel \
  wayland-devel fontconfig-devel
```

The exact package set depends on the desktop and whether wayland/x11/glow features are enabled. Report missing prerequisites rather than silently changing the system.

For formatting/lint components, Fedora provides `rustfmt` and `clippy` packages in many releases. This project installs them project-locally when needed and does not change the system toolchain.

## 2. Project-local Cargo state

Always use the repository-local Cargo cache and target directory:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
```

The helper does this for you and adds `.tools/rust-components/usr/bin` to `PATH` when present:

```bash
./scripts/local-cargo check --workspace --all-targets
./scripts/local-cargo test --workspace
```

Never modify global Cargo configuration or global toolchains as part of a project change. `.cargo-home/`, `.tools/` and `target/` are ignored.

## 3. Running the application

```bash
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

For a disposable runtime (strongly recommended for UI work):

```bash
PCC_CONFIG_DIR="$PWD/target/manual-dev/config" \
PCC_DATA_DIR="$PWD/target/manual-dev/data" \
./target/debug/personal-command-center
```

After the first build, the binary is at `target/debug/personal-command-center`. Use `--release` for daily use; debug builds are large and slower to start.

The CLI accepts `--help` and `--version` without opening a window.

To build and install a desktop package for testing, see [INSTALLATION.md](INSTALLATION.md). Build staging lives in the ignored `dist/` directory. Never install into the real user profile during development.

### Environment overrides

- `PCC_CONFIG_DIR`: absolute root for `config.toml`.
- `PCC_DATA_DIR`: absolute root for database, backups, attachments, journal/label/full-data exports, update cache and window state.

Default Linux roots come from `directories::ProjectDirs`:

```text
~/.config/personal-command-center
~/.local/share/personal-command-center
```

Tests must not use the real roots. Use `Database::open_in_memory()` for pure domain/storage tests or `target` temp directories for file tests.

## 4. Verification

Run:

```bash
./scripts/verify.sh
```

Before the first full verification on a machine lacking the components:

```bash
./scripts/install-dev-tools.sh
```

The script:

1. runs `cargo fmt --check`;
2. runs `cargo check --workspace --all-targets`;
3. runs `cargo clippy --workspace --all-targets -- -D warnings`;
4. runs `cargo test --workspace`.

The current verification passes formatting, check, clippy and **172 tests**.

Tests must stay inside the repository. They currently write only under `target/`:

- file-backed integration tests use Cargo's `CARGO_TARGET_TMPDIR`;
- unit tests use `target/test-tmp` and clean up;
- autostart tests inject a temp directory, never the real XDG autostart folder.

## 5. Source map

```text
crates/core
  src/config.rs          AppConfig, ConfigStore, normalization, tests
  src/paths.rs           AppPaths discovery, XDG and overrides
  src/modules.rs         module and widget registry
  src/error.rs           PccError
crates/tasks
  src/ids.rs             typed UUID ids
  src/models.rs          task entities, enums, filters, drafts
  src/saved_views.rs     saved view model/filter mapping
  src/dates.rs           week bounds and recurrence arithmetic
  src/repository.rs      TaskRepository port
  src/service.rs         validation, CRUD, completion/recurrence, saved views
crates/life
  src/goals.rs           goals, milestones, task links, progress
  src/calendar.rs        events, recurrence, occurrences
  src/journal.rs         daily entries, tags, links, Markdown rendering
  src/projects.rs        projects, milestones, sessions, task links
  src/wellness.rs        routines, schedules, logs
  src/kitchen.rs         ingredients, recipes, units, scaling, multi-recipe meal plan, shopping
  src/reminders.rs       reminder schedules, due rules, completion logs
  src/inventory.rs       items, low stock, maintenance
crates/storage
  src/database.rs        SQLite ownership, pragmas, migrations entry, backup, integrity
  src/migrations.rs      versioned SQL (1–15)
  src/sqlite_task_repository.rs
  src/sqlite_goal_repository.rs
  src/sqlite_calendar_repository.rs
  src/sqlite_journal_repository.rs
  src/sqlite_project_repository.rs
  src/sqlite_wellness_repository.rs
  src/sqlite_kitchen_repository.rs
  src/sqlite_reminder_repository.rs
  src/sqlite_inventory_repository.rs
  tests/                 end-to-end storage/service tests
crates/integrations
  src/ai.rs              provider/tool/credential contracts
  src/ai_http.rs         explicit HTTP chat + in-memory credential fallback
  src/git.rs             read-only local Git inspection
  src/autostart.rs       managed XDG entry
crates/updates
  src/github.rs          GitHub release query, checksums, verified download
  src/install.rs         layout detection, archive validation, atomic install/rollback
  src/target.rs          target triple and asset names
  tests/update_flow.rs   localhost release-server end-to-end tests
crates/app
  src/main.rs            entry point
  src/app.rs             PccApp, caches, panel composition
  src/actions.rs         user mutations
  src/background.rs      backup/integrity/restore workers
  src/sound.rs           synthesized WAV sound engine, audio worker and player fallbacks
  src/github_backup_actions.rs scheduled GitHub backup worker, token and schedule
  src/project_wrapup.rs  project completion wrap-up modal
  src/data_export.rs     full local JSON export worker and sanitized bundle
  src/shortcuts.rs       global shortcuts
  src/dialogs.rs         modal orchestration
  src/toast.rs           operation toasts
  src/state.rs           runtime/UI state types
  src/update.rs          update phases, worker channels, install/rollback/restart
  src/theme.rs           palette and egui style
  src/ui.rs              reusable painted widgets and icon badge wiring
  src/ui/icons.rs        native Lucide-style vector icon painter
  src/task_editor.rs     task modal
  src/goal_editor.rs     goal/milestone modals
  src/calendar_editor.rs calendar event modal
  src/project_editor.rs  project/milestone modals
  src/session_editor.rs  project-session correction modal
  src/routine_editor.rs  wellness routine modal
  src/reminder_editor.rs reminder modal
  src/reminder_actions.rs reminder CRUD, completion and notification sweep
  src/kitchen_editors.rs kitchen modals
  src/inventory_editors.rs inventory modals
  src/inventory_label.rs quiet-zone QR preview and printable SVG label export
  src/saved_view_editor.rs saved-view modal
  src/organizer.rs       lists/categories modal
  src/search.rs          global search
  src/confirm.rs         destructive confirmation
  src/backup.rs          backup naming/discovery
  src/ai_actions.rs      explicit AI chat/job/credential actions and tool loop
  src/ai_tools.rs        descriptors, task shortcuts and approval plans
  src/ai_control.rs      full-app catalog, reads and confirmation-gated operations
  src/ai_control/        per-module AI operation modules
  src/voice_actions.rs   local microphone capture and ASR job
  src/ui.rs              command-deck backdrop, motion helpers and reusable widgets
  ../integrations/src/ai_credentials.rs  OS keyring credential store
  src/calendar_actions.rs, journal_actions.rs, goal_actions.rs, project_actions.rs,
  wellness_actions.rs, kitchen_actions.rs, inventory_actions.rs, saved_view_actions.rs
  src/views/             module views (home, planning, calendar, reminders, journal, projects,
                         wellness, kitchen, inventory, ai_panel, assistant, settings, shell);
                         settings/github_backup.rs holds the GitHub backup card
packaging/linux/         install.sh and uninstall.sh
assets/                  desktop icon
scripts/package-linux.sh release packaging
.github/workflows/       CI and tag-driven release
```

Do not move responsibilities across crates casually. In particular, UI code must not gain SQL access, and domain types must not depend on egui. The updater has a separate UI-independent crate so archive and installation safety can be tested without launching the desktop shell.

## 6. eframe/egui 0.38 API notes

This application uses eframe/egui 0.38, whose API differs from many older tutorials:

- Implement `eframe::App::ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`; there is no `update(&mut self, ctx, frame)` desktop hook.
- Panels are `egui::Panel::left/right/top`. Show with `.show(ui, ...)`. `CentralPanel::show(ui, ...)` takes the parent UI.
- The root UI has no margin; the app explicitly wraps central content in its own frame.
- Prefer `egui::Id::unique(...)`; `Id::new` is deprecated.
- The glow renderer and eframe persistence features are enabled in `crates/app/Cargo.toml` and `Cargo.toml`.
- Do not upgrade eframe casually. Recompile, review layout/window behavior and re-run the isolated smoke test whenever dependencies change.

## 7. Adding a feature (required workflow)

1. **Specify** the behavior, acceptance cases and safety constraints.
2. **Domain** — add types/validation/business logic in the owning crate, independent of UI.
3. **Storage** — add a repository trait method/operation, a new atomic migration, transactional implementation and error mapping.
4. **Service** — expose a validated application-service operation. UI and future AI tools call this.
5. **UI** — add the view/dialog, theme-aware controls, empty/loading/error states, confirmations where necessary.
6. **Tests** — domain/rule tests, storage tests, config/view-model pure tests, and a manual smoke test for UI.
7. **Docs** — update the module README, this guide where needed, status and AI context; add an ADR for architectural changes.
8. **Build/test** — run check and tests; run a launch smoke test with disposable runtime data.

Do not skip storage tests because “the UI worked”. Do not hide unfinished behavior behind a sample-data demo.

## 8. Database migration workflow

Append-only rule: an existing migration is immutable after release.

1. Add a new `Migration { version: N, name, sql }` to `MIGRATIONS`.
2. Start the SQL with `CREATE TABLE`/`ALTER TABLE` operations that work from the previous schema.
3. Update the schema details and migration log in [DATA_MODEL.md](DATA_MODEL.md).
4. Add a migration test that opens a database at version N−1, applies N, verifies data preservation and constraint behavior, and reopens idempotently.
5. For tables with user data, include backfill tests and careful default/null handling.
6. Never use `PRAGMA foreign_keys` changes inside a transaction.
7. Remember that SQLite cannot add some constraints retroactively without a table rebuild; design migrations accordingly.

Example storage test pattern:

```rust
let db = Database::open_in_memory()?;
let service = TaskService::new(SqliteTaskRepository::new(db.clone()));
let inbox = service.default_list()?;
// exercise the new repository/service operation and assert persisted state
```

For file-specific behavior (WAL, backup, separate connections), use a unique directory under `CARGO_TARGET_TMPDIR`.

## 9. Task domain extension pattern

- Entity/draft changes go in `pcc-tasks::models`.
- Validation and operations go through `TaskService`.
- The repository trait is the only storage boundary.
- Save operations must be transactional and preserve aggregate invariants.
- Task aggregate writes replace tags/subtasks atomically.
- Completion must use `save_completion(task, successor)` if recurrence can generate a successor.
- Filters are expressed once as `TaskFilter`; do not write ad-hoc SQL in UI.
- Adding a field to the task schema requires a migration, row mapping, insert/update parameters, tests and config/UI handling.

## 10. UI extension pattern

- Add a view module under `views/`.
- Implement methods on `PccApp` via `impl PccApp` in that module, or use pure view functions if the view should not own state.
- Register the module in `modules.rs` and dispatch it in `PccApp::render_current_view`.
- Use `ui::card`, `ui::card_title`, `ui::section_label`, `ui::primary_button`, `ui::pill`, `ui::empty_state`, `ui::slim_progress`, `ui::milestone_track`, `ui::icons::icon_badge` and the theme palette. Do not render raw icon glyphs as text.
- Do not hardcode arbitrary colors; use semantic palette fields.
- Use `on_hover_text` for shortcuts and non-obvious controls.
- Keep data fetching out of the per-frame painting path. Follow the cache-key pattern in `app.rs`:
  - increment `data_version` after mutations;
  - load summary when `summary_version` is stale;
  - load filtered tasks when the planning key changes;
  - keep search results keyed by query + data version.
- Background work pattern:
  - clone database/config handles;
  - spawn a named thread;
  - send `Result` through `mpsc`;
  - request repaint from the worker;
  - poll with `try_recv`;
  - join the handle on completion and on exit.
- No Tokio unless a real need is demonstrated. Do not hold the main SQLite connection while a user can interact.

## 11. Configuration extension

- Add fields to the appropriate config struct with serde defaults.
- Add normalization rules.
- Keep unknown ids intact.
- Do not store secrets.
- If a setting affects visual layout, decide explicitly between TOML and eframe/egui memory.
- Update `DATA_MODEL.md` and tests for load/save/normalization.

The eframe window/egui state is intentionally separate from config TOML. Do not attempt to merge it into AppConfig.

## 12. Background jobs and backups

- Backup uses a separate source connection for file-backed DBs; it stages a `.partial` file and verifies it.
- Integrity checks also use a separate connection for file DBs.
- Do not remove destination overwrite checks. A backup operation must never silently overwrite an existing file.
- Do not join a worker on the UI thread while it is still doing long work unless the application is exiting. Poll and show progress.
- On exit, config is flushed and workers are joined.
- Automatic startup backup is deliberate. Do not turn it into a background interval timer without updating docs/tests and considering locking/resource impact.

## 13. Autostart and startup test rules

- Default config: `launch_at_login = false`.
- Never test against the real `~/.config/autostart` path.
- Use `AutostartService::with_directory(temp_dir)`.
- Keep the managed marker and refusal behavior for unmanaged files.
- Hyprland configuration is copied by the user; this app only displays a snippet.
- Do not modify unrelated startup entries. Do not use sudo.

## 14. AI implementation rules (for Phase 6)

- Implement providers behind `AiProvider` and explicit user action.
- Never log secrets or pass them in config. Use the OS keyring (`secret-tool`) and session-only fallback.
- Implement tools behind `AiTool`; classify permissions, enforce them again server-side/in the tool and require UI confirmation for writes.
- No direct SQL.
- Do not add background requests, ambient telemetry or provider SDKs that make hidden calls.
- Add tests for permission and confirmation behavior, not just HTTP success.

## 15. Formatting and static analysis

```bash
./scripts/local-cargo fmt
./scripts/local-cargo fmt --check
./scripts/local-cargo clippy --workspace --all-targets -- -D warnings
```

The local wrapper finds the components installed by `scripts/install-dev-tools.sh`. The tree is formatted and warning-free under clippy. Do not suppress a warning without a written justification; do not report lint as passed if the component is missing.

## 16. Isolated launch smoke test

Use disposable paths:

```bash
PCC_CONFIG_DIR="$PWD/target/manual-dev/config" \
PCC_DATA_DIR="$PWD/target/manual-dev/data" \
./target/debug/personal-command-center
```

What to verify after a UI change:

- first launch reaches Home and can navigate all visible modules;
- task creation/editing/completion and deletion confirmation;
- Settings changes persist after a restart;
- global search and keyboard shortcuts;
- AI panel opens/collapses from a non-AI module;
- backup creation still reaches "success" and a second backup is not overwritten;
- no overlay blocks the window unexpectedly;
- window geometry and first-run maximize behave as expected;
- installed-package launch through the stable launcher;
- Settings → Updates check against the actual repository (v0.6.0 is the current published release);
- after a local package install in a disposable home, uninstall the package and confirm user data survived;
- close the app cleanly and check config save without logging errors.

Do not commit test data from `target/`.

## 17. Dependency policy and current versions

Defined central versions in workspace `Cargo.toml`:

- eframe/egui 0.38.1 (glow, x11, wayland, accesskit, clipboard, links, persistence, system fonts);
- rusqlite 0.44.0 (bundled SQLite, backup, cache);
- chrono 0.4.x (clock, serde, std; resolved 0.4.46);
- serde 1.0.230 with derive;
- toml 1.2.3+spec-1.1.0;
- uuid 1.29.3 (v4, serde);
- directories 6.0.0;
- thiserror 2.0.21;
- ureq 2.12.1 with rustls TLS for the explicit GitHub release update path;
- semver 1.0.28 for release version ordering;
- serde_json 1.0.x for GitHub release metadata;
- sha2 0.11.3 and hex 0.4.3 for SHA-256 verification;
- tar 0.4.47 and flate2 1.1.11 for safe package extraction;
- uuid 1.29.3 already provides staging-directory names.

Not present in this milestone:

- Tokio (still not needed; updater network work runs on explicit worker threads);
- AI SDKs or background network clients (the AI layer is contracts only);
- OS keyring via the system `secret-tool` CLI, with session fallback;
- Git libraries or GitHub clients;
- image/attachment handling libraries;
- egui_extras or charting crates.

`ureq` is restricted to the updater path. It does not imply an AI provider,
telemetry or a background service.

Rules:

- Add dependencies deliberately and document why.
- Prefer existing crate APIs over adding new crates for tiny helpers.
- Keep security-sensitive dependencies under review.
- Do not add a webview or JavaScript frontend.

## 18. Common pitfalls

- Do not call `self.navigate_to` or mutate UI state while a sensitive UI closure still borrows `self`; clone data or collect actions, then apply after the closure.
- Do not hold a `MutexGuard<Connection>` while doing long work.
- Do not use real XDG paths for tests.
- Do not enable autostart during UI smoke tests.
- Do not create fake sample data in production tables.
- Do not hardcode colors outside semantic theme use.
- Do not mark a planned feature as implemented because its page renders.
- Do not forget the backup `partial` cleanup/publish checks.
- Do not write API keys into config or test logs.
- Do not install into the real home directory during development; isolate `HOME`, `XDG_DATA_HOME`, `PCC_INSTALL_ROOT` and `PCC_BIN_DIR` under `target/`.
- Do not bypass `InstallLayout` detection, checksum verification or the install confirmation.
- Do not print or invent a release URL when no release exists; the source is the actual Cargo repository.
- Do not finish an update by destroying the old version; retain `previous`.

## 19. Packaging and update workflow

The distribution reference path is a versioned user-level tarball:

```bash
./scripts/package-linux.sh
(cd dist && sha256sum -c SHA256SUMS)
tar -xzf dist/pcc-0.6.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.6.0/install.sh
```

The installer creates the versioned application tree, `current`/`previous` links,
stable launcher, managed desktop entry and icon. It does not modify user data.
The uninstaller removes that managed desktop integration (including any managed
autostart entry) and leaves configuration, database, backups and attachments.

For development testing, always point the installer at disposable paths:

```bash
HOME="$PWD/target/install-test/home" \
XDG_DATA_HOME="$PWD/target/install-test/data" \
XDG_CONFIG_HOME="$PWD/target/install-test/config" \
PCC_INSTALL_ROOT="$PWD/target/install-test/home/.local/opt/pcc" \
PCC_BIN_DIR="$PWD/target/install-test/home/.local/bin" \
./dist/pcc-0.6.0/install.sh
```

The in-app flow is `Settings → Updates`:

1. explicit release check;
2. release notes and asset review;
3. explicit download with required `SHA256SUMS` verification;
4. explicit confirmation before installation;
5. staged extraction and atomic version switch;
6. retained previous version and after-exit restart.

The release source is derived from `env!("CARGO_PKG_REPOSITORY")`, which is the
actual GitHub remote. Releases **v0.4.0**, **v0.5.0** and **v0.6.0** are published; v0.6.0 is current.
Maintainers publish by bumping the package version, committing, and pushing a
matching `vX.Y.Z` tag. Coding agents must not push branches, tags or releases
unless the user explicitly asks.
A future additional channel (AppImage, RPM or Flatpak) must not weaken this
user-level reference path or bypass checksum/confirmation safeguards.

The lower-level end-to-end update tests use a localhost release server and cover
release discovery, download, checksum mismatch, extraction, install, previous
retention and rollback. The app has a restart-helper test. A live in-app update
against the published v0.6.0 GitHub release has not been exercised in this session.

After `./scripts/package-linux.sh`, run `./scripts/smoke-linux-package.sh`. It installs
the extracted package into disposable paths, validates the launcher/desktop
integration, removes managed integration and confirms that user data survives
uninstall. CI and the release workflow run the same smoke test.
