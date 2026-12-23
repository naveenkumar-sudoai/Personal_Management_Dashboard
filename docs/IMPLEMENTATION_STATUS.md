# Implementation status

Last updated: 2026-12-23 (Asia/Kolkata)

Target version: **0.6.0**. Configuration schema: **7**. SQLite schema: **15**.

A feature is **Done** here only when it is implemented, user-accessible, validated and covered by appropriate tests. Gaps are stated explicitly.

## Milestone summary

| Area | Status |
| --- | --- |
| Phase 0 — environment/toolchain inspection | Done |
| Phase 1 — native foundation, local data, config, backup creation/restore, packaging and explicit updates | Done; v0.4.0 published as the first GitHub release |
| Task management | Done for the documented task scope; bulk selection and shared tag management added |
| Goals and milestones | Done |
| Saved custom task views | Done |
| Journal | Done; optional Obsidian vault write/open included |
| Calendar | Done for the implemented scope; in-app and desktop reminders while running, no external sync |
| Projects, timer, sessions, read-only Git | Done for local Git; pause/resume, session correction and frozen completion wrap-ups; no GitHub remote API |
| Wellness routines | Done |
| Kitchen | Done for the implemented scope; multi-recipe meal slots, aliases, location, expiry and supplement intake history; no photos/tags |
| Inventory | Done for the implemented scope; part/purchase fields, datasheets and QR label export, no photo attachments |
| AI networking | Partial — explicit chat with OS-keyring credentials, full-app read/write tools (including reminders, multi-recipe meal-plan add and project wrap-ups) with confirmation-gated writes and deletes, and DeepSeek ASR voice; system operations remain manual |
| Reminders | Done — independent one-time/daily/weekly/monthly check-ins, target modules, completion history, due indicators and notifications while PCC is running |
| Full local data export | Done — background JSON export of all records, reminders, sanitized settings and attachments manifest |
| Project wrap-ups | Done — frozen completion snapshot, auto-stopped timer, modal/detail view, closing note, AI read, export |
| GitHub backup | Done — opt-in scheduled GitHub upload of full export/attachments with OS-keyring token and fake-API tests; no automatic restore |
| Gamification | Intentionally deferred |
| Cloud/mobile sync | Not implemented; intentionally out of scope |

## What is implemented

### Foundation and desktop shell

- Native eframe/egui application with glow renderer, persistent navigation, top bar, configurable Home dashboard, optional right-side AI panel and Settings.
- Command-deck presentation: dot-grid workspace backdrop with low-contrast radar bloom, radar brand mark, monospace operational labels, thin instrument edge lines, elevated card shadows, animated sidebar/filter states, a page fade on navigation and animated toasts. These are presentation-only; no module behavior changed.
- Bento Home presentation over the same widget IDs: a 56px Command Focus Strip, Active Projects hero with a 6px milestone track, timer/journal stack, goal/events row, four life tiles and a quick-capture/recent-activity strip. Empty states are compact. Native vector icons in tinted 24px badges, semantic multi-accent colors, 24px dot grid, top-left aurora, 7-dot wellness rhythm and a recent-activity timeline rail. The AI drawer uses a provider/key badge, gear popover, quick prompts and inline composer; all chat, voice, tool and credential handlers remain wired.
- Dark default, light theme, five accent choices and comfortable/compact density.
- Module registry with honest statuses, configurable visibility/order, configurable dashboard widgets, responsive two-column Home layout and window-state persistence.
- Config schema 7 with one-time upgrade behavior: schema-1 configs enable new widgets once; schema-2 configs receive default shortcuts; schema-3 configs enable Wellness rhythm and Recent activity once; schema-4 configs gain Obsidian defaults; schema-5 configs gain sound defaults; schema-6 configs gain GitHub backup defaults; unknown ids remain preserved.
- Fatal database-open screen with Retry/Quit. Invalid or newer config files are not overwritten.
- Global search, configurable global keyboard shortcuts, toasts and inline validation errors.
- Background workers for backup, integrity, restore, read-only Git inspection, full data export, GitHub backup and explicit AI requests.
- Full journal autosave/date switching flush and config flush on exit.

### Planning and tasks

- Tasks, lists, categories, tags, priorities, due dates, subtasks, notes, completion history.
- Daily/weekly/upcoming/overdue/completed/custom-list views with category/priority/tag/search filters.
- Recurrence for none/daily/weekly/monthly, duplicate-safe successor generation and transactional completion.
- Default Inbox protection, custom list rename/recolor, category management, task counts and global search.
- Saved views store a name, base view, search, category, priority and tag. They are listed in Planning, can be applied and can be deleted with confirmation.
- Bulk selection mode supports complete, reopen and confirmed delete for selected tasks. Selection is pruned when tasks leave the current view.
- Tags are shared with journal entries. The organizer lists all tags, supports rename (merging into an existing tag) and deletion with explicit confirmation; task-tag filters list only tags currently attached to tasks.

### Goals

- Short/long-term goals, active/completed/archived states, target dates, milestones, task links, weighted progress, filters/search, goal editing and deletion confirmations.
- Goal progress Home widget.

### Calendar

- Independent local events with optional start/end times, notes, location, base date and recurrence (none/daily/weekly/monthly) with optional recurrence end date.
- Month/week/day views, navigation and `today` handling.
- Open task due dates are projected onto the calendar automatically; clicking a task opens its editor.
- Recurrence editing applies to the series. Monthly recurrence clamps to the last valid day.
- Optional timed-event reminders (at start through seven days before) appear as an in-app toast and best-effort `notify-send` desktop notification. Reminders are session-tracked and suppressed after display; all-day events cannot have reminders.
- A periodic app-side check also keeps the current local date fresh. Reminder marking clears an event's session reminder when it is edited.
- **Not implemented:** external calendar sync, per-occurrence exceptions, timezone-aware events (they use local wall times) and calendar configuration. Desktop notifications require PCC to be running.

### Reminders

- Independent one-time, daily, weekly and monthly reminders with local time, notes, optional target module and enable/disable.
- One completion per reminder per local date, with optional note; unchecking removes that day. Deletion removes history only after confirmation.
- Reminders page: today's due check-ins, all reminders and recent completion history. Top-bar bell and sidebar dot show the due count.
- In-app toast and best-effort `notify-send` desktop notification once per due reminder per local date. Calendar reminders use the same desktop path.
- AI control includes reminder create/update/delete, enable/disable, completion logging and clearing; destructive operations are marked.
- **Not implemented:** delivery while PCC is closed, per-record targets (the target is a module), and completing the target record automatically when a reminder is checked off.

### Journal

- One local-Markdown entry per local date, title, tags, body, created/updated timestamps and an explicit entry id.
- Editor/preview toggle, autosave (debounced), immediate save on navigation, flush on exit, word/character counts and visible autosave errors.
- Tags are case-insensitively canonicalised through the shared `tags` table.
- Search across title/body/tags; previous/today/next date navigation.
- Structured links to tasks, goals and projects with add/remove controls; links are stored in a separate table.
- Configurable end-of-day prompts in Settings → Journal prompts.
- Export all entries to `exports/journal/YYYY-MM-DD.md` under the application data directory.
- Optional Obsidian: set an absolute existing vault path and a relative subfolder in Settings. The journal toolbar writes the current entry as `YYYY-MM-DD.md` inside that subfolder and opens it with the `obsidian://open?path=…` URI. Existing files are never overwritten; folder traversal and relative vault paths are rejected.
- Home journal widget.

### Projects, Git and time

- Projects with description, dates, status, target date, repository path, Markdown notes and milestones.
- Task-project links; task editor selects one primary project.
- Timer with one active session globally, Pause/Resume as session segments, Stop, session history and total tracked time. Starting another timer while one is running is refused.
- A single paused timer persists across restart. Starting any new timer discards the paused state; pausing records the current segment and Resume starts a new segment.
- Completed sessions can be corrected through a local-time modal (start/end/note); the active timer must be stopped before editing its time.
- Timer start/stop validates project state; completed/archived projects cannot start timers.
- Notes edited as Markdown and shown with the block-level previewer.
- Read-only Git inspection in a background worker:
  - requires a repository root;
  - reports branch, HEAD, working-tree change count, ahead/behind, and up to five recent commits;
  - uses `GIT_OPTIONAL_LOCKS=0`, disables fsmonitor, disables redirects/network prompts and never runs mutating Git commands.
- **Not implemented:** project-specific notes/history feed, GitHub API, commit-to-session correlations, and remote activity.

### Project wrap-ups

- Completing a project stops its running timer via the normal session-stop path, clears its paused timer if present and stores a frozen wrap-up: project name, start/target dates, completion time, total tracked time, session count, active days, first/last worked, longest session, milestone counts, linked-task counts and a closing note.
- One current snapshot per project; reopening keeps it and re-completing replaces it. Later session, task or milestone edits do not rewrite the snapshot. Legacy completed projects get a lazy snapshot on first detail view.
- A wrap-up modal opens on completion from the project status control; project detail shows a Wrap-up card with View. The closing note is editable and a text summary can be copied.
- `project_wrapups` is included in the full export; AI can read `project_wrapups` and update the note through `projects.wrapup.note`.
- **Not implemented:** wrap-up history across multiple completion cycles, task/milestone detail lists in the snapshot, or automatic completion when all tasks/milestones are done.

### Wellness

- Custom routines with daily or selected-weekday schedules, notes and archive/restore.
- One completion mark per routine/date, with completion history.
- Home Daily routines widget with today's checkboxes.
- **Not implemented:** exercise sets/repetitions or duration fields, separate exercise/meditation history, and the standalone `wellness_ritual` widget.

### Kitchen

- Ingredients with free-form category, stock quantity, stock unit, low-stock threshold, Markdown notes, comma-separated aliases, storage location and optional expiry date.
- Pantry search covers names, categories, locations and aliases. Expired/expiring-soon items are marked; the Home ingredient alert includes low stock and expiry.
- Recipes with description, base servings, prep/cook minutes, notes and ingredient lines.
- Unit-aware conversion for common mass/volume/count units; incompatible units are reported instead of guessed.
- Serving scaling, missing-ingredient calculation and shopping-list generation from missing items.
- Stock deduction happens only after an explicit confirmation dialog; the repository re-checks availability atomically. No automatic stock deduction.
- Meal plan with structural Breakfast/Lunch/Dinner/Snack slots, custom slots, rename/delete confirmation and weekly recipe assignment.
- Supplements with dosage, unit, schedule, notes and active state.
- Manual shopping items, check-off and delete confirmation.
- Supplements with dosage, unit, schedule, notes, active state and one intake mark per supplement/date. Intake history shows dates/notes and supports removal; deleting a supplement cascades its history.
- Home Meal plan and Ingredient alerts widgets (low stock, expired, expiring soon).
- **Not implemented:** ingredient photos, recipe photos/categories/tags, multiple recipes per slot, a stock-movement ledger and nutrition calculations.

### Inventory

- Tools, equipment, components, consumables and other items with quantity, unit, category, description, location, low-stock threshold and notes.
- Manufacturer/brand, model, part number, package/format, purchase date, unit price, purchase source and datasheet URL. Search covers the part details too. Datasheet URLs must be http(s) and can be opened or copied.
- Low-stock-only filter, kind filter, search and low-stock pill.
- Maintenance records with performed date, description, optional cost, optional next-due date, due indicator, edit/delete and cascade with the item.
- QR label preview with a compact item payload, copy action and self-contained SVG export under `exports/inventory-labels/`. The SVG includes the QR modules and wrapped label text.
- **Not implemented:** photo/binary attachment uploads, purchase history entries, an inventory-specific Home widget, and a label-printer integration. Notes can still hold free-form details.

### Home dashboard

Available and implemented:

- Quick capture, Today's tasks, Upcoming tasks, Task overview.
- Goal progress, Journal, Active projects, Active project timer.
- Upcoming events, Daily routines, Wellness rhythm, Meal plan, Ingredient stock/expiry alerts.
- Recent activity, derived at display time from recent records across goals, journal, projects, kitchen, inventory, wellness and completed tasks.

All registered home widgets are now available.

### Sound effects

- Eight short synthesized chimes: task complete, task/item added, reminder, success, timer start, timer pause, timer stop and error.
- Sounds are rendered as mono 16-bit WAV in memory, cached under `<data>/sounds`, and played by the first available local player (`pw-play`, `paplay`, `aplay`, `ffplay`, `play`, `mpv`) on a dedicated worker thread. No audio crate, network download or background AI call is involved.
- Settings → Sound effects has an enable switch, 0–100 volume and a preview button for each effect. Configuration schema 6 adds `[sounds]`; older configs gain the defaults on load.
- Hooks cover task completion/creation/update, wellness routine completion, goals/milestones, project timers/milestones, reminders and calendar reminders, meal-plan adds, backups, exports, AI-approved changes and error toasts.
- **Not implemented:** custom sound packs, per-event selection, notification sounds while the app is closed, or sound mixing/ducking against the voice recorder. If no system player/audio server is available, effects are silent.

### GitHub backup

- Settings → GitHub backup: repository (`owner/repo` or URL), branch, enable switch, manual/hourly/daily/weekly schedule, local time, weekday, token, Back up now, last success, commit link and last error.
- Token is stored in the OS keyring under a dedicated purpose with a session fallback; never in config, SQLite, logs, commit messages or the export. If the keyring is unavailable, the card says the token is session-only.
- The background worker opens its own SQLite connection, builds the full export plus an attachments tar (when attachments exist) and commits only `pcc-backup/` through the GitHub Git Data API in one commit. Unrelated repo files survive `base_tree`; an empty repo is bootstrapped via the Contents API; a missing branch is created. Each run is a commit in GitHub history.
- Schedules run while PCC is open, anchored to the last success; failures wait a backoff. The app never force-pushes or deletes the repo. Private repos are strongly recommended.
- **Not implemented:** automatic restore from GitHub, background/daemon scheduling while PCC is closed, Git LFS, retention/pruning, or AI management of the repository/token. Local SQLite backup remains the recovery mechanism.

### Full data export

- Settings → Data → Export all data writes `exports/full/pcc-full-export-<timestamp>.json`.
- Includes every module's records, reminder records/logs, sanitized configuration and an attachments manifest. API keys stay in the OS keyring; a key-like non-URL AI endpoint is cleared.
- Runs in a background worker with its own SQLite connection and does not overwrite an existing export.
- AI can start the same export through the confirmation-gated `data_export` tool; the tool result reports that the background job started, not the final file path.
- **Not implemented:** a binary archive that copies attachment files; the manifest lists them for separate copying. The JSON export does not replace a SQLite backup.

### AI

- Provider contracts and metadata for DeepSeek, OpenAI-compatible and a future local provider.
- Explicit HTTP chat completion for DeepSeek/OpenAI-compatible endpoints (`POST …/chat/completions`, no streaming, no redirects).
- OS-keyring credential store with session fallback. Keys are never written to TOML, logs or source files.
- Chat panel with visible conversation, manual Send, busy spinner and errors; no background or automatic requests.
- Endpoint validation. A non-http(s) endpoint is masked, warned about and rejected; the Settings screen can explicitly move a key-like endpoint value to the OS keyring store and reset the endpoint.
- **Credential persistence:** API keys are stored in the OS keyring via `secret-tool` (libsecret) and loaded on demand. They are never put into `config.toml`, logs or SQLite. If the keyring is unavailable, the key is used for the current run only and the UI reports the fallback.
- The request sends the visible conversation, current module name, system prompt and selected tool results. Tool results are bounded and data-minimised.
- Full-app AI tools: `app_catalog` lists all resources and operations with field descriptions; `app_read` returns current data and ids from every data module (including journal bodies and task notes); `app_apply` plans creates, updates, logs, completions, links and deletes. Writes and deletes are previewed and require **Apply changes**; destructive operations are flagged. A separate confirmation-gated `data_export` tool starts the full local JSON export in the background and reports the export directory. Legacy read tools and task shortcuts remain.
- Updates merge supplied fields over the current record where possible. All operations call public domain services with validation and never execute SQL. System appearance/navigation settings, backups/restores, app updates and API-key management remain manual.
- The explicit sent-message path runs a bounded tool loop (maximum thirty-two tool rounds; 0.5.0 restores the 32-round ceiling after it had reverted to 12 in 0.4.0), sends tool results back to the provider, and remains user-triggered. No background/ambient AI calls exist. Approved writes invalidate cached data so Home counts refresh.
- **Voice:** the microphone button records 16 kHz mono PCM locally with `arecord` (alsa-utils), up to 120 seconds. Stopping uploads the WAV to DeepSeek ASR (`/v1/tools/asr`) with the saved DeepSeek key; the transcript is inserted into the chat input and automatically sent as the next user message. Voice currently requires the DeepSeek provider. Temporary raw audio is deleted after transcription.
- **Not implemented:** AI control of system settings/backups/updates/API keys, streaming, per-provider chat persistence, local model serving, and voice for providers other than DeepSeek.

### Storage and reliability

- SQLite with bundled engine, WAL, `foreign_keys=ON`, 5-second busy timeout and transactions for multi-table writes.
- Migrations 1–15 applied append-only.
- Backup naming/creation, `.partial` staging, integrity verification, automatic startup backup and manual backup.
- Integrity check in a background worker.
- Confirmed restore from a backup list in Settings: the selected file is integrity-checked and schema-checked, a current-database safety backup is created first, the pages are copied into the live connection, pending migrations run, and a final integrity check runs. The app shows a blocking restore screen and returns to Home on success.
- Restore refuses in-memory databases, non-PCC SQLite files, newer-schema backups, the live database itself, and concurrent backup/integrity jobs. A failed post-copy check tries to restore the safety copy.
- Full local JSON export runs in a background worker with a separate SQLite connection, sanitizes settings and never includes API keys. It does not replace a backup.
- No encryption at rest.

### Distribution and updates

- Versioned package name `pcc-0.6.0-x86_64-unknown-linux-gnu.tar.gz` plus `SHA256SUMS`.
- User-level install/uninstall, stable launcher, managed desktop entry/icon, opt-in autostart.
- Explicit update check/download/checksum/confirmation/atomic install/previous-version retention/rollback/restart. Source builds cannot self-replace.
- GitHub releases **v0.4.0**, **v0.5.0** and **v0.6.0** are published with the Linux package and `SHA256SUMS`. The tags/releases are maintainer-authorized; a live in-app update/restart against a published release has not been exercised in this session.

## Automated verification

Run with project-local tools:

```bash
./scripts/install-dev-tools.sh
./scripts/verify.sh
./scripts/package-linux.sh
```

Current suite: **172 tests**, 0 failed.

- `pcc-app`: 38 (local sound-engine WAV/volume tests, AI tool-loop cap, AI wrap-up, GitHub backup schedule helpers, backup listing/name/interval, shortcut parsing/validation, QR label rendering/export, session-editor parsing, Obsidian path/URI tests, full-app AI catalog/read/write tests including reminders, multi-recipe meals and project wrap-ups, full-export bundle/attachments tests, voice WAV tests, UI color/easing tests plus app state)
- `pcc-core`: 17 (including sound and GitHub-backup config upgrades)
- `pcc-integrations`: 36 (AI/config/Git/autostart, AI tool wire protocol, provider-safe tool-name validation, DeepSeek ASR client, keyring credential persistence, Git inspection and GitHub backup fake-API/token tests)
- `pcc-life`: 22 (including reminder timing/validation)
- `pcc-storage`: 36 (task, goal, calendar, journal, project/wrap-up, wellness, kitchen, inventory, saved-view, shared-tag, migration, database/backup/restore integration)
- `pcc-tasks`: 10
- `pcc-updates`: 13

`cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass. The release build and Linux packaging path are verified by the scripts. The package/install smoke test is run in a disposable home under `target/`.

No UI automation framework is installed. Manual X11 checks covered Home, Planning, task creation, Settings, global search, the AI shell, calendar event creation and task display, journal entry/autosave/preview, Home journal/goal/project widgets, and a seeded project detail view with milestones/sessions/notes. A sanitized configuration launch verified the endpoint-key warning and masked endpoint field. The new reminder editor, top-bar bell, Reminders page and Settings export control are covered by domain/storage/AI/export tests and app compilation; the reminder/export UI was not clicked through interactively; the restore workflow is covered by database integration tests. Pointer/keyboard automation became unreliable in this environment, so the restore confirmation/overlay, the shortcut text-editor interaction, the inventory QR panel, timer pause/resume buttons, the session-correction modal, the bulk-selection bar, the tag-management rows and the Obsidian journal button were not clicked through manually. Do not treat those UI paths as interactively exercised. Read-only AI tool execution and write-plan validation are covered by app tests, and provider/ASR wire protocols by integration tests; the full live model/tool loop and microphone-to-DeepSeek transcription were not exercised against a real provider key in this environment. Voice requires `arecord`/alsa-utils and the DeepSeek provider. OS-keyring persistence was smoke-checked directly with `secret-tool` using a temporary test entry; the full app restart path with a real user key was not exercised.

## Known limitations and unfinished requirements

1. Calendar/reminder desktop notifications require PCC to be running; offline delivery and external calendar sync are still missing.
2. AI now covers all data modules with confirmation-gated writes and deletes. AI control of system settings/backups/updates/API keys, GitHub backup settings/token, streaming and provider-specific history are missing.
3. GitHub remote activity, commit-to-session correlation and a project activity feed are missing.
4. Kitchen photos, recipe categories/tags, nutrition calculations and a stock-movement ledger are missing.
5. Inventory photo/binary attachment uploads, purchase-history entries and a label-printer integration are missing.
6. Global shortcuts are configurable; task-editor save and Esc close remain fixed. Task drag ordering is missing.
7. Month-end recurring-task drift remains; recurring events clamp deterministically but do not expose per-occurrence exceptions.
8. The local JSON export includes an attachments manifest but does not copy attachment binaries (the GitHub backup does include an attachments archive); encryption at rest and an attachment upload workflow are still missing.
9. No gamification is implemented; that work was deferred at the user's request.
10. GitHub releases exist, but a live in-app update/restart against a published release was not exercised. Local update, checksum, install, rollback and restart helpers are tested.
11. The Linux package is a user-level GNU tarball for x86_64; there is no AppImage, RPM, Flatpak or signed release.
12. If the OS keyring (`secret-tool`) is unavailable or locked, AI keys and the GitHub backup token are session-only and must be re-entered on the next run.
13. GitHub backup schedules only run while PCC is open; there is no daemon. Restore from GitHub is not automated, and the API path is covered by fake-server tests only (no real token/repo was used).
14. A project stores one current wrap-up; reopening and re-completing replaces it. The snapshot does not store individual session/milestone rows, and legacy completed projects get their snapshot lazily on first detail view.
15. Debug builds are large; use release builds for daily use.

## Parked ideas (not implemented)

- Google sign-in and opt-in friend competition/leaderboards are a parked idea only. No account system, social graph, cloud sync or leaderboard exists; do not implement without explicit approval and a privacy/architecture design.

## Next recommended tasks

1. Add a separate, confirmed AI surface for settings/backups/updates/API keys if that risk is worth accepting; otherwise keep those manual.
2. Add a project activity feed and commit-to-session correlation.
3. Add recipe/ingredient photo attachments and recipe categories/tags.
4. Add offline reminder/calendar and GitHub backup delivery if a daemon or startup scheduler is worth the platform surface.
5. Add inventory photo attachments and purchase-history entries if they are worth the data footprint.
6. Add project wrap-up history across completion cycles and automatic restore from GitHub backups if users need it.
6. Prepare the next version and release when the maintainer chooses; do not push or release autonomously.

## Build and run

```bash
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
./scripts/local-cargo build -p pcc-app
./scripts/local-cargo run -p pcc-app --bin personal-command-center
```

Disposable run:

```bash
PCC_CONFIG_DIR="$PWD/target/dev-config" \
PCC_DATA_DIR="$PWD/target/dev-data" \
./target/debug/personal-command-center
```

Package and install for the current user (no `sudo`):

```bash
./scripts/package-linux.sh
tar -xzf dist/pcc-0.6.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.6.0/install.sh
```

## Handoff state

- The repository is on `main`. The 0.6.0 project wrap-up and GitHub backup release is committed and pushed; GitHub release **v0.6.0** is the current release with the Linux package and `SHA256SUMS`.
- All post-V1 implementation commits, including calendar reminders, safe restore, AI tools and voice input, are pushed.
- The new feature surface is real and backed by migrations, domain validation, repository/service methods and tests, with the gaps above. Inventory QR label preview/export is covered by app tests; the panel was not manually clicked through because input automation is unreliable in this session.
- The current user's installation is updated to 0.6.0; the previous 0.5.0 package is retained. User config, database, backups and attachments are preserved. Old configs normalize to schema 7 in memory; `[sounds]` and `[github_backup]` sections are written when settings are next changed. Development builds and installers must still use disposable homes.
- OS-keyring persistence is covered by in-memory-vault tests and a manual `secret-tool` store/lookup/clear smoke check; a full app restart with a real user key was not exercised in this session.
- No system packages, global toolchains, desktop configuration, Git configuration or remote releases were changed.
- Start the next session with [AI_CONTEXT.md](AI_CONTEXT.md), then this file.
