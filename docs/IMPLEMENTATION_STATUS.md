# Implementation status

Last updated: 2026-12-23 (Asia/Kolkata)

Target version: **0.3.8**. Configuration schema: **5**. SQLite schema: **13**.

A feature is **Done** here only when it is implemented, user-accessible, validated and covered by appropriate tests. Gaps are stated explicitly.

## Milestone summary

| Area | Status |
| --- | --- |
| Phase 0 — environment/toolchain inspection | Done |
| Phase 1 — native foundation, local data, config, backup creation/restore, packaging and explicit updates | Done except a published release |
| Task management | Done for the documented task scope; bulk selection and shared tag management added |
| Goals and milestones | Done |
| Saved custom task views | Done |
| Journal | Done; optional Obsidian vault write/open included |
| Calendar | Done for the implemented scope; in-app reminders, no external sync |
| Projects, timer, sessions, read-only Git | Done for local Git; pause/resume and session correction; no GitHub remote API |
| Wellness routines | Done |
| Kitchen | Done for the implemented scope; aliases, location, expiry and supplement intake history; no photos/tags |
| Inventory | Done for the implemented scope; part/purchase fields, datasheets and QR label export, no photo attachments |
| AI networking | Partial — explicit chat with OS-keyring credentials, read-only tools, confirmation-gated task writes and DeepSeek ASR voice; no delete tools |
| Gamification | Intentionally deferred |
| Cloud/mobile sync | Not implemented; intentionally out of scope |

## What is implemented

### Foundation and desktop shell

- Native eframe/egui application with glow renderer, persistent navigation, top bar, configurable Home dashboard, optional right-side AI panel and Settings.
- Command-deck presentation: dot-grid workspace backdrop with low-contrast radar bloom, radar brand mark, monospace operational labels, thin instrument edge lines, elevated card shadows, animated sidebar/filter states, a page fade on navigation and animated toasts. These are presentation-only; no module behavior changed.
- Bento Home presentation over the same widget IDs: Active Projects hero, timer/journal stack, goal/events row, task focus, dense life tiles and a quick-capture/recent-activity strip. Empty states are compact. The AI drawer uses a provider/key badge, gear popover and inline composer; all chat, voice, tool and credential handlers remain wired.
- Dark default, light theme, five accent choices and comfortable/compact density.
- Module registry with honest statuses, configurable visibility/order, configurable dashboard widgets, responsive two-column Home layout and window-state persistence.
- Config schema 5 with one-time upgrade behavior: schema-1 configs enable new widgets once; schema-2 configs receive default shortcuts; schema-3 configs enable Wellness rhythm and Recent activity once; schema-4 configs gain Obsidian defaults; unknown ids remain preserved.
- Fatal database-open screen with Retry/Quit. Invalid or newer config files are not overwritten.
- Global search, configurable global keyboard shortcuts, toasts and inline validation errors.
- Background workers for backup, integrity, restore, read-only Git inspection and explicit AI requests.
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
- Optional timed-event reminders (at start through seven days before, in-app). Reminders are session-tracked, suppressed after display, and appear as a toast; all-day events cannot have reminders.
- A periodic app-side check also keeps the current local date fresh. Reminder marking clears an event's session reminder when it is edited.
- **Not implemented:** operating-system notifications, external calendar sync, per-occurrence exceptions, timezone-aware events (they use local wall times) and calendar configuration.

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

### AI

- Provider contracts and metadata for DeepSeek, OpenAI-compatible and a future local provider.
- Explicit HTTP chat completion for DeepSeek/OpenAI-compatible endpoints (`POST …/chat/completions`, no streaming, no redirects).
- OS-keyring credential store with session fallback. Keys are never written to TOML, logs or source files.
- Chat panel with visible conversation, manual Send, busy spinner and errors; no background or automatic requests.
- Endpoint validation. A non-http(s) endpoint is masked, warned about and rejected; the Settings screen can explicitly move a key-like endpoint value to the OS keyring store and reset the endpoint.
- **Credential persistence:** API keys are stored in the OS keyring via `secret-tool` (libsecret) and loaded on demand. They are never put into `config.toml`, logs or SQLite. If the keyring is unavailable, the key is used for the current run only and the UI reports the fallback.
- The request sends the visible conversation, current module name, system prompt and selected tool results. Tool results are bounded and data-minimised.
- Read-only application tools: `tasks_search`, `goals_list`, `calendar_upcoming`, `projects_list`, `journal_recent` and `inventory_low_stock`. They call public services, return bounded JSON with selected fields, and never touch SQLite. Task notes and journal bodies are not exposed.
- Confirmation-gated task write tools: `tasks_create`, `tasks_update` and `tasks_complete`. They validate and produce a preview; the user must press **Apply changes** in the AI panel before any local write. No delete/destructive tools exist.
- The explicit sent-message path runs a bounded tool loop (maximum four tool rounds), sends tool results back to the provider, and remains user-triggered. No background/ambient AI calls exist. Approved writes invalidate cached task summaries so Home counts refresh.
- **Voice:** the microphone button records 16 kHz mono PCM locally with `arecord` (alsa-utils), up to 120 seconds. Stopping uploads the WAV to DeepSeek ASR (`/v1/tools/asr`) with the saved DeepSeek key; the transcript is inserted into the chat input and automatically sent as the next user message. Voice currently requires the DeepSeek provider. Temporary raw audio is deleted after transcription.
- **Not implemented:** delete/destructive application tools, streaming, per-provider chat persistence, local model serving, and voice for providers other than DeepSeek.

### Storage and reliability

- SQLite with bundled engine, WAL, `foreign_keys=ON`, 5-second busy timeout and transactions for multi-table writes.
- Migrations 1–13 applied append-only.
- Backup naming/creation, `.partial` staging, integrity verification, automatic startup backup and manual backup.
- Integrity check in a background worker.
- Confirmed restore from a backup list in Settings: the selected file is integrity-checked and schema-checked, a current-database safety backup is created first, the pages are copied into the live connection, pending migrations run, and a final integrity check runs. The app shows a blocking restore screen and returns to Home on success.
- Restore refuses in-memory databases, non-PCC SQLite files, newer-schema backups, the live database itself, and concurrent backup/integrity jobs. A failed post-copy check tries to restore the safety copy.
- No encryption at rest.

### Distribution and updates

- Versioned package name `pcc-0.3.8-x86_64-unknown-linux-gnu.tar.gz` plus `SHA256SUMS`.
- User-level install/uninstall, stable launcher, managed desktop entry/icon, opt-in autostart.
- Explicit update check/download/checksum/confirmation/atomic install/previous-version retention/rollback/restart. Source builds cannot self-replace.
- No GitHub tag or release was published from this environment. The repository has zero releases; the in-app check says so.

## Automated verification

Run with project-local tools:

```bash
./scripts/install-dev-tools.sh
./scripts/verify.sh
./scripts/package-linux.sh
```

Current suite: **135 tests**, 0 failed.

- `pcc-app`: 23 (backup listing/name/interval, shortcut parsing/validation, QR label rendering/export, session-editor parsing, Obsidian path/URI tests, AI read-only/write plan tests, voice WAV tests, UI color/easing tests plus app state)
- `pcc-core`: 15
- `pcc-integrations`: 23 (AI/config/Git/autostart, AI tool wire protocol, provider-safe tool-name validation, DeepSeek ASR client, keyring credential persistence and Git inspection integration)
- `pcc-life`: 18 (including reminder timing/validation)
- `pcc-storage`: 33 (task, goal, calendar, journal, project, wellness, kitchen, inventory, saved-view, shared-tag, migration, database/backup/restore integration)
- `pcc-tasks`: 10
- `pcc-updates`: 13

`cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass. The release build and Linux packaging path are verified by the scripts. The package/install smoke test is run in a disposable home under `target/`.

No UI automation framework is installed. Manual X11 checks covered Home, Planning, task creation, Settings, global search, the AI shell, calendar event creation and task display, journal entry/autosave/preview, Home journal/goal/project widgets, and a seeded project detail view with milestones/sessions/notes. A sanitized configuration launch verified the endpoint-key warning and masked endpoint field. The new reminder editing/check path and the shortcut editor are covered by domain/parser tests and app compilation; the restore workflow is covered by database integration tests. Pointer/keyboard automation became unreliable in this environment, so the restore confirmation/overlay, the shortcut text-editor interaction, the inventory QR panel, timer pause/resume buttons, the session-correction modal, the bulk-selection bar, the tag-management rows and the Obsidian journal button were not clicked through manually. Do not treat those UI paths as interactively exercised. Read-only AI tool execution and write-plan validation are covered by app tests, and provider/ASR wire protocols by integration tests; the full live model/tool loop and microphone-to-DeepSeek transcription were not exercised against a real provider key in this environment. Voice requires `arecord`/alsa-utils and the DeepSeek provider. OS-keyring persistence was smoke-checked directly with `secret-tool` using a temporary test entry; the full app restart path with a real user key was not exercised.

## Known limitations and unfinished requirements

1. Calendar reminders are in-app only and require PCC to be open; external calendar sync is still missing.
2. AI delete/destructive tools, streaming and provider-specific history are missing. Read-only tools and task write proposals run only during explicit chat; task writes need approval.
3. GitHub remote activity, commit-to-session correlation and a project activity feed are missing.
4. Kitchen photos, recipe categories/tags, multiple recipes per meal slot, nutrition calculations and a stock-movement ledger are missing.
5. Inventory photo/binary attachment uploads, purchase-history entries and a label-printer integration are missing.
6. Global shortcuts are configurable; task-editor save and Esc close remain fixed. Task drag ordering is missing.
7. Month-end recurring-task drift remains; recurring events clamp deterministically but do not expose per-occurrence exceptions.
8. No JSON export, encryption at rest or attachments workflow exists.
9. No gamification is implemented; that work was deferred at the user's request.
10. The repository has no tagged GitHub release, so a live in-app GitHub update/restart was not exercised. Local update, checksum, install, rollback and restart helpers are tested.
11. The Linux package is a user-level GNU tarball for x86_64; there is no AppImage, RPM, Flatpak or signed release.
12. If the OS keyring (`secret-tool`) is unavailable or locked, AI keys are session-only and must be re-entered on the next run.
13. Debug builds are large; use release builds for daily use.

## Parked ideas (not implemented)

- Google sign-in and opt-in friend competition/leaderboards are a parked idea only. No account system, social graph, cloud sync or leaderboard exists; do not implement without explicit approval and a privacy/architecture design.

## Next recommended tasks

1. Implement AI delete/destructive tools with enforced confirmation classes and audit tests.
2. Add a project activity feed and commit-to-session correlation.
3. Add recipe/ingredient photo attachments and recipe categories/tags.
4. Add OS calendar notifications if the desktop integration is worth the platform surface.
5. Add inventory photo attachments and purchase-history entries if they are worth the data footprint.
6. Publish a tagged release when the maintainer chooses; never push from an autonomous coding pass.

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
tar -xzf dist/pcc-0.3.8-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.3.8/install.sh
```

## Handoff state

- The repository is on `main`, pushed to `origin/main`, and the 0.3.8 package was produced. No release tag or GitHub release was created.
- All post-V1 implementation commits, including calendar reminders, safe restore, AI tools and voice input, are pushed.
- The new feature surface is real and backed by migrations, domain validation, repository/service methods and tests, with the gaps above. Inventory QR label preview/export is covered by app tests; the panel was not manually clicked through because input automation is unreliable in this session.
- The current user's installation was updated to 0.3.8 when the task requested it; the previous 0.3.7 package is retained. User config, database, backups and attachments were preserved. Development builds and installers must still use disposable homes.
- OS-keyring persistence is covered by in-memory-vault tests and a manual `secret-tool` store/lookup/clear smoke check; a full app restart with a real user key was not exercised in this session.
- No system packages, global toolchains, desktop configuration, Git configuration or remote releases were changed.
- Start the next session with [AI_CONTEXT.md](AI_CONTEXT.md), then this file.
