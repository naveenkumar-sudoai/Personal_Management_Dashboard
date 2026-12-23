# Data model and storage

Last updated: 2026-12-23

SQLite schema **15**. Configuration schema **7**.

Application data is local. There is no server database, user account or cloud copy.

## 1. Locations

Default Linux paths:

```text
~/.config/personal-command-center/config.toml
~/.local/share/personal-command-center/pcc.sqlite3
~/.local/share/personal-command-center/backups/
~/.local/share/personal-command-center/attachments/
~/.local/share/personal-command-center/exports/journal/
~/.local/share/personal-command-center/exports/inventory-labels/
~/.local/share/personal-command-center/exports/full/
~/.local/share/personal-command-center/window-state.ron
~/.local/share/personal-command-center/updates/
~/.local/share/personal-command-center/sounds/
```

`PCC_CONFIG_DIR` and `PCC_DATA_DIR` override the two roots and must be absolute. The backup, attachment, export, update-cache and eframe-state paths derive from those roots.

### Installation and update files

The installed application is separate from user data:

```text
~/.local/opt/pcc/versions/<version>/bin/personal-command-center
~/.local/opt/pcc/current  -> versions/<version>
~/.local/opt/pcc/previous -> versions/<older-version>
~/.local/bin/personal-command-center -> ~/.local/opt/pcc/current/bin/personal-command-center
~/.local/share/applications/personal-command-center.desktop
~/.local/share/icons/hicolor/scalable/apps/personal-command-center.svg
```

`PCC_INSTALL_ROOT` and `PCC_BIN_DIR` override install/launcher paths for development. `install.sh` uses managed markers and refuses to replace unmanaged files. Installation, update, rollback and uninstall never modify the SQLite database, configuration, backups or attachments.

Release packages are `pcc-<version>-<target-triple>.tar.gz` with a top-level `VERSION` and `bin/personal-command-center`; `SHA256SUMS` lists the archive digest. Version directories are immutable once installed; `current`/`previous` symlinks select versions.

## 2. SQLite conventions

- Bundled SQLite through `rusqlite`; no system database server.
- `PRAGMA foreign_keys = ON` on every connection.
- File databases use WAL and `synchronous=NORMAL`; busy timeout is 5 seconds.
- One connection is owned by `Database` inside `Arc<Mutex<Connection>>`; clones share it.
- `Database::backup_to`, `Database::restore_from_backup` and file-backed integrity checks use separate verification connections. Restore acquires the live connection only after source validation and safety-backup creation.
- Multi-table writes are transactional. Migrations run in transactions and are recorded in `schema_migrations`.
- A database with a higher schema version than the running build is refused.
- Migration 1 seeds the structural Inbox list. Migration 7 seeds four meal slots. No sample tasks, diary entries, recipes or personal records are seeded.

Canonical values:

- Event/change timestamps: UTC RFC3339 strings with milliseconds.
- Task due dates, event dates, journal dates, routines, meal dates, project dates, maintenance dates: local calendar dates as `YYYY-MM-DD`.
- Local-timezone display conversion happens at the UI boundary.
- UUIDv4 strings are used for entity identifiers. The default Inbox id is `00000000-0000-4000-8000-000000000001`; default meal slots use `00000000-0000-4000-8000-000000000201` through `...204`.

## 3. Migration log

| Version | Name | Summary |
| --- | --- | --- |
| 1 | `tasks_and_lists` | Schema migration table, Inbox, task lists, categories, tasks, subtasks, tags, `task_tags`. |
| 2 | `goals_and_milestones` | Goals, goal milestones, and separate `goal_tasks` links. |
| 3 | `calendar_events` | Local calendar events with optional start/end minute and recurrence fields. |
| 4 | `journal_entries` | Daily entries, journal tags and polymorphic links to tasks/goals/projects. |
| 5 | `projects_and_sessions` | Projects, project milestones, project sessions and `project_tasks`. |
| 6 | `wellness_routines` | Routines and per-routine/per-date completion logs. |
| 7 | `kitchen` | Ingredients, recipes, recipe ingredients, default/custom meal slots, meal-plan entries, supplements and shopping items. |
| 8 | `inventory` | Inventory items and maintenance records. |
| 9 | `saved_task_views` | Named saved task views with base kind and optional filters. |
| 10 | `calendar_reminders` | Adds a bounded optional reminder lead time to calendar events. |
| 11 | `inventory_part_details` | Adds manufacturer/model/part/package, purchase date/price/source and datasheet URL to inventory items. |
| 12 | `kitchen_aliases_expiry_and_intakes` | Adds ingredient aliases, storage location and expiry, plus supplement intake history. |
| 13 | `project_paused_timers` | Adds the single persisted paused project timer record. |
| 14 | `multi_recipe_meals_and_reminders` | Rebuilds meal-plan entries without date+slot uniqueness, preserving rows; adds `reminders` and `reminder_logs`. |
| 15 | `project_wrapups` | Adds one frozen completion snapshot per project (tracked statistics, task/milestone counts, closing note). |

Rules:

- Never edit a shipped migration. Append a new version.
- Add a row to this log for every schema change and update `DATA_MODEL.md`, `AI_CONTEXT.md` and `IMPLEMENTATION_STATUS.md`.
- Each migration is transactional and deterministic.
- Test upgrades from prior versions, not only fresh databases.
- Write services and repositories against append-only changes; do not drop or rename released columns casually.

## 4. Tables by module

### Tasks and lists (migration 1 + saved views 9)

`task_lists(id, name UNIQUE NOCASE, color, is_default, created_at, updated_at)`
`task_categories(id, name UNIQUE NOCASE, created_at)`
`tasks(id, title, notes, list_id, category_id, priority, due_date, recurrence, recurrence_source_id, completed_at, created_at, updated_at)`
`task_subtasks(id, task_id, title, completed, position, created_at, updated_at)`
`tags(id, name UNIQUE NOCASE, created_at)`
`task_tags(task_id, tag_id)`
`saved_task_views(id, name UNIQUE NOCASE, kind, list_id, search, category_id, priority, tag, created_at, updated_at)`

Key constraints:

- `task_lists`: only one default via partial unique index; Inbox protected in the service; delete restricted while non-empty.
- `tasks`: list FK restrict; category FK set null; recurrence source self-FK set null; priority in low/medium/high/urgent; recurrence in none/daily/weekly/monthly; recurring tasks require a due date.
- `tasks` unique partial index prevents duplicate recurrence successors.
- `tags` is shared between tasks and journal entries. Task cleanup deletes a tag only when no task and no journal entry uses it. Tag rename merges into an existing target; saved-view tag filters follow rename/delete.
- `task_subtasks` and `task_tags` cascade with their task; unused tags are cleaned by the service.
- `saved_task_views.kind` is one of `all_open`, `today`, `this_week`, `upcoming`, `overdue`, `completed`, `list`. List/category FKs set null; the service only persists a list view with a valid list.
- A name conflict is a database conflict and is surfaced to the user.

Saved-view filters map onto `TaskFilter` with status/due windows plus optional list/category/priority/tag/search. The mobile/sync boundary can reuse this model later.

### Goals (migration 2)

`goals(id, title, description, horizon, status, target_date, completed_at, created_at, updated_at)`
`goal_milestones(id, goal_id, title, due_date, completed_at, position, created_at, updated_at)`
`goal_tasks(goal_id, task_id, created_at)`

- Horizon: `short`/`long`; status: `active`/`completed`/`archived`.
- Milestones cascade with the goal and preserve manual ordering via `position`.
- `goal_tasks` is a separate many-to-many link table; tasks are not altered by goal creation. The service enforces a single primary goal per task through `set_task_goal`.
- Goal progress weights milestone completion and open/complete linked tasks.

### Calendar (migration 3)

`calendar_events(id, title, notes, location, event_date, start_minute, end_minute, recurrence, recurrence_end_date, reminder_minutes_before, created_at, updated_at)`

- All-day events have both start/end NULL; timed events require `0 <= start < end <= 1440`.
- Recurrence: none/daily/weekly/monthly; optional recurrence end date not before the event date.
- Occurrences are expanded at read time, not stored. Recurrence series are edited/deleted as a whole.
- Task due dates are projected in the UI from open tasks; they are not calendar rows.
- `reminder_minutes_before` is NULL or 0–10080 minutes. Timed events may have reminders; all-day events reject them. Reminders are expanded per occurrence and shown in-app and through `notify-send` while PCC is running. The reminder key is event id + occurrence date and is session-tracked.

### Reminders and check-ins (migration 14)

`reminders(id, title, notes, schedule, time_minute, once_date, weekdays, month_day, enabled, target_module, last_notified_on, created_at, updated_at)`
`reminder_logs(id, reminder_id, log_date, completed_at, note, created_at)`

- Schedule is `once`, `daily`, `weekly` or `monthly`. Once stores `once_date`; weekly stores comma-separated weekday labels; monthly stores `month_day` 1–31 and clamps to the last day of shorter months.
- `time_minute` is 0–1439 local wall time. Optional `target_module` must be a registered module id.
- One completion per `(reminder_id, log_date)`; logs cascade with the reminder. `last_notified_on` prevents duplicate notification sweeps on one local date.
- Reminders are independent records: the target module is a navigation link, not a foreign key. Any module can later add its own reminder creation shortcuts without owning reminder storage.
- The worker sweep marks notifications and sends best-effort `notify-send` notifications while PCC is running; in-app toasts are the fallback. There is no background daemon or offline notification scheduler.

### Journal (migration 4)

`journal_entries(id, entry_date UNIQUE, title, body, created_at, updated_at)`
`journal_entry_tags(entry_id, tag_id)`
`journal_entry_links(entry_id, target_type, target_id, created_at)`

- One entry per date. Body is Markdown; title may be empty.
- Tags reuse the global `tags` table and cascade with the entry.
- Links use `target_type` in task/goal/project and preserve `target_id`. There is no target FK because the target may live in one of several tables; the UI shows "not found" when a target is missing.
- Rendering/export is deterministic from the stored entry. Journal data is not sent to AI providers.

### Projects and sessions (migration 5)

`projects(id, name, description, status, start_date, target_date, repo_path, notes, created_at, updated_at, completed_at)`
`project_milestones(id, project_id, title, notes, due_date, completed_at, created_at, updated_at)`
`project_sessions(id, project_id, started_at, ended_at, note)`
`project_paused_timers(id, project_id, paused_at, note)`
`project_tasks(project_id, task_id, created_at)`
`project_wrapups(project_id PRIMARY KEY, project_name, start_date, target_date, completed_at, created_at, updated_at, total_seconds, session_count, active_days, first_session_at, last_session_at, longest_session_seconds, milestones_total, milestones_completed, tasks_total, tasks_completed, note)`

- Status: active/paused/completed/archived. Date order is validated.
- Completing a project (status change, update or create) stops its running session through the normal stop path, clears its paused timer if present, and stores a frozen wrap-up with total tracked seconds, session count, active local dates, first/last worked, longest session, milestone counts, linked-task counts and a closing note. The snapshot is separate from live sessions/tasks; later edits do not rewrite it. Reopening keeps the snapshot and re-completing replaces it. `ensure_wrapup` lazily captures one for legacy completed projects on first view.
- `project_wrapups` cascades with the project. Only one current snapshot per project is stored; prior completion cycles are not versioned. Task/milestone stats are captured at completion time.
- Status changes manage `completed_at` (preserved when archived; cleared when reactivated/paused).
- Sessions allow `ended_at NULL` for the running timer. A partial unique index permits at most one active session.
- Project task links are separate; the service enforces one primary project per task.
- `repo_path` is a local filesystem path, not a remote URL. Git inspection is read-only and requires the repository root.

### Wellness (migration 6)

`routines(id, name, description, schedule, weekdays, notes, archived, created_at, updated_at)`
`wellness_logs(id, routine_id, log_date, completed_at, note, created_at, updated_at)`

- Schedule: `daily` or `weekly`; weekly requires one or more weekdays stored as 0–6 (Monday–Sunday).
- Unique `(routine_id, log_date)` means a routine has at most one completion per date.
- Logs cascade with the routine. There is no log of failed/off-schedule days; unchecking removes the completion.

### Kitchen (migration 7)

`ingredients(id, name, category, stock_quantity, stock_unit, reorder_threshold, notes, aliases, location, expires_on, created_at, updated_at)`
`recipes(id, name, description, base_servings, prep_minutes, cook_minutes, notes, created_at, updated_at)`
`recipe_ingredients(id, recipe_id, ingredient_id, quantity, unit, note)`
`meal_slots(id, name, position, created_at, updated_at)`
`meal_plan_entries(id, plan_date, slot_id, recipe_id, servings, note, created_at, updated_at)`
`supplements(id, name, dosage, unit, schedule, notes, active, created_at, updated_at)`
`shopping_items(id, name, quantity, unit, checked, ingredient_id, created_at, updated_at)`
`supplement_intakes(id, supplement_id, taken_on, note, created_at)`

Key constraints:

- Ingredient quantity/threshold must be non-negative; units are free text and non-empty.
- Deleting an ingredient still referenced by a recipe is refused by foreign key (`ON DELETE RESTRICT`); deleting a shopping item's ingredient sets the link null.
- Recipes replace their ingredient rows transactionally. Recipe lines allow duplicate ingredients; the service aggregates requirements.
- Unit conversion is implemented for common mass/volume/count units. Incompatible units are a reported plan error, never silently converted.
- A stock deduction uses one transaction and fails if current stock changed/unavailable. The UI requires confirmation first; there is no automatic consumption.
- `meal_plan_entries` allows multiple rows for one `(plan_date, slot_id)`; each row cascades with its recipe/slot. `set_meal_plan_entry` replaces the whole slot and `add_meal_plan_entry` appends.
- Default slots are inserted structurally; users may add/rename/delete slots. Deleting a slot removes its planned entries after confirmation.
- Ingredient aliases are a comma-separated normalized list (trimmed, deduplicated case-insensitively, sorted) with a 20-alias cap. Location and expiry are optional; expiry is a local date.
- `supplement_intakes` has a unique `(supplement_id, taken_on)` and cascades with the supplement. Intake notes are trimmed. One mark per supplement/date is intentional in this version.
- There is no stock-movement ledger in migration 7; stock is the current quantity plus explicit deduction operations. Ingredient stock editing also does not create an audit row in this version.

### Inventory (migration 8)

`inventory_items(id, name, kind, category, description, quantity, unit, location, min_quantity, notes, manufacturer, model, part_number, package, purchase_date, purchase_price, purchase_source, datasheet_url, created_at, updated_at)`
`inventory_maintenance(id, item_id, performed_on, description, cost, next_due_on, created_at)`

- Kind: tool/equipment/component/consumable/other.
- Quantity/threshold non-negative; cost non-negative; next maintenance date not before performed date.
- Purchase price is non-negative when present; purchase date is optional local date. Datasheet URL must be http(s) when present.
- Maintenance cascades with its item. Low stock is derived, not stored.
- Part/purchase fields are stored on the item. The item QR payload is derived from id, name, part number, location, quantity and unit; no QR data is stored.

## 5. Task filter semantics

`TaskFilter` supports:

- status: open/completed/all;
- due: any/today/this Monday–Sunday week/upcoming/overdue/no-date;
- optional list, category, priority, tag;
- case-insensitive search over title/notes;
- optional SQL limit.

Open tasks order by nulls-last due date, priority, then creation. Completed history orders by completion time descending. Saved views store a base kind plus optional search/category/priority/tag; the app applies the resulting filter.

## 6. Configuration file

Default path: `~/.config/personal-command-center/config.toml`.

Abridged current shape:

```toml
schema_version = 7

[appearance]
theme = "dark"
accent = "teal"
density = "comfortable"

[window]
width = 1440.0
height = 900.0
start_maximized = true

[navigation]
last_module = "home"

[[navigation.modules]]
id = "home"
visible = true
# every registered module, in order

[[dashboard.widgets]]
id = "quick_capture"
enabled = true
size = "full"
# every registered widget, in order

[ai]
panel_open = false
provider = "deepseek"
endpoint = "https://api.deepseek.com"
model = "deepseek-chat"

[backup]
auto_backup = true
interval_hours = 24

[startup]
launch_at_login = false

[journal]
prompts = ["What did I accomplish today?", "What did I learn?", "What problems did I encounter?", "What should I do tomorrow?", "Additional notes"]
obsidian_vault = "/home/you/Documents/MyVault"
obsidian_folder = "PCC Journal"

[shortcuts]
search = "Ctrl+K"
new_task = "Ctrl+Shift+N"
ai_panel = "Ctrl+J"
settings = "Ctrl+Comma"
modules = ["Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8", "Ctrl+9"]

[sounds]
enabled = true
volume = 55

[github_backup]
enabled = false
repository = ""
branch = "main"
schedule = "manual"
time_minute = 1260
weekday = 0
last_success_at = ""
last_commit_sha = ""
```

Properties:

- Every field has a serde default; sections can be missing.
- Unknown module/widget ids are preserved; missing built-ins are appended.
- Essential modules are always visible. Unavailable widgets are forced disabled.
- Schema 2 upgrades from schema 1 by enabling newly available Home widgets (goal progress, journal, active projects, active timer, upcoming events, daily routines, meal plan, stock alerts) once, preserving order/width. Unknown ids remain preserved.
- Schema 3 adds `[shortcuts]` with global binding defaults; a schema-2 config receives the defaults on normalization. Missing/empty module bindings are filled to nine entries. Invalid or duplicate bindings are reported in Settings and fall back/first-match at runtime.
- Schema 4 enables the Wellness rhythm and Recent activity Home widgets once for configs older than schema 4. Later user choices are respected. Both widgets are derived from existing local records; no recent-activity table is stored.
- Schema 5 adds optional Obsidian vault/folder settings to the journal config. An empty vault disables writes; a relative vault path or folder traversal is rejected. The subfolder defaults to `PCC Journal`.
- Schema 6 adds `[sounds]` with `enabled` (default true) and `volume` 0–100 (default 55). Older configs gain the defaults on load. Sound WAVs are generated on demand under `sounds/`; deleting that directory is safe.
- Schema 7 adds `[github_backup]` with repository, branch, schedule (`manual/hourly/daily/weekly`), local time, weekday and last-success metadata. The GitHub token is **not** stored here; it lives in the OS keyring under `service=personal-command-center, purpose=github-backup` with a session-only fallback.
- A schema newer than this build is refused.
- Malformed files are not overwritten; the app uses in-memory defaults, disables saving and shows a warning.
- Saves are atomic (temp → sync → rename), mode 0600 on Unix, debounced and flushed on exit.
- AI keys are not part of this file. `external_requests_enabled` remains in the schema for compatibility but is not used to trigger requests; the app always requires an explicit user action (Send/Enter or Stop & transcribe).
- The endpoint must be an `http://` or `https://` URL. A key-like value is masked in Settings and rejected as an endpoint; the app offers an explicit move-to-session-key action and resets the endpoint to the provider default.
- Session API keys live only in memory in `SessionCredentialStore`.

## 7. Backup and recovery

- Backups are standalone SQLite files: `pcc-backup-YYYYMMDD-HHMMSS.sqlite3` with collision suffix.
- Process: refuse overwrite → write to `.partial` → close → `PRAGMA integrity_check` → publish only on `ok` → atomic rename.
- Automatic backups run at startup when enabled and older than the interval (default 24 hours).
- Manual backup runs from Settings. There is no retention UI yet.
- WAL contents are included through SQLite's backup API.
- Settings lists backups and offers a confirmed restore. Restore validates the source with an integrity check and a schema-version check, creates a safety backup of the current database, copies the source into the live connection, runs pending migrations, and verifies integrity. A failed final check attempts to restore the safety copy.
- Restore refuses in-memory databases, non-PCC SQLite files, newer-schema backups, the live database path, and while a backup or integrity worker is active. The app shows a blocked restore screen until it finishes.
- Manual restore while the app is closed remains possible by replacing the database with a verified backup.

### Sound effects

- Eight short mono 16-bit WAV effects are synthesized in memory at 44.1 kHz from additive sine partials and envelopes; no audio crate, network or asset file is downloaded.
- `[sounds]` in config controls enabled/volume. Cached WAVs are named by effect and volume under `sounds/`.
- Playback runs on a dedicated `pcc-sounds` worker that tries `pw-play`, `paplay`, `aplay`, `ffplay`, `play` and `mpv` in order. Missing players or an unavailable audio server are silent; the UI never blocks or shows a failure toast.
- Hooks are explicit at meaningful actions (task/reminder/routine/timer/save/AI/export/backup milestones) plus error toasts. The engine is app-layer because audio playback and worker orchestration are desktop concerns; `pcc-life`, `pcc-tasks` and `pcc-storage` stay audio-free.

### GitHub backup

- Opt-in Settings card: `owner/repo` (or GitHub URL), branch, `manual/hourly/daily/weekly` schedule, local time, weekday, token and last-success metadata.
- Token is stored in the OS keyring via `secret-tool` under a dedicated purpose; it is never written to TOML, SQLite, logs, commit messages or the backup JSON. If the keyring is unavailable the token can live for the session only.
- The background worker opens its own SQLite connection, builds the same full export plus an `attachments.tar.gz` archive of managed attachments, and commits only `pcc-backup/` (backup.json, README.md, optional attachments archive) to the chosen branch through the GitHub Git Data API. Unrelated repo files are preserved via `base_tree`; an empty repository is bootstrapped through the Contents API, and a missing branch is created.
- Each run creates a commit; GitHub history is the version history. Schedules run only while PCC is open, anchored to the last success; failed runs back off before retrying. The app never force-pushes or deletes the repository.
- The backup is an off-site copy of the export, not an automated restore path. Local SQLite backup/restore remains the recovery mechanism, and the backup contains personal data so private repositories are strongly recommended.

### Full local data export

- Settings → Data → Export all data runs a background worker with its own SQLite connection.
- The worker writes `exports/full/pcc-full-export-<UTC timestamp>.json`, including every data-module record, reminder records/logs, sanitized settings and an attachments manifest.
- API keys stay in the OS keyring and are absent from the export. A key-like non-URL AI endpoint is cleared. Attachments are listed by relative path and copied separately.
- Exports never overwrite an existing file; a collision suffix is added. The export is a data record, not a replacement for a SQLite backup.

## 8. Eframe state

`window-state.ron` is owned by eframe and stores window geometry, scale, maximized/fullscreen and egui memory. First launch can maximize once when no state exists. This is not a data backup.

## 9. Autostart entry

`$XDG_CONFIG_HOME/autostart/personal-command-center.desktop` contains standard desktop-entry fields and the marker `X-PCC-Managed=true`. The service refuses to overwrite/delete unmanaged files. Disabling removes only its own entry. Hyprland support is a copyable snippet; the app never edits Hyprland configuration.

## 10. Integrity and limitations

- `PRAGMA integrity_check` runs in the background from Settings.
- Backup creation verifies integrity before publish.
- Migration failures roll back.
- Invalid config files are protected from overwrite.
- No encryption at rest. Protect the filesystem account and backups.
- API keys are not written to the database or configuration. They are stored in the OS keyring via `secret-tool` and cached in memory; if the keyring is unavailable they remain session-only. The AI chat transcript, tool results and write previews are in memory only. AI tools read selected fields through services; no tool-output table is stored. Temporary voice recordings live under the data directory while recording and are deleted after transcription.
