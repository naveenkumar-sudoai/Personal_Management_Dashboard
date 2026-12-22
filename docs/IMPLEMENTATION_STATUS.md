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
| V1 development, Linux packaging and in-app updates | Done; no GitHub release published yet |
| Goals and milestones | Not started |
| Journal, calendar, wellness, kitchen, projects, inventory | Not started |
| AI networking and tools | Not started (contracts + shell only) |
| Git/GitHub integration | Not started |
| Cloud/mobile sync | Not started; intentionally out of scope |

## Phase 0 — environment

- Workspace was empty except for an existing three-line `README.md` and a Git repository; the README was inspected and then replaced with project documentation. No other pre-existing project files were present.
- Rust `1.100.1`, Cargo `1.100.1`, edition 2024 selected.
- Linux build prerequisites found: X11, Wayland client, xkbcommon, OpenGL/EGL, pkg-config, linker, fontconfig.
- No `sudo`, system-package installation, global toolchain installation, or desktop-configuration edit was used.
- On the follow-up development/distribution pass, `rustfmt` and `clippy` were installed **project-locally** from matching Fedora RPMs into `.tools/rust-components` via `scripts/install-dev-tools.sh`. `sudo` required a password and was not usable non-interactively; no system package was changed. `./scripts/verify.sh` now runs both tools and reports success.
- Project-local Cargo storage is established via environment variables and `scripts/local-cargo`; `.cargo-home/`, `target/`, `dist/` and `.tools/` are ignored.
- The actual GitHub remote was inspected: `naveenkumar-sudoai/Personal_Management_Dashboard`. It has no tags and no published releases. No tag, release or push was created.
- Git checkpoints were created for the V1 baseline, formatting/tooling, and the distribution/update work.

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
| Settings | Done | Appearance, navigation, dashboard, AI preferences, startup, data/backups, updates, shortcuts, about. |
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

## V1 development, Linux packaging and in-app updates

| Requirement | Status | Notes |
| --- | --- | --- |
| Rust formatting and lint components | Done | `rustfmt` 1.11.0 and `clippy` 0.1.100 available project-locally; full format/clippy gates pass. |
| Git checkpoint | Done | Existing V1 committed before distribution work; tooling and final implementation have separate commits. |
| Protective ignore rules | Done | Databases, SQLite sidecars, credentials, local backups, generated packages and build/tool directories are ignored. |
| User-level package format | Done | Versioned `.tar.gz` plus `SHA256SUMS`; installs to `~/.local/opt/pcc` by default. |
| Install/uninstall process | Done | No `sudo`; tested in a disposable home; reinstall uses `--force`; uninstall removes managed integration and preserves application data. |
| Desktop launcher and menu | Done | Stable launcher symlink, managed application menu entry and scalable icon; `desktop-file-validate` passes. |
| Version information | Done | Binary `--version`, package `VERSION`, SemVer tags, Settings current version and release version. |
| Update source | Done and currently empty | Derived from the Cargo package repository, which points at the actual GitHub remote. No releases exist yet. |
| Update check and release notes | Done | Explicit Settings action; shows version, date, notes, asset and checksum availability; a real check reports no releases. |
| Download and checksum verification | Done | HTTPS download, required `SHA256SUMS`, SHA-256 check, partial-file cleanup and size checks. |
| User approval | Done | Download is explicit; a confirmation dialog appears before installation. |
| Safe replacement and previous version | Done (lower-level flow tested) | Staged extraction, path/link rejection, validation, atomic symlink switch, retained version and rollback. |
| Restart | Done (helper tested) | New binary starts only after the old process exits. |
| Development-build protection | Done | Source/target builds can check metadata but cannot self-replace. |
| Autostart survives updates | Done | Installed builds use the stable launcher; existing managed autostart entries are refreshed at startup. |
| Release publication workflow | Implemented, not run | GitHub Actions verifies, packages and publishes when a maintainer pushes a matching `v*` tag. |
| AppImage / RPM / Flatpak | Not implemented | AppImage was considered; the versioned tarball is the V1 reference path. See ADR 0010. |

The GitHub repository still has zero releases. The absence is shown honestly in Settings; the
update system does not use an invented URL or claim that an update exists. A complete
installation from a real published GitHub release and its live restart were therefore not
exercised. The release-check, download, checksum, extraction, install, rollback and restart
helpers have automated or disposable-environment coverage.

## Automated verification (this milestone)

Commands (project-local Cargo environment):

```bash
./scripts/install-dev-tools.sh
./scripts/verify.sh
./scripts/package-linux.sh
```

Results observed:

- `cargo fmt --check`: passed.
- `cargo check --workspace --all-targets`: passed, no warnings.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: **59 passed, 0 failed**:
  - `pcc-app`: 5
  - `pcc-core`: 11
  - `pcc-integrations`: 8
  - `pcc-storage` database/backup integration: 4
  - `pcc-storage` task workflow integration: 8
  - `pcc-tasks`: 10
  - `pcc-updates` unit: 10
  - `pcc-updates` update-flow integration: 3
- `cargo build --release -p pcc-app`: passed; optimized binary at `target/release/personal-command-center`.
- `./scripts/package-linux.sh`: passed; produced `dist/pcc-0.1.0-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS`; `sha256sum -c` passed.
- `./scripts/smoke-linux-package.sh`: passed; it verifies the archive, a disposable install with spaces in paths, launcher behavior, desktop validation, managed autostart cleanup, uninstall data preservation and refusal to overwrite a foreign menu entry.
- The updater integration tests use a localhost release server to exercise release parsing, download, SHA-256 mismatch rejection, unsafe-path rejection, extraction, atomic install, previous-version retention and rollback.
- A disposable-home manual install validated the launcher, managed desktop entry (`desktop-file-validate` passed), icon, app launch and uninstall. A sentinel data file and config file survived install and uninstall.
- The final package smoke test confirmed that uninstall removes managed integration, including a managed autostart entry, while preserving user data. A separate case verifies the installer refuses to overwrite a foreign menu entry.
- Installer paths containing spaces passed desktop validation and launcher execution. An unmanaged desktop entry was refused and left unchanged.
- A synthetic 0.2.0 package install verified the manual version switch, retained 0.1.0 in `versions/` and as `previous`, and preserved user data; a repeat install of the same version without `--force` was refused.
- Autostart tests prove managed login entries are moved from a version-pinned executable to the stable `current` launcher and that unmanaged entries remain untouched.
- Settings → Updates was exercised from an installed layout against the real repository. The check completed and reported no published releases, matching the actual GitHub state.
- The installed Updates card displayed a retained recovery version and opened its confirmation dialog. A managed autostart entry was observed being refreshed from a version-pinned path to the stable `current` launcher at startup.
- A full GitHub release and live in-app replace/restart was not performed because none exists and nothing was pushed.
- No system package was installed, no global toolchain was changed and no host startup/desktop configuration was modified.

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
- config and window-state persistence;
- installed release launch through the stable launcher;
- Settings → Updates check against the real repository (no releases).

The UI smoke test is not a substitute for automated UI tests. There is no UI automation framework in this milestone.

## Outstanding issues / known limitations

1. Automated backup restore is missing; manual restore requires closing the app. This remains the largest Phase 1 reliability gap.
2. Keyboard shortcuts are not user-configurable.
3. Monthly recurrence can drift after a short month because there is no series anchor yet.
4. Goals, saved custom task views and every planned module are unimplemented.
5. AI networking, API credential UI and AI tool execution are unimplemented.
6. Repository-management Git/GitHub integration (read-only) and the project timer are unimplemented. The GitHub Releases update feed is separate and implemented.
7. No JSON export, encrypted database, attachment import or mobile sync.
8. No UI automation tests; UI behavior is smoke-tested and non-UI logic has unit/integration coverage.
9. The repository has **no published GitHub releases**, so the in-app path cannot yet offer a real update. The release workflow, update source, checksum handling, installer and update crate are implemented and tested, but a live end-to-end GitHub update and restart were not performed.
10. The V1 package is Linux GNU x86_64 and relies on system graphics/windowing/font libraries; it is not an AppImage, RPM or Flatpak. The updater code recognises aarch64 GNU Linux, but the release workflow only builds x86_64.
11. SHA-256 verification detects archive corruption/tampering but is not an independent signature. No release-signing key is configured.
12. Automatic installation is intentionally disabled for source/development builds; users must install a release package first.
13. Debug builds are large; use `--release` for daily use.

## Next recommended task

Implement safe backup restore first, using the suggested restart-marker approach in [AI_CONTEXT.md](AI_CONTEXT.md). It is the only remaining Phase 1 reliability gap. After that, implement Goals and milestones and then the Markdown journal per the roadmap. The distribution/update path is now documented in [INSTALLATION.md](INSTALLATION.md); publishing the first tagged GitHub release is a maintainer action after the commit.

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

Build the installable package and install it for the current user:

```bash
./scripts/package-linux.sh
tar -xzf dist/pcc-0.1.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.1.0/install.sh
```

Run the application against disposable data during development:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

Install/update/uninstall details are in [INSTALLATION.md](INSTALLATION.md).

## Handoff state

- The application builds and runs, and the V1 packages/installs as a user-level desktop application.
- The working feature is Tasks, reachable from Planning and through Quick capture/global search.
- In-app updates are explicit, checksum-verified, confirmation-gated and retain/restore the previous version. No GitHub release exists yet, and nothing was pushed.
- The working feature set and the remaining gaps above are the exact truth for this checkpoint.
- No feature outside the scope above should be described as implemented.
- Keep the architecture and file boundaries in [ARCHITECTURE.md](ARCHITECTURE.md); do not rewrite it casually.
- Update this file and [AI_CONTEXT.md](AI_CONTEXT.md) after the next milestone.
