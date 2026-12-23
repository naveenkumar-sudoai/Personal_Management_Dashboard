# Personal Command Center

A native, local-first desktop environment for daily life and engineering work. It connects tasks, goals, a local calendar, journaling, projects with read-only Git awareness, wellness routines, kitchen records, inventory and an optional explicit AI chat inside one Rust application.

Personal Command Center is **not** a generic dashboard, a Notion clone or a web wrapper. Data lives in local SQLite, preferences in local TOML, and ordinary functionality works offline without an account or API key.

**Latest release:** [v0.6.0](https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard/releases/tag/v0.6.0) — Linux x86_64 package and `SHA256SUMS` asset.

## Patch notes — 0.6.0

- Added **project wrap-ups**: marking a project Completed now stops its running timer (and clears its paused timer) and captures a frozen snapshot with total tracked time, session count, active days, average/longest session, first/last worked, milestones, linked-task completion and a closing note. A wrap-up modal opens on completion; project detail shows a Wrap-up card with View, and the note can be edited later. Later session/task/milestone edits do not rewrite the captured stats.
- Existing completed projects get a lazy wrap-up snapshot on first project-detail view. The full export and AI reads include `projects.wrapups`; AI can update the closing note through the confirmation-gated surface.
- Added **Settings → GitHub backup**: provide your own GitHub repo (`owner/repo` or URL), branch, manual/hourly/daily/weekly schedule and a token. Each run commits the complete local export plus an attachments tar to a managed `pcc-backup/` folder in one commit, preserving unrelated repo files. Empty repositories are bootstrapped; history lives in GitHub commits.
- The GitHub token is stored in the OS keyring (separate from AI keys) with a session-only fallback; it is never written to config, SQLite, logs, commits or the export. The backup worker opens its own SQLite connection and runs off the UI thread.
- GitHub backup schedules run while PCC is open; failed attempts back off. Restore from GitHub is not automated yet. Private repositories are strongly recommended.
- Configuration schema 7 adds `[github_backup]`; schema 15 adds `project_wrapups`. Existing configs pick up GitHub backup defaults on load.
- Added wrap-up, AI wrap-up, export/attachments, GitHub API fake-server, schedule, config-upgrade and token-redaction tests.

## Patch notes — 0.5.0

- Added **local sound effects**: eight short synthesized chimes for task completion, task/item creation, reminders, success, timer start/pause/stop and errors. No audio crate, download or network is involved.
- Added Settings → **Sound effects**: on/off, volume (0–100) and a preview button for every effect. Settings use configuration schema 6; existing configs normalize to it and gain the sound defaults on load.
- Sounds play through the first available local player (`pw-play`, `paplay`, `aplay`, `ffplay`, `play`, `mpv`) on a dedicated audio worker, so the UI never waits on playback. Missing players or an unavailable audio server fail silently.
- Added sound hooks for task completion/creation/update, routines, goals, projects/milestones, timers, reminders, AI-applied changes, backups, exports and error toasts.
- Fixed the explicit AI tool-loop ceiling back to **32 rounds** (the 0.4.0 source had reverted to 12) and added a regression test so large confirmed batches have room to finish.
- Added WAV synthesis, volume, config-upgrade and AI-round-cap tests.

## Patch notes — 0.4.0

- Meal-plan slots now hold multiple recipes. The weekly planner shows a list per slot with an Add recipe picker and remove buttons; the Home meal card shows the combined plan.
- Added the new Reminders module: one-time, daily, weekly and monthly reminders with times, optional target modules, one completion log per reminder per local date, history and edit/disable/delete controls.
- Reminders fire in-app and through the desktop notification daemon while Personal Command Center is running. A top-bar bell and sidebar indicator show the number of due check-ins.
- Added Settings → Data → Export all data: one local JSON file containing all records, all module data, reminders, sanitized settings and an attachments manifest. API keys remain in the OS keyring and are never exported.
- Added schema migration 14: meal-plan uniqueness removed, reminder and reminder-log tables added.
- Extended full-app AI control with reminder operations, multi-recipe meal-plan add and a confirmation-gated background `data_export` tool.
- Added reminder due-logic, storage, multi-recipe meal, AI and export tests.

## Patch notes — 0.3.11

- Fixed the AI provider HTTP 400 after an interrupted or maxed tool loop: every assistant tool-call block now gets a matching tool result before the next request. Orphaned calls are repaired automatically before sending.
- Added clear `not_run` tool results when the tool-round cap or a local database error interrupts a turn.
- Raised the explicit tool-loop ceiling from 12 to 32 rounds so full-app operations can finish instead of stopping mid-sequence.
- Added protocol-repair tests.

## Patch notes — 0.3.10

- Added full-app AI control: `app_catalog` discovers every resource and operation, `app_read` reads all local data modules, and `app_apply` proposes creates, updates, logs, completions, links and deletes.
- The assistant can now manage tasks, task lists/categories/tags/saved views, goals/milestones, calendar events, journal entries (including bodies), projects/milestones/timer/sessions, wellness routines/logs, kitchen ingredients/recipes/meal plan/supplements/shopping, and inventory/maintenance.
- Every write or delete is previewed in the AI panel and requires **Apply changes**; deletes are marked destructive. Updates preserve unspecified fields.
- System settings, backups/restores, app updates and API-key management remain explicit manual operations.
- The existing task tools remain as shortcuts. The catalog and write loop are covered by new tests.

## Patch notes — 0.3.9

- Replaced the Home top void with a 56px Command Focus Strip; the four main rows now stay above the fold on 1080p.
- Replaced the default ProgressBar cap with a 6px track and milestone dots; `Target · date` pills now use proper spacing.
- Added native Lucide-style vector icons in tinted 24px badges, multi-accent semantic colors, a 24px dot grid, top-left aurora, gradient card lift and a 2px hero hairline.
- Added the 7-dot wellness rhythm, amber timer pulse, recent-activity timeline rail and monospaced numbers.
- Collapsed the AI drawer by default, added `Plan today`, `Summarize journal` and `Pantry check` quick prompts, and retained the gear/chat/voice/credential controls.

## Current state — 0.6.0

This is a working multi-module development release, not a claim that every idea in the roadmap is finished. SQLite schema version is **15**; configuration schema version is **7**.

Implemented and tested:

- **Foundation** — Rust 2024 workspace, egui/eframe desktop shell, dark/light themes, five accents, configurable sidebar and Home dashboard, responsive layout, toasts, global search, configurable global keyboard shortcuts, fatal-data recovery screen and window-state persistence. The shell uses a command-deck visual language with a 24px dot-grid workspace backdrop, top-left aurora, native vector icon badges, technical monospace labels, animated navigation/filter selection, page fades and animated toasts. Home uses a bento layout with a Command Focus Strip, large project hero, dense metric tiles and compact empty states; the AI assistant is a slim drawer with a gear popover, quick prompts and inline composer.
- **Planning** — tasks, lists, categories, shared tags, priorities, due dates, subtasks, notes, search, daily/weekly/overdue/completed/custom-list views, recurring tasks with duplicate-safe successors, saved custom task views, bulk complete/reopen/delete, and tag rename/delete/migration.
- **Goals** — short/long-term goals, milestones, active/completed/archived states, target dates, task links and weighted progress.
- **Calendar** — independent local events, all-day or timed entries, daily/weekly/monthly recurrence, month/week/day views, navigation, recurrence-end dates, optional in-app/desktop reminder lead times while PCC is running, and open task due dates displayed automatically alongside events.
- **Journal** — one Markdown entry per date, autosave with error reporting, editor and block-level preview, tags, search, task/goal/project links, previous/next/today navigation, configurable prompts, Markdown export, a Home shortcut and optional write/open into an explicitly configured Obsidian vault (existing notes are never overwritten).
- **Projects** — records, active/paused/completed/archived states, dates, milestones, linked tasks, notes, timer with pause/resume segment handling, session history, manual session-time correction, and explicit read-only local Git inspection (branch, HEAD, working-tree count, ahead/behind, recent commits). Git inspection refuses non-root paths, disables fsmonitor and optional locks, and never fetches, commits, checks out or modifies files.
- **Wellness** — custom daily/weekly routines, weekday schedules, notes, daily completion marks and completion history.
- **Kitchen** — pantry ingredients with stock units, low-stock thresholds, aliases, storage locations and expiry dates; unit-aware recipes, serving scaling, missing-ingredient calculation, confirmed stock deduction, custom meal slots and a weekly planner that supports multiple recipes per slot, manual shopping list, missing-ingredient replenishment items and supplements with daily intake history. Unit conversion is explicit for common mass/volume/count units; incompatible units are reported rather than guessed.
- **Inventory** — tools/equipment/components with quantities, units, locations, categories, low-stock filters, manufacturer/model/part/package fields, purchase date/price/source, datasheet URL, Markdown notes, maintenance records with next-due dates, and QR label preview/SVG export.
- **Home** — configurable widgets for quick capture, tasks, task counts, goals, journal, projects, active project timer, upcoming events, daily routines, a seven-day wellness rhythm, today's meal plan, ingredient stock/expiry alerts and a derived recent-activity feed.
- **Reminders** — one-time, daily, weekly and monthly check-ins with local times, optional target modules, one completion per local date, full history, enable/disable/edit/delete and a top-bar due indicator. Notifications use in-app toasts and `notify-send` while the app is running.
- **AI** — an optional right-side chat panel with explicit DeepSeek and OpenAI-compatible chat requests. Credentials are stored in your OS keyring and never written to configuration. The assistant has full read/write control over local data modules through `app_catalog`, `app_read` and `app_apply`: tasks, lists/categories/tags/saved views, goals/milestones, calendar, journal entries (including bodies), projects/milestones/timer/sessions, wellness routines/logs, kitchen ingredients/recipes/meal plan/supplements/shopping, and inventory/maintenance. Reminder CRUD/completion and multi-recipe meal-plan add are included. A separate confirmation-gated `data_export` tool starts the same background full-data export. Every write or delete is previewed and requires **Apply changes**; deletes are clearly marked destructive. System settings, backups/restores, app updates and API-key management remain manual. Voice input records locally with `arecord`, transcribes through DeepSeek ASR on Stop, and automatically sends the transcript.
- **Storage and operations** — versioned append-only migrations (schema 15), foreign keys, transactions, local SQLite backups with integrity verification, confirmed safe restore with an automatic pre-restore safety copy, background backup/integrity/restore/export workers, config corruption protection and explicit update checks.
- **Data export** — Settings → Data writes a complete local JSON bundle of all records, module data, reminders, sanitized settings and an attachments manifest. API keys stay in the OS keyring and are not included.
- **Project wrap-ups** — completion auto-stops the project timer, clears its paused timer and freezes a wrap-up with tracked-time/active-day/session/milestone/task stats plus a closing note. A modal opens on completion; detail and export retain the snapshot.
- **GitHub backup** — settings for a user-owned repository, branch, schedule, OS-keyring token, background upload, last success/commit link and error status. Commits `pcc-backup/backup.json`, `pcc-backup/attachments.tar.gz` when present and `pcc-backup/README.md` to one commit, preserving other repo files.
- **Sound effects** — locally synthesized WAV chimes for task completion/creation, reminders, success, timer start/pause/stop and errors, plus Settings on/off, volume and per-effect previews. Uses the system audio player on a background worker; no audio download or network.
- **Linux distribution** — versioned user-level tarball plus `SHA256SUMS`, no-sudo installer, stable launcher, managed desktop entry/icon, opt-in autostart, data-preserving uninstall, explicit update/rollback flow and tag-driven release workflow.

Known gaps, stated plainly:

- Reminder and calendar desktop notifications use `notify-send` and require PCC to be running; offline/background delivery is not implemented.
- GitHub backup schedules run while PCC is open (no daemon), and restore from GitHub is not automated. A project keeps one current wrap-up snapshot; reopening and re-completing replaces it.
- AI manages all data modules, but system settings, backups/restores, app updates, API keys and GitHub backup settings/token remain explicit manual operations. AI requests are available only through explicit chat. Reminder/calendar notifications and GitHub backup schedules run only while PCC is running; offline/background delivery is not implemented.
- Task drag ordering, ingredient photos, recipe photos/tags, inventory photo attachments, GitHub remote activity and automatic restore from a GitHub backup are not implemented.
- A project keeps one current wrap-up snapshot; reopening and re-completing replaces it. Legacy completed projects get a lazy snapshot on first detail view.
- Releases **v0.4.0**, **v0.5.0** and **v0.6.0** are published with the Linux package and `SHA256SUMS`. The update path is implemented and locally tested; a live in-app update/restart against a published release has not been exercised in this session.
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
tar -xzf dist/pcc-0.6.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.6.0/install.sh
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
| Full JSON data exports | `.../personal-command-center/exports/full/` |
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
- The assistant can read and propose changes across every data module. `app_catalog` lists resources and operations, `app_read` returns current records and ids, and `app_apply` previews creates, updates, logs, completions, links and deletes. Nothing is written until you press **Apply changes**. Deletes are marked destructive. Journal bodies and task notes are available to the assistant when you ask it to read them. Tool results are returned to the provider only as part of that explicit request. System settings, backups/restores, app updates and API keys remain manual.
- AI control of system operations (appearance/navigation settings, backups/restores, updates and API-key management), streaming and expanded provider history remain future work.
- Git inspection is local and read-only. No fetch, commit, push, pull, reset or checkout is performed; repository roots are required and external repository-management APIs are not used.
- No git credentials or GitHub tokens are requested or stored.

## Install, update and uninstall

- **Install:** build or download the release package, verify `SHA256SUMS`, extract and run `install.sh`. No administrator privileges.
- **Update:** Settings → Updates, explicit check, review notes, download, SHA-256 verification, confirm, atomic switch, retain previous version and rollback support.
- **Rollback:** when a previous version is retained, use the confirmation-gated restore action in Settings → Updates.
- **Uninstall:** run `~/.local/opt/pcc/current/uninstall.sh`. Managed launcher/menu/icon/autostart integration is removed; database, config, backups and attachments remain.
- **Published release:** `v0.6.0` is the current GitHub release. The Updates card checks the real repository and offers a newer stable release when one exists; it never invents an update.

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
- The current automated suite contains **172 tests**. The release build and Linux package build pass; the SMOKE installer/uninstaller test uses disposable homes under `target/`.

## License

MIT. See [LICENSE](LICENSE).
