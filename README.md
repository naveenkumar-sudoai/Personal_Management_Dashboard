# Personal Command Center

A native, local-first desktop environment for daily life and engineering work. It connects tasks, goals, a local calendar, journaling, projects with read-only Git awareness, wellness routines, kitchen records, inventory and an optional explicit AI chat inside one Rust application.

Personal Command Center is **not** a generic dashboard, a Notion clone or a web wrapper. Data lives in local SQLite, preferences in local TOML, and ordinary functionality works offline without an account or API key.

## Current state — 0.3.8

This is a working multi-module development release, not a claim that every idea in the roadmap is finished. SQLite schema version is **13**; configuration schema version is **5**.

Implemented and tested:

- **Foundation** — Rust 2024 workspace, egui/eframe desktop shell, dark/light themes, five accents, configurable sidebar and Home dashboard, responsive layout, toasts, global search, configurable global keyboard shortcuts, fatal-data recovery screen and window-state persistence. The shell uses a command-deck visual language with a dot-grid workspace backdrop, radar brand mark, technical monospace labels, animated navigation/filter selection, page fades and animated toasts. Home uses a bento layout with a large project hero, dense metric tiles and compact empty states; the AI assistant is a slim drawer with a gear popover and inline composer.
- **Planning** — tasks, lists, categories, shared tags, priorities, due dates, subtasks, notes, search, daily/weekly/overdue/completed/custom-list views, recurring tasks with duplicate-safe successors, saved custom task views, bulk complete/reopen/delete, and tag rename/delete/migration.
- **Goals** — short/long-term goals, milestones, active/completed/archived states, target dates, task links and weighted progress.
- **Calendar** — independent local events, all-day or timed entries, daily/weekly/monthly recurrence, month/week/day views, navigation, recurrence-end dates, optional in-app reminder lead times, and open task due dates displayed automatically alongside events.
- **Journal** — one Markdown entry per date, autosave with error reporting, editor and block-level preview, tags, search, task/goal/project links, previous/next/today navigation, configurable prompts, Markdown export, a Home shortcut and optional write/open into an explicitly configured Obsidian vault (existing notes are never overwritten).
- **Projects** — records, active/paused/completed/archived states, dates, milestones, linked tasks, notes, timer with pause/resume segment handling, session history, manual session-time correction, and explicit read-only local Git inspection (branch, HEAD, working-tree count, ahead/behind, recent commits). Git inspection refuses non-root paths, disables fsmonitor and optional locks, and never fetches, commits, checks out or modifies files.
- **Wellness** — custom daily/weekly routines, weekday schedules, notes, daily completion marks and completion history.
- **Kitchen** — pantry ingredients with stock units, low-stock thresholds, aliases, storage locations and expiry dates; unit-aware recipes, serving scaling, missing-ingredient calculation, confirmed stock deduction, custom meal slots and weekly planner, manual shopping list, missing-ingredient replenishment items and supplements with daily intake history. Unit conversion is explicit for common mass/volume/count units; incompatible units are reported rather than guessed.
- **Inventory** — tools/equipment/components with quantities, units, locations, categories, low-stock filters, manufacturer/model/part/package fields, purchase date/price/source, datasheet URL, Markdown notes, maintenance records with next-due dates, and QR label preview/SVG export.
- **Home** — configurable widgets for quick capture, tasks, task counts, goals, journal, projects, active project timer, upcoming events, daily routines, a seven-day wellness rhythm, today's meal plan, ingredient stock/expiry alerts and a derived recent-activity feed.
- **AI** — an optional right-side chat panel with explicit DeepSeek and OpenAI-compatible chat requests. Credentials are stored in your OS keyring and never written to configuration. The assistant can call six read-only local tools (tasks, goals, calendar, projects, journal metadata and low-stock inventory) and can propose task create/update/complete actions; task changes are written only after an approval preview. Voice input records locally with `arecord`, transcribes through DeepSeek ASR on Stop, and automatically sends the transcript. Delete AI tools are not enabled.
- **Storage and operations** — versioned append-only migrations, foreign keys, transactions, local SQLite backups with integrity verification, confirmed safe restore with an automatic pre-restore safety copy, background backup/integrity/restore workers, config corruption protection and explicit update checks.
- **Linux distribution** — versioned user-level tarball plus `SHA256SUMS`, no-sudo installer, stable launcher, managed desktop entry/icon, opt-in autostart, data-preserving uninstall, explicit update/rollback flow and tag-driven release workflow.

Known gaps, stated plainly:

- Calendar reminders are in-app only while PCC is open; there are no operating-system notifications.
- AI delete/destructive tools are not implemented. Read-only tools and task-write proposals are available only through explicit chat requests.
- Task drag ordering, ingredient photos, recipe photos/tags, inventory photo attachments and GitHub remote activity are not implemented.
- The repository has **no published GitHub release**. The update path is implemented and locally tested; the in-app check correctly reports that no release exists.
- Gamification was deliberately deferred at the user's request.

The complete checklist is [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

## Quick start

Requirements:

- Rust 1.95 or newer (this checkpoint was built with Rust 1.100.1).
- Linux with a graphical session (X11 or Wayland).
- A C compiler and usual X11/Wayland/OpenGL development libraries.
- For persisting AI keys: `secret-tool` from `libsecret-tools` and an unlocked OS keyring. If unavailable, keys still work for the current run only.
- For AI voice input: `arecord` from `alsa-utils` and a working microphone. Voice transcription currently uses DeepSeek ASR.
- No webview, Node.js, database server or account. Only explicit update checks/downloads and explicit AI chat use the network.

Use project-local Cargo storage:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
cargo run -p pcc-app --bin personal-command-center
```

If the toolchain lacks matching `rustfmt`/`clippy`, install them project-locally (no `sudo`):

```bash
./scripts/install-dev-tools.sh
```

Helper and quality gates:

```bash
./scripts/local-cargo run -p pcc-app --bin personal-command-center
./scripts/verify.sh
```

Release build and Linux package:

```bash
./scripts/local-cargo build --release -p pcc-app
./scripts/package-linux.sh
(cd dist && sha256sum -c SHA256SUMS)
tar -xzf dist/pcc-0.3.8-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.3.8/install.sh
```

The installer uses `~/.local/opt/pcc` and the stable launcher does not require `sudo`. It is a user-level installation and preserves application data. See [docs/INSTALLATION.md](docs/INSTALLATION.md) for verification, updates, rollback, custom paths and uninstall.

Run the disposable installer smoke test after packaging:

```bash
./scripts/smoke-linux-package.sh
```

## Where data lives

| Purpose | Default path |
| --- | --- |
| Configuration | `$XDG_CONFIG_HOME/personal-command-center/config.toml` |
| Database | `$XDG_DATA_HOME/personal-command-center/pcc.sqlite3` |
| Backups | `.../personal-command-center/backups/` |
| Managed attachments | `.../personal-command-center/attachments/` |
| Journal Markdown exports | `.../personal-command-center/exports/journal/` |
| Inventory label exports | `.../personal-command-center/exports/inventory-labels/` |
| Window/egui state | `.../personal-command-center/window-state.ron` |
| Update download cache | `.../personal-command-center/updates/` |
| Autostart entry (opt-in) | `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop` |
| Installed application | `~/.local/opt/pcc/` |
| Stable launcher | `~/.local/bin/personal-command-center` |

For isolated development:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

`PCC_CONFIG_DIR` and `PCC_DATA_DIR` must be absolute. No sample tasks, recipes or projects are seeded; only structural defaults such as the Inbox list and default meal slots exist.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Global search |
| `Ctrl+Shift+N` | New task |
| `Ctrl+J` | Toggle AI panel |
| `Ctrl+,` | Settings |
| `Ctrl+1` … `Ctrl+9` | First nine visible modules in sidebar order |
| `Ctrl+Enter` | Save in the task editor |
| `Esc` | Close the active dialog/search |

These are the defaults. Global bindings are configurable under Settings → Keyboard shortcuts and stored as `[shortcuts]` in `config.toml`; see the [configuration section](docs/DATA_MODEL.md#6-configuration-file). The task-editor save key and Esc close remain editor-local and fixed.

## AI and privacy boundaries

- AI is optional. The application does not send anything to a provider until the user opens the panel, enters a prompt and presses **Send**.
- The **endpoint is a provider URL** (for example `https://api.deepseek.com`), not an API key. If an older configuration has a key-like value in the endpoint field, the app masks it, warns, and offers an explicit **move to saved key** action.
- API keys are stored in the OS keyring through `secret-tool` and remain until you forget them. They are never written to `config.toml`, logs, errors or source. If the keyring is unavailable, a key works for the current run only and the UI reports the limitation.
- The assistant can call read-only tools for tasks, goals, calendar, projects, journal metadata and low-stock inventory. It can propose task create/update/complete changes; nothing is written until you approve the preview. It cannot delete records. Tool results are returned to the provider only as part of that explicit request, and read tools expose only selected fields (for example, no task notes or journal bodies).
- Delete/destructive tool execution, streaming and expanded AI write coverage remain future work.
- Git inspection is local and read-only. No fetch, commit, push, pull, reset or checkout is performed; repository roots are required and external repository-management APIs are not used.
- No git credentials or GitHub tokens are requested or stored.

## Install, update and uninstall

- **Install:** build or download the release package, verify `SHA256SUMS`, extract and run `install.sh`. No administrator privileges.
- **Update:** Settings → Updates, explicit check, review notes, download, SHA-256 verification, confirm, atomic switch, retain previous version and rollback support.
- **Rollback:** when a previous version is retained, use the confirmation-gated restore action in Settings → Updates.
- **Uninstall:** run `~/.local/opt/pcc/current/uninstall.sh`. Managed launcher/menu/icon/autostart integration is removed; database, config, backups and attachments remain.
- **No release yet:** the actual GitHub repository has no tags/releases, so the checker says so instead of inventing an update.

## Documentation

Read in this order:

1. [docs/AI_CONTEXT.md](docs/AI_CONTEXT.md) — entry point for the next coding agent.
2. [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) — implemented features, tests and gaps.
3. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crate boundaries, modules, workers and UI shell.
4. [docs/DATA_MODEL.md](docs/DATA_MODEL.md) — migrations, tables, configuration and recovery.
5. [docs/DEVELOPMENT_GUIDE.md](docs/DEVELOPMENT_GUIDE.md) — build/test workflows and extension recipes.

Also: [docs/PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md), [docs/MODULE_REGISTRY.md](docs/MODULE_REGISTRY.md), [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md), [docs/decisions/](docs/decisions/), [docs/modules/](docs/modules/) and [AGENTS.md](AGENTS.md).

## Verification environment

- Fedora Linux, Rust 1.100.1, Cargo 1.100.1, edition 2024.
- `./scripts/install-dev-tools.sh` extracts matching Fedora `rustfmt` and `clippy` into `.tools/rust-components` because the system components were unavailable without `sudo`; no system package or global toolchain was changed.
- `./scripts/verify.sh` runs `cargo fmt --check`, `cargo check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- The current automated suite contains **135 tests**. The release build and Linux package build pass; the SMOKE installer/uninstaller test uses disposable homes under `target/`.

## License

MIT. See [LICENSE](LICENSE).
