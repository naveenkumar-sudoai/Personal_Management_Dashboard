# AI_CONTEXT — start here

Last updated: 2026-12-23 (Asia/Kolkata)

Read this file, then [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [DATA_MODEL.md](DATA_MODEL.md). Do not redesign the architecture before understanding the current boundaries.

## 1. What this application is

Personal Command Center is a native, local-first desktop environment for everyday life and engineering work: tasks/goals, calendar, journal, projects with read-only local Git inspection and time tracking, wellness routines, kitchen records, inventory and an optional explicit AI chat.

It is not a generic dashboard, a Notion clone or a WebView wrapper. Data is local SQLite, configuration is local TOML, and ordinary functionality works offline. No account, cloud connection, AI key or repository action is required.

## 2. Current state

Target version **0.6.0**. SQLite schema **15**. Configuration schema **7**. Current automated tests: **172 passing**.

The application shell is complete for V1 and the post-V1 feature modules are implemented to the scope documented in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md). Important current behavior:

- Navigation is registry-driven. Module visibility/order, Home widgets and global keyboard shortcuts are configurable.
- Older configs normalize forward to schema 7 with defaults for shortcuts, Home widgets, AI/backup fields, Obsidian journal settings, sound effects and GitHub backup; unknown module/widget ids are preserved.
- Schema migrations are append-only and run in transactions.
- Backups can be restored from Settings after confirmation. A pre-restore safety copy is created, the source is integrity/schema-checked, and the live views are blocked during the operation.
- All module data goes through domain services in `pcc-life`/`pcc-tasks`; SQL only lives in `pcc-storage`.
- UI code composes native egui views. File/Git/network work uses background `std::thread` + `mpsc` workers where implemented.
- Sound effects are locally synthesized WAV chimes (no audio crate or network) played through the first available system player on a dedicated worker. Settings exposes on/off, volume and previews. Config schema 6 adds `[sounds]`; old configs gain the defaults.
- Projects can be completed with a frozen wrap-up: completing stops the project timer, clears the paused timer and captures tracked time, sessions, active days, average/longest session, first/last worked, milestone and linked-task stats plus a closing note. A modal opens on completion; detail, export and `app_read` expose it. Existing completed projects get a lazy snapshot.
- Settings → GitHub backup commits the full export plus an attachments archive to the user's own GitHub repository under `pcc-backup/`. The token is kept in the OS keyring, schedules are manual/hourly/daily/weekly while PCC is open, and the last success/commit/error is shown. Empty repos are bootstrapped; unrelated repo files are preserved. Restore from GitHub is not automated.
- Kitchen meal-plan slots can hold multiple recipes; the planner lists each entry with Add recipe and per-entry removal, and Home shows the combined day.
- Reminders are an independent module (one-time/daily/weekly/monthly, target module, one completion per local date, history). The top-bar bell and sidebar dot show the due count; in-app toasts and best-effort `notify-send` notifications fire while PCC is running.
- Settings → Data → Export all data writes a complete local JSON bundle of all records, reminders, sanitized settings and an attachments manifest. API keys are not exported. The export runs in a background worker with its own SQLite connection.
- Home is a bento composition over the existing widget IDs: a Command Focus Strip (task counts and the first today/upcoming task), Active Projects hero, timer/journal stack, goal/events row, four life tiles and a bottom quick-capture/recent-activity strip. The task widgets remain enabled/orderable in config and feed the strip. Card actions are muted; empty states are one line plus a compact chip. Icons are native vector drawings in tinted 24px badges. The AI drawer keeps a provider/key badge, a gear popover for credentials/provider/model, quick prompts and an inline composer with Send/Voice icons. Sidebar modules are grouped into Daily, Life and System.
- AI requests require explicit user actions with OS-keyring credentials. The assistant has full read/write control over local user-data modules through `app_catalog`, `app_read` and `app_apply`; every write or delete is previewed and needs explicit approval, and deletes are marked destructive. System settings, backups/restores, app updates and API-key management remain manual. Typed messages send with Send/Enter; after **Stop & transcribe**, the DeepSeek ASR transcript is auto-sent. Approved writes invalidate cached data so Home counts refresh. AI input is height-capped so controls remain visible; Enter sends and Shift+Enter inserts a newline.
- Destructive actions use explicit confirmation dialogs.
- The app does not depend on Node/WebView or a cloud backend.

## 3. Implemented modules and key files

| Module | Domain | Storage | UI |
| --- | --- | --- | --- |
| Tasks/saved views | `crates/tasks/src` | `sqlite_task_repository.rs`, migration 1 and 9 | `views/planning/`, `task_editor.rs`, `organizer.rs`, `saved_view_*.rs` |
| Goals/milestones | `crates/life/src/goals.rs` | `sqlite_goal_repository.rs`, migration 2 | `views/planning/goals.rs`, `goal_*.rs` |
| Calendar | `crates/life/src/calendar.rs` | `sqlite_calendar_repository.rs`, migration 3 | `views/calendar.rs`, `calendar_*.rs` |
| Journal | `crates/life/src/journal.rs` | `sqlite_journal_repository.rs`, migration 4 | `views/journal.rs`, `journal_*.rs` |
| Projects/Git/timer | `crates/life/src/projects.rs` | `sqlite_project_repository.rs`, migration 5 | `views/projects.rs`, `project_*.rs` |
| Wellness | `crates/life/src/wellness.rs` | `sqlite_wellness_repository.rs`, migration 6 | `views/wellness.rs`, `routine_editor.rs`, `wellness_actions.rs` |
| Reminders | `crates/life/src/reminders.rs` | `sqlite_reminder_repository.rs`, migration 14 | `views/reminders.rs`, `reminder_editor.rs`, `reminder_actions.rs` |
| Kitchen | `crates/life/src/kitchen.rs` | `sqlite_kitchen_repository.rs`, migration 7 | `views/kitchen.rs`, `kitchen_*.rs` |
| Inventory | `crates/life/src/inventory.rs` | `sqlite_inventory_repository.rs`, migration 8 | `views/inventory.rs`, `inventory_*.rs` |
| AI | `crates/integrations/src/ai.rs`, `ai_http.rs` | none (chat not persisted) | `views/ai_panel.rs`, `views/assistant.rs`, `ai_actions.rs`, `views/settings/system.rs` |
| Home | UI/caches | reads module data | `views/home.rs`, `state.rs` |

Supporting modules:

- `crates/life/src/ids.rs` — typed UUIDs for life records (goals, events, journal, projects, routines, kitchen, inventory).
- `crates/integrations/src/git.rs` — read-only Git inspection.
- `crates/integrations/src/github_backup.rs` — opt-in GitHub backup transport and keyring token store.
- `crates/integrations/src/ai_http.rs` — explicit OpenAI-compatible chat client and in-memory credential fallback.
- `crates/integrations/src/ai_credentials.rs` — OS-keyring credential store via `secret-tool`, with in-memory fallback.
- `crates/storage/src/migrations.rs` — migrations 1–15.
- `crates/app/src/app.rs` — state construction, module dispatch, caches, startup/exit.
- `crates/app/src/state.rs` — workspace services and all module caches.

## 4. Crate boundaries

```text
pcc-app
 ├── pcc-core
 ├── pcc-tasks
 ├── pcc-life
 ├── pcc-storage
 ├── pcc-integrations
 └── pcc-updates

pcc-life → pcc-tasks, pcc-core
pcc-storage → pcc-life, pcc-tasks, pcc-core
pcc-tasks → pcc-core
pcc-integrations → pcc-core
pcc-updates → external crates only
```

`pcc-life` owns personal-life domain rules and repository traits. `pcc-tasks` owns task rules. Neither depends on egui or SQLite. SQL, pragmas, migrations and SQLite repositories belong in `pcc-storage`. OS/network/Git adapters and AI contracts belong in `pcc-integrations`. Release discovery/verification/install belongs in `pcc-updates`. Desktop state, dialogs, views, themes and background orchestration belong in `pcc-app`.

## 5. AI boundaries — current truth

- DeepSeek and OpenAI-compatible chat-completions requests are implemented for explicit user actions: Send/Enter for typed messages, or Stop for voice transcription followed by auto-send.
- Endpoint is a provider URL (`https://…`), not an API key. A key-like endpoint is masked, warned about and rejected as a URL.
- API keys are stored in the OS keyring via `secret-tool` and cached in memory. `SessionCredentialStore` remains the fallback if the keyring is unavailable. Keys must not be written to TOML, logs, errors or source.
- Read-only AI tools: tasks_search, goals_list, calendar_upcoming, projects_list, journal_recent and inventory_low_stock. They call public services and return selected fields; they do not issue SQL. Tool results are returned to the provider within the explicit sent-message path, with at most thirty-two rounds.
- Full-app control tools: `app_catalog` discovers resources/operations, `app_read` returns current records and ids, and `app_apply` plans creates, updates, logs, completions, links and deletes across tasks, goals, calendar, journal, projects/timer, wellness, kitchen/meal plan/supplements/shopping, inventory and reminders. Project reads include `project_wrapups`; completing a project captures its wrap-up and `projects.wrapup.note` updates the closing note. Meal-plan `set` replaces a slot and `kitchen.meal_plan.add` appends another recipe. Plans are previewed and executed only after **Apply changes**; deletes are marked destructive. A separate confirmation-gated `data_export` tool starts the full local JSON export in the background; its result reports `export_started` and the export directory. GitHub backup settings/token are not AI-controlled.
- Voice uses `arecord` locally and DeepSeek ASR (`/v1/tools/asr`) with the saved DeepSeek key. Stopping sends the WAV; the transcript is appended to the input and automatically sent as the next user message. Voice currently requires the DeepSeek provider.
- Task notes and journal bodies are available through `app_read` when the user asks; prompts, API keys, backups and unrelated records are not exposed.
- No streaming and no background/ambient requests. The current assistant sends the visible conversation, current module name, system prompt and selected tool results (bounded and data-minimised).
- Requests are spawned on a worker thread. If the user exits while a read-only AI or Git job is in flight, the process terminates it rather than delaying shutdown.
- The GitHub release updater and opt-in GitHub backup are separate from AI and use their own explicit network paths. The backup token and repository settings are managed manually in Settings; the AI can read wrap-ups but not the backup token.

## 6. Git boundary

`pcc-integrations::git` is read-only. It runs only local inspection commands (`rev-parse`, `status`, `symbolic-ref`, `log`), requires the supplied path to be the repository root, disables fsmonitor and optional locks, and sets no-prompt env vars. It never fetches, commits, pushes, checks out, resets or modifies files. The separate GitHub backup adapter writes only to the user-configured backup repository under `pcc-backup/`; it never touches the inspected project repositories or the PCC source repository.

## 7. Current schema summary

Migrations are append-only:

1. `tasks_and_lists` — tasks/lists/categories/subtasks/tags and Inbox.
2. `goals_and_milestones` — goals, milestones, `goal_tasks`.
3. `calendar_events` — local event table.
4. `journal_entries` — daily entries, tags, polymorphic links.
5. `projects_and_sessions` — projects, milestones, sessions, `project_tasks`.
6. `wellness_routines` — routines and per-date logs.
7. `kitchen` — ingredients, recipes, recipe ingredients, meal slots (Breakfast/Lunch/Dinner/Snack), meal plan entries, supplements, shopping.
8. `inventory` — items and maintenance records.
9. `saved_task_views` — named task views with base kind and optional filters.
10. `calendar_reminders` — reminder lead time on calendar events.
11. `inventory_part_details` — manufacturer, model, part number, package, purchase date/price/source and datasheet URL on inventory items.
12. `kitchen_aliases_expiry_and_intakes` — ingredient aliases/location/expiry and supplement intake history.
13. `project_paused_timers` — single persisted paused project timer; resume creates the next session segment.
14. `multi_recipe_meals_and_reminders` — multi-recipe meal-plan rows (uniqueness removed) plus reminder and completion-log tables.
15. `project_wrapups` — one frozen completion snapshot per project.

Full definitions are in [DATA_MODEL.md](DATA_MODEL.md). Never edit a released migration.

## 8. Known gaps / next work

See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) for the full truthful list. Highest-priority next tasks:

1. AI coverage of system operations (appearance/navigation settings, backups/restores, GitHub backup settings/token, updates and API-key management) with a separate audit model.
2. Project activity feed and commit-to-session correlation.
3. Ingredient/recipe photo attachments and recipe categories/tags.
4. Inventory photo attachments, purchase history and label-printer integration.
5. Reminder/calendar delivery and GitHub backup scheduling while PCC is closed (daemon or startup policy); current desktop notifications and backup schedules require the app to be running.
6. Project wrap-up history across multiple completion cycles; one current snapshot is stored per project.

Do not describe these as implemented.

- **Parked, not approved:** Google sign-in and opt-in friend competition/leaderboards. This is a future idea only; do not implement it without explicit user approval, an ADR and a privacy/account/backend design. The app must remain usable offline without an account.

## 9. Build, verify and run

Use project-local Cargo storage and tools:

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
./scripts/install-dev-tools.sh
./scripts/verify.sh
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

Disposable run:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

Package:

```bash
./scripts/package-linux.sh
./scripts/smoke-linux-package.sh
```

Install, update and uninstall are user-level and never need `sudo`:

```bash
# Verify the built package, then install/upgrade it.
(cd dist && sha256sum -c SHA256SUMS)
tar -xzf dist/pcc-0.6.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.6.0/install.sh

# Launch the installed app.
~/.local/bin/personal-command-center

# Roll back through Settings → Updates when a previous version is retained.
# Uninstall only the application integration; data/config/backups stay.
~/.local/opt/pcc/current/uninstall.sh
```

The installer creates `~/.local/opt/pcc/versions/<version>`, the `current`/`previous` links, the stable launcher, and managed menu/icon entries. User data stays under the XDG config/data roots. During development, test installers only with disposable `HOME`, `XDG_*`, `PCC_INSTALL_ROOT` and `PCC_BIN_DIR` paths under `target/`; never install into the real profile from an autonomous pass.

Current result expected from `./scripts/verify.sh`: format/check/clippy clean and **172 tests passed, 0 failed**. GitHub releases **v0.4.0**, **v0.5.0** and **v0.6.0** are published; v0.6.0 is the current release. Do not claim a live in-app update/restart against a published release was exercised; the update workflow is covered by tests and the release assets are published.

## 10. Working agreements

- Follow [AGENTS.md](../AGENTS.md).
- No `sudo`, system package installation, global toolchain changes or host desktop/autostart/Git configuration edits.
- Never edit migrations in place; append and test.
- Calendar and reminder notifications use in-app toasts plus best-effort `notify-send` while PCC is open. Do not claim offline/background delivery.
- Backup restore requires confirmation, a safety backup, integrity/schema validation and a blocked DB view during the copy.
- Global shortcuts are stored as text in config and validated in the app; invalid bindings fall back to defaults and editor-local save/Esc remain fixed.
- Inventory QR labels are generated locally with the pure-Rust `qrcode` crate and exported as SVG under the data directory; no network is involved.
- The full-app control surface lives in `crates/app/src/ai_control.rs` and its module subfiles; legacy task tools remain as shortcuts. Every write/delete is planned, previewed and approved. New destructive operations must be flagged and tested. A full local export is initiated by the confirmation-gated `data_export` tool; other system operations remain outside this surface.
- Never silently overwrite user data. Destructive UI actions require confirmation.
- Never write API keys to TOML, logs, source or errors. Never make background AI requests.
- Git integration stays read-only.
- Do not push commits, tags or releases from an autonomous agent pass.
- Update this file, [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md), [DATA_MODEL.md](DATA_MODEL.md), module READMEs and the registry docs after each meaningful milestone.
