# Personal Command Center

A native, local-first desktop environment for daily life and engineering work. It connects tasks, goals, a calendar, wellness, cooking, electronics projects, journaling, inventory and an optional AI assistant inside one Rust application.

The project is intentionally **not** a generic dashboard and not a Notion clone. It is a modular personal system designed to grow over years without turning into a cloud account or a web wrapper.

## Current milestone

**Phase 0 is complete. Phase 1 foundation is implemented, with two explicit gaps:** one-click restore and custom keyboard-shortcut editing. Task management, the first working feature module, is functional and tested.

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
- AI assistant panel shell and provider/settings interfaces. **No network request is made and no API key is stored.**
- Opt-in XDG autostart setting, disabled by default. Only the application's own entry is managed.
- Settings, window geometry and dashboard/navigation layout persistence.
- Documentation intended for future coding agents.

Planned next, in order:

1. Safe one-click restore with a pre-restore safety backup and explicit confirmation.
2. Goals and milestones in Planning.
3. Markdown journal.
4. Projects, read-only Git integration and the focused project timer.
5. Calendar, wellness, kitchen, inventory and the remaining integrations described in [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md).

The complete, honest checklist lives in [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

## Quick start

Requirements:

- Rust 1.95 or newer (this repository was built with Rust 1.100.1).
- Linux with a graphical session (X11 or Wayland).
- A C compiler and the usual X11/Wayland/OpenGL development libraries.
- No webview, Node.js, database server, account or network connection is required at runtime.

Use **project-local Cargo storage**. Do not rely on a global `CARGO_HOME`:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
cargo run -p pcc-app --bin personal-command-center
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

Run all quality gates (current environment has no `rustfmt` or `clippy`; the script reports those as skipped rather than installing them):

```bash
./scripts/verify.sh
```

The verified test suite for this milestone contains **44 tests**.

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
| Autostart entry (opt-in) | `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop` |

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
- GitHub and Git integrations are not implemented yet. The first Git milestone is read-only by design.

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
- `rustfmt` and `clippy` components are not installed in this environment. They were not installed automatically. `./scripts/verify.sh` checks for them and reports them as skipped; a machine with the components should run `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` before release.
- The optimized release build also completed successfully.
- The application was launched in an X11 session against disposable data, and Home, Planning, Settings, task creation, global search, AI panel, dark/light themes and maximized first launch were verified. No startup or desktop configuration on the host was changed.

## License

MIT. See [LICENSE](LICENSE).
