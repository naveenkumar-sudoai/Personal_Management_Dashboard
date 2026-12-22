# Implementation status

Last updated: 2026-12-23 (Asia/Kolkata)

Target version: 0.1.0. Configuration schema: 1. SQLite schema: 1.

This file is deliberately blunt. A feature is **Done** only when it is implemented, user-accessible, validated and covered by appropriate tests. Shells and contracts are labelled as such.

## Milestone summary

| Milestone | Status |
| --- | --- |
| Phase 0 — environment and toolchain inspection | Done |
| Phase 1 — native application foundation | Mostly done; restore and custom shortcuts remain |
| Functional task management (first Phase 2 module) | Done for the documented task scope |
| Goals and milestones | Not started |
| Journal, calendar, wellness, kitchen, projects, inventory | Not started |
| AI networking and tools | Not started (contracts + shell only) |
| Git/GitHub integration | Not started |
| Cloud/mobile sync | Not started; intentionally out of scope |

## Phase 0 — environment

- Workspace was empty except for an existing three-line `README.md` and a Git repository; the README was inspected and then replaced with project documentation. No other pre-existing project files were present.
- Rust `1.100.1`, Cargo `1.100.1`, edition 2024 selected.
- Linux build prerequisites found: X11, Wayland client, xkbcommon, OpenGL/EGL, pkg-config, linker, fontconfig.
- No `sudo`, system-package installation, toolchain installation, desktop-configuration edit or external repository access was used.
- `rustfmt` and `clippy` components are absent. They were not installed. `./scripts/verify.sh` skips them and reports that fact.
- Project-local Cargo storage is established via environment variables and `scripts/local-cargo`; `.cargo-home/` and `target/` are ignored.

## Phase 1 — foundation

| Requirement | Status | Notes |
| --- | --- | --- |
| Cargo workspace | Done | `core`, `tasks`, `storage`, `integrations`, `app`; no cycles. |
| Native window | Done | eframe/egui with glow renderer. First run maximizes when no stored geometry exists. |
| Navigation sidebar | Done | Persistent; user-configurable visibility and order; essential modules cannot be hidden. |
| Main content framework | Done | Module registry-driven dispatch; planned modules get honest planned pages. |
| Home dashboard | Done for implemented widgets | Quick capture, Today's tasks, Upcoming, Task overview. All planned widgets are registered but disabled. |
| Configurable dashboard | Done | Enable/disable available widgets, choose half/full width, reorder. |
| Collapsible AI panel | Done as a shell | Opens from any module; configured provider metadata; no network. |
| Settings | Done | Appearance, navigation, dashboard, AI preferences, startup, data/backups, shortcuts, about. |
| Theme system | Done | Dark default, light, five accents, comfortable/compact density. |
| Module registry | Done | Names, descriptions, icons, order, default visibility, essential flag, status and phase. |
| SQLite initialization | Done | Project-local file; foreign keys on; WAL for file DBs; busy timeout. |
| Versioned migrations | Done | `schema_migrations`; append-only list; migration test coverage. |
| Configuration storage | Done | Atomic TOML save, corruption protection, newer-schema refusal, normalization. |
| Settings persistence | Done | Debounced auto-save; saved on exit; malformed existing files protected. |
| Window geometry persistence | Done | eframe RON state under the data directory; launch smoke-tested. |
| Backup/export foundation | Partially done | Automatic and manual backup with verification. **Automated restore is not implemented.** SQLite files are the export format. |
| Data integrity checks | Done | Background SQLite `integrity_check`; separate connection for file DBs. |
| Global search | Done | Tasks and visible modules. |
| Keyboard shortcuts | Done, fixed | `Ctrl+K`, `Ctrl+Shift+N`, `Ctrl+J`, `Ctrl+,`, `Ctrl+1..9`, `Ctrl+Enter`, `Esc`. Editing them is not implemented. |
| Startup setting | Done | Application-owned XDG entry only; disabled by default; protects unmanaged files; Hyprland snippet is copy-only. |
| Documentation set | Done | README, AGENTS, architecture, data model, status, plan, AI context, ADRs, module READMEs. |
| Observability/error UX | Done | Toasts, inline form errors, fatal screen with Retry/Quit, preserved config errors. |

### Backup gap — explicit

Implemented:

- `Database::backup_to` using SQLite's backup API.
- Separate read connection for file-backed source databases.
- `.partial` staging + integrity verification + atomic publish.
- Refusal to overwrite an existing backup.
- Manual "Back up now" button and automatic-at-startup backup with a 24-hour default interval.
- Background worker so the UI is not blocked.

Not implemented:

- Selecting a backup and restoring it.
- A pre-restore safety-backup workflow.
- Restart/conflict semantics for restore.

Manual restore is possible while the application is closed. A one-click restore is the next recommended task. The Settings UI and README do not pretend otherwise.

## Functional task module

This module belongs to the Phase 2 roadmap but was implemented as the first working feature.

| Requirement | Status |
| --- | --- |
| Tasks independent of daily/weekly record types | Done |
| Daily, weekly and custom-list views | Done (fixed filters; saved user-defined custom views are not implemented) |
| Priorities | Done |
| Due dates | Done with validation and quick controls |
| Completion and history | Done |
| Recurring tasks | Done for none/daily/weekly/monthly; month-end drift caveat documented |
| Categories, tags | Done; categories managed explicitly, tags created through task editing |
| Subtasks | Done in editor and task aggregate |
| Notes | Done |
| Search/filtering | Done in Planning and globally |
| Custom task lists | Done, with rename/recolor and protected default Inbox |
| Delete confirmation | Done for tasks; lists/categories use inline confirmation |
| Goals/milestones | Not implemented |
| Saved custom views | Not implemented |

Storage/service guarantees:

- Tag/subtask replacements and completion + recurrence successor are transactional.
- Unique partial index prevents duplicate successor generation.
- Foreign keys enforce list/category/source integrity.
- Service validation produces user-facing errors.
- Recurring task completion is idempotent if the same task is completed twice without reopening.
- Reopening a completed task does not delete an already scheduled successor.

## Automated verification (this milestone)

Commands (project-local Cargo environment):

```bash
./scripts/local-cargo check --workspace --all-targets
./scripts/local-cargo test --workspace
```

Results observed:

- `cargo check --workspace --all-targets`: passed, no warnings.
- `cargo build --release -p pcc-app`: passed; optimized binary produced at `target/release/personal-command-center`.
- `cargo test --workspace`: **44 passed, 0 failed**:
  - `pcc-app`: 4
  - `pcc-core`: 11
  - `pcc-integrations`: 7
  - `pcc-storage` database/backup integration: 4
  - `pcc-storage` task workflow integration: 8
  - `pcc-tasks`: 10
- `cargo fmt --check`: **not runnable**, `rustfmt` is not installed.
- `cargo clippy --workspace --all-targets -- -D warnings`: **not runnable**, `clippy` is not installed.
- `./scripts/verify.sh` exists and reports both missing tools as skipped, never installs them.

Manual X11 smoke test against disposable data under `target/`:

- fresh launch and initial maximize;
- Home;
- Planning;
- create task through the editor (Ctrl+Shift+N, title, Ctrl+Enter);
- Settings and lower settings sections;
- light theme in an isolated config;
- global search (Ctrl+K) and task result;
- AI panel (Ctrl+J);
- automatic backup with integrity-verified output;
- config and window-state persistence.

The UI smoke test is not a substitute for automated UI tests. There is no UI automation framework in this milestone.

## Outstanding issues / known limitations

1. Automated backup restore is missing; manual restore requires closing the app.
2. Keyboard shortcuts are not user-configurable.
3. Monthly recurrence can drift after a short month because there is no series anchor yet.
4. Goals, saved custom task views and every planned module are unimplemented.
5. AI networking, API credential UI and AI tool execution are unimplemented.
6. Git/GitHub integration and the project timer are unimplemented.
7. No JSON export, encrypted database, attachment import or mobile sync.
8. No UI automation tests; UI behavior is smoke-tested and all non-UI logic has unit/integration coverage.
9. `rustfmt` and `clippy` are unavailable in the current environment; formatting/lint gates must be run where those components exist.
10. Debug builds are large; use `--release` for daily use.

## Next recommended task

Implement safe backup restore first, using the suggested restart-marker approach in [AI_CONTEXT.md](AI_CONTEXT.md). It is the only remaining Phase 1 reliability gap. After that, implement Goals and milestones and then the Markdown journal per the roadmap.

## Exact build and run commands

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
cargo build -p pcc-app
cargo run -p pcc-app --bin personal-command-center
```

Or with the helper:

```bash
./scripts/local-cargo build -p pcc-app
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

Run the application against disposable data during development:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

## Handoff state

- The application builds and runs.
- The working feature is Tasks, reachable from Planning and through Quick capture/global search.
- No feature outside the scope above should be described as implemented.
- Keep the architecture and file boundaries in [ARCHITECTURE.md](ARCHITECTURE.md); do not rewrite it casually.
- Update this file and [AI_CONTEXT.md](AI_CONTEXT.md) after the next milestone.
