# Personal Command Center

A native, local-first desktop environment for daily life and engineering work. It connects tasks, goals, a calendar, wellness, cooking, electronics projects, journaling, inventory and an optional AI assistant inside one Rust application.

The project is intentionally **not** a generic dashboard and not a Notion clone. It is a modular personal system designed to grow over years without turning into a cloud account or a web wrapper.

## Current milestone

**Phase 0 is complete. Phase 1 foundation is implemented, with two explicit gaps:** one-click restore and custom keyboard-shortcut editing. Task management, the first working feature module, is functional and tested. V1 also has a user-level Linux installation and an explicit, checksum-verified in-app update flow. No GitHub release has been published yet.

Implemented now:

- Native Rust workspace with a clear dependency direction.
- egui/eframe desktop shell with a persistent sidebar, top bar and optional collapsible AI panel.
- Dark theme by default, light theme, accent colors and density settings.
- Configurable module visibility, module order and dashboard widget order/width/visibility.
- Home dashboard with Quick capture, Today's tasks, Upcoming and Task overview.
- Functional task management: daily/weekly views, priorities, due dates, completion history, recurring tasks, notes, tags, custom lists, categories, filters, search, subtasks and task editing.
- SQLite storage with versioned migrations, foreign keys, transactions and UUID identifiers.
- Local backup creation through SQLite's backup API, integrity checking and automatic startup backups.
- Global search (`Ctrl+K`).
- AI assistant panel shell and provider/settings interfaces. **No AI network request is made and no API key is stored.**
- Opt-in XDG autostart setting, disabled by default. Only the application's own entry is managed, and installed builds point it at the stable launcher so updates do not break login startup.
- Settings, window geometry and dashboard/navigation layout persistence.
- Versioned Linux distribution with a user-level installer, launcher, menu entry, icon and preserving uninstall. No `sudo` is required.
- In-app update card in Settings: explicit GitHub release checks, release notes, download, SHA-256 verification, confirmation before installation, atomic version switching, retained previous version, rollback and restart. Development/source builds cannot self-replace.
- Project-local `rustfmt`/`clippy` bootstrap, CI verification and a tag-driven GitHub release workflow.
- Documentation intended for future coding agents.

Planned next, in order:

1. Safe one-click restore with a pre-restore safety backup and explicit confirmation.
2. Goals and milestones in Planning.
3. Markdown journal.
4. Projects, read-only Git integration and the focused project timer.
5. Calendar, wellness, kitchen, inventory and the remaining integrations described in [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md).

The distribution and update path is documented in [docs/INSTALLATION.md](docs/INSTALLATION.md). It is the reference guide for building, installing, launching, updating and uninstalling PCC.

The complete, honest checklist lives in [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

## Quick start

Requirements:

- Rust 1.95 or newer (this repository was built with Rust 1.100.1).
- Linux with a graphical session (X11 or Wayland).
- A C compiler and the usual X11/Wayland/OpenGL development libraries.
- No webview, Node.js, database server or account is required. Ordinary functionality is local and works offline; only an explicit update check or download uses the network.

Use **project-local Cargo storage**. Do not rely on a global `CARGO_HOME`:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
cargo run -p pcc-app --bin personal-command-center
```

For development checks, install matching `rustfmt`/`clippy` locally if the
toolchain lacks them:

```bash
./scripts/install-dev-tools.sh
```

Or use the helper:

```bash
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

Build a release binary:

```bash
./scripts/local-cargo build --release -p pcc-app
./target/release/personal-command-center
```

Install it as a user-level desktop application:

```bash
./scripts/package-linux.sh
tar -xzf dist/pcc-0.1.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.1.0/install.sh
```

This installs the launcher at `~/.local/bin/personal-command-center`, adds the
application menu entry and icon, and keeps user data separate. See
[docs/INSTALLATION.md](docs/INSTALLATION.md) for release verification, update,
rollback, custom paths and uninstall.

Run all quality gates:

```bash
./scripts/verify.sh
```

The verified test suite for this milestone contains **59 tests**. The repository
has no published GitHub releases yet, so the in-app update check correctly
reports that no releases are available.

After building a package, exercise the installer/uninstaller without touching
the real profile:

```bash
./scripts/smoke-linux-package.sh
```

`--help` and `--version` work without opening a window:

```bash
./target/debug/personal-command-center --version
```

## Where your data lives

The application only writes to its own XDG directories. On Linux:

| Purpose | Default path |
| --- | --- |
| Configuration | `$XDG_CONFIG_HOME/personal-command-center/config.toml` (normally `~/.config/...`) |
| Database | `$XDG_DATA_HOME/personal-command-center/pcc.sqlite3` (normally `~/.local/share/...`) |
| Backups | `.../personal-command-center/backups/` |
| Managed attachments | `.../personal-command-center/attachments/` |
| Window/egui state | `.../personal-command-center/window-state.ron` |
| Update download cache | `.../personal-command-center/updates/` |
| Autostart entry (opt-in) | `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop` |
| Installed application | `~/.local/opt/pcc/` (current and previous versions) |
| Stable launcher | `~/.local/bin/personal-command-center` |
| Menu entry and icon | `~/.local/share/applications/`, `~/.local/share/icons/hicolor/scalable/apps/` |

For isolated development and testing, use absolute overrides:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

`PCC_CONFIG_DIR` and `PCC_DATA_DIR` must be absolute. They let a developer run against disposable data without touching real application data. Settings and window geometry are intentionally persisted; the first launch creates the default Inbox list, but no sample tasks, recipes or projects.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open global search |
| `Ctrl+Shift+N` | Create a new task |
| `Ctrl+J` | Toggle the AI assistant panel |
| `Ctrl+,` | Open Settings |
| `Ctrl+1` … `Ctrl+9` | Open the first nine visible modules in sidebar order |
| `Ctrl+Enter` | Save while the task editor is open |
| `Esc` | Close the active dialog or search |

Shortcuts are fixed in this milestone. Their display lives in Settings → Keyboard shortcuts. Customization is tracked as a later refinement.

## AI and privacy boundaries

- The AI panel exists, but provider networking is scheduled for Phase 6. This build makes **zero** AI network requests, including in the background.
- Provider preferences are stored in TOML; API keys are deliberately absent from configuration, logs and source.
- Future providers must implement the contracts in `pcc-integrations`. AI tools will use application services, never SQLite directly.
- Read-only AI operations must be permissioned; writes require confirmation; deletes require explicit confirmation.
- Repository-management Git and GitHub integrations are not implemented yet. The first Git milestone is read-only by design. The separate update feed uses GitHub Releases only for explicit application updates.

## Install, update and uninstall

- **Install:** build the package or download a published release, verify
  `SHA256SUMS`, extract, and run `install.sh`. No administrator privileges are
  required.
- **Update:** open **Settings → Updates**, check explicitly, review release
  notes, download, and approve installation. The package is SHA-256 verified,
  the old version is retained, and PCC restarts into the new version.
- **Rollback:** when a previous version is retained, use **Restore `<version>`**
  in the Updates card; it asks for confirmation and restarts.
- **Uninstall:** run `~/.local/opt/pcc/current/uninstall.sh`. Managed launcher,
  menu, icon and autostart integration are removed. Your database,
  configuration, backups and attachments remain.
- **No release yet:** the actual GitHub repository has no tags or releases. The
  update card says so; it does not pretend to update from an invented URL.

The full guide is [docs/INSTALLATION.md](docs/INSTALLATION.md).

## Project documentation

Read in this order:

1. [docs/AI_CONTEXT.md](docs/AI_CONTEXT.md) — the entry point for future coding agents.
2. [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) — what is really implemented.
3. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crates, boundaries, threads and UI shell.
4. [docs/DATA_MODEL.md](docs/DATA_MODEL.md) — schema, configuration and backup format.
5. [docs/DEVELOPMENT_GUIDE.md](docs/DEVELOPMENT_GUIDE.md) — build/test workflows and extension recipes.

Also available:

- [docs/PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)
- [docs/MODULE_REGISTRY.md](docs/MODULE_REGISTRY.md)
- [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md)
- [docs/decisions/](docs/decisions/) — architectural decision records
- [docs/modules/](docs/modules/) — a README for every main module
- [AGENTS.md](AGENTS.md) — operating rules for coding agents

## Verification environment

- Fedora Linux, Rust 1.100.1, Cargo 1.100.1, edition 2024.
- Linux prerequisites were already present: X11, Wayland, xkbcommon, OpenGL/EGL, pkg-config, linker and fontconfig.
- The project-local `scripts/install-dev-tools.sh` unpacked matching Fedora `rustfmt` and `clippy` RPMs into `.tools/rust-components` (ignored by Git) because `sudo` was not available non-interactively. No system package or global toolchain was changed. `./scripts/verify.sh` now runs `cargo fmt --check`, `cargo check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- `cargo fmt --check` and clippy pass with zero warnings. The workspace tests are **59 passed, 0 failed**. The release build and the Linux release package build pass.
- The application was launched in an X11 session against disposable data, and Home, Planning, Settings, task creation, global search, AI panel, dark/light themes and maximized first launch were verified. The installed package's launcher, desktop entry and icon were validated; a package installation/uninstallation test confirmed that user data survives. Settings → Updates was checked against the real GitHub repository, which currently has no releases.
- No startup or desktop configuration on the host was changed.

## License

MIT. See [LICENSE](LICENSE).
