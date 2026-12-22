# Data model and storage

Schema version: 1. Configuration schema: 1.

Application data is local. There is no server database, user account or cloud copy.

## 1. Locations

Default Linux paths:

```text
~/.config/personal-command-center/config.toml
~/.local/share/personal-command-center/pcc.sqlite3
~/.local/share/personal-command-center/backups/
~/.local/share/personal-command-center/attachments/
~/.local/share/personal-command-center/window-state.ron
~/.local/share/personal-command-center/updates/
```

`PCC_CONFIG_DIR` and `PCC_DATA_DIR` override the two roots and must be absolute. The backup, attachment, update-download and eframe state paths are derived from those roots.

### Installation and update files

The user-level application installation is separate from user data:

```text
~/.local/opt/pcc/versions/<version>/bin/personal-command-center
~/.local/opt/pcc/current  -> versions/<version>
~/.local/opt/pcc/previous -> versions/<older-version>
~/.local/bin/personal-command-center -> ~/.local/opt/pcc/current/bin/personal-command-center
~/.local/share/applications/personal-command-center.desktop
~/.local/share/icons/hicolor/scalable/apps/personal-command-center.svg
```

`PCC_INSTALL_ROOT` and `PCC_BIN_DIR` can override the install and launcher paths for development or custom user layouts. `install.sh` writes managed markers into the desktop entry and icon and refuses to replace unmanaged files.

The updater download cache (`.../updates/`) is application-owned cache data. Installation, update, rollback and uninstall never modify the SQLite database, configuration, backups or attachments. Version directories are immutable once installed; the `current` symlink selects the running version. The previous version directory and `previous` symlink are retained for recovery.

Release packages contain a `VERSION` file and `bin/personal-command-center`; their archive name is `pcc-<version>-<target-triple>.tar.gz`. A `SHA256SUMS` asset lists the archive digest. `VERSION` must match the release version before the updater accepts the package.

The attachment directory is reserved for future recipes/photos/manuals. Binary assets are not stored in ordinary SQLite records.

## 2. SQLite conventions

- SQLite is bundled through `rusqlite`/`libsqlite3-sys`; the runtime does not depend on a system database server.
- `PRAGMA foreign_keys = ON` on every connection.
- File databases use WAL and `synchronous=NORMAL`.
- Busy timeout: 5 seconds.
- Database operations use `Arc<Mutex<Connection>>`; the desktop UI and background workers share the handle safely.
- `Database::backup_to` and file-backed integrity checks use separate connections to avoid holding the UI connection during the whole file operation.
- Writes that touch multiple tables are transactions.
- `Database::open` creates missing parent directories, opens the file and applies migrations.
- Migration state is recorded in `schema_migrations`. A database with a higher schema version than the running build is refused with a clear error.
- The default Inbox is structural application data, seeded once by migration 1. No sample tasks or personal content are seeded.

Canonical time rules:

- Event/change timestamps are UTC RFC3339 strings with milliseconds (`to_rfc3339_opts(..., Millis, true)`).
- Task due dates are local calendar dates stored as `YYYY-MM-DD` (no time or timezone).
- Local-timezone conversion happens at display boundaries.
- Backups use UTC in file names for uniqueness; Settings displays local times.

Identifiers:

- All entities use random UUIDv4 strings, exposed as typed wrappers in `pcc-tasks` (`TaskId`, `TaskListId`, `TaskCategoryId`, `SubtaskId`).
- Default Inbox id is the literal `00000000-0000-4000-8000-000000000001`. It is a reserved structural id, not a random entity.
- IDs are stable across edits and suitable for future synchronization adapters.

## 3. Migration log

| Version | Name | Summary |
| --- | --- | --- |
| 1 | `tasks_and_lists` | Creates `schema_migrations`, task lists, categories, tasks, subtasks, tags, join table, indexes and the default Inbox. |

Rules:

- Never edit a migration that has shipped. Append a new version.
- Each migration runs in its own transaction and records `(version, name, applied_at)`.
- Add a row to this log and update [AI_CONTEXT.md](AI_CONTEXT.md) for every schema change.
- Data transforms inside migrations should be deterministic and tested on an existing database, not just a new one.

Future migrations will cover goals, journal entries, calendar events, wellness records, kitchen/inventory tables, projects/time sessions and project-Git metadata. Do not pre-create tables for unapproved future features merely to look complete.

## 4. Schema version 1

### `schema_migrations`

```text
version      INTEGER PRIMARY KEY NOT NULL
name         TEXT NOT NULL
applied_at   TEXT NOT NULL
```

Created by the migration runner before applying app migrations.

### `task_lists`

```text
id            TEXT PRIMARY KEY NOT NULL
name          TEXT NOT NULL COLLATE NOCASE UNIQUE
color         TEXT NOT NULL
is_default    INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0,1))
created_at    TEXT NOT NULL
updated_at    TEXT NOT NULL
```

Additional index:

```text
CREATE UNIQUE INDEX idx_task_lists_single_default
ON task_lists (is_default) WHERE is_default = 1;
```

Rules:

- Names are unique case-insensitively.
- Only one row can be the default list.
- The default Inbox can be renamed/recoloured but cannot be deleted.
- A non-empty list cannot be deleted; tasks must be moved or removed first.
- `color` is validated in the service as `#RRGGBB` and normalised to uppercase.

### `task_categories`

```text
id         TEXT PRIMARY KEY NOT NULL
name       TEXT NOT NULL COLLATE NOCASE UNIQUE
created_at TEXT NOT NULL
```

Deleting a category sets `tasks.category_id` to NULL via foreign key; it does not delete tasks. There is no colour or ordering column yet.

### `tasks`

```text
id                    TEXT PRIMARY KEY NOT NULL
title                 TEXT NOT NULL CHECK (length(trim(title)) > 0)
notes                 TEXT NOT NULL DEFAULT ''
list_id               TEXT NOT NULL
category_id           TEXT
priority              TEXT NOT NULL CHECK (priority IN ('low','medium','high','urgent'))
due_date              TEXT
recurrence            TEXT NOT NULL DEFAULT 'none'
                      CHECK (recurrence IN ('none','daily','weekly','monthly'))
recurrence_source_id  TEXT
completed_at          TEXT
created_at            TEXT NOT NULL
updated_at            TEXT NOT NULL
```

Foreign keys:

- `list_id → task_lists(id) ON UPDATE CASCADE ON DELETE RESTRICT`
- `category_id → task_categories(id) ON UPDATE CASCADE ON DELETE SET NULL`
- `recurrence_source_id → tasks(id) ON UPDATE CASCADE ON DELETE SET NULL`

Checks:

- due date, when present, must have SQL date-shape `YYYY-MM-DD`;
- a recurring task must have a due date;
- priority and recurrence values are constrained.

Indexes:

```text
idx_tasks_due_date            (due_date)
idx_tasks_completed_at        (completed_at)
idx_tasks_list_id             (list_id)
idx_tasks_category_id         (category_id)
idx_tasks_recurrence_source   UNIQUE (recurrence_source_id)
                              WHERE recurrence_source_id IS NOT NULL
```

Semantics:

- `completed_at` is NULL for open tasks and UTC for completed tasks.
- Recurring task completion generates at most one successor. The successor has:
  - a fresh task UUID;
  - the next computed due date;
  - the same title, notes, list, category, priority, recurrence and tags;
  - reset subtasks with fresh ids;
  - `recurrence_source_id = original task id`.
- Completing the original a second time does not create another successor: the existing row with that source id is returned/used.
- Reopening does not delete an already generated successor.
- Service validation enforces title length (300), note length (50,000), tag limits (24 tags × 40 chars), subtask limit (50) and empty-input rules.
- `TaskPriority` derives Low/Medium/High/Urgent; default Medium.
- `TaskRecurrence` is None/Daily/Weekly/Monthly; default None.
- Monthly recurrence advances by whole months and clamps to the last valid day. A future series-anchor field is needed to prevent drift after February-like months.

### `task_subtasks`

```text
id          TEXT PRIMARY KEY NOT NULL
task_id     TEXT NOT NULL
title       TEXT NOT NULL CHECK (length(trim(title)) > 0)
completed   INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1))
position    INTEGER NOT NULL DEFAULT 0
created_at  TEXT NOT NULL
updated_at  TEXT NOT NULL
```

Foreign key:

- `task_id → tasks(id) ON UPDATE CASCADE ON DELETE CASCADE`

Index:

```text
idx_task_subtasks_task_order (task_id, position)
```

Subtask ids are preserved through edits when supplied. New subtasks receive UUIDs. The service deduplicates ids and initialises positions from display order.

### `tags` and `task_tags`

```text
tags:
id         TEXT PRIMARY KEY NOT NULL
name       TEXT NOT NULL COLLATE NOCASE UNIQUE
created_at TEXT NOT NULL

task_tags:
task_id TEXT NOT NULL
tag_id  TEXT NOT NULL
PRIMARY KEY (task_id, tag_id)
FOREIGN KEY task_id → tasks(id) ON UPDATE CASCADE ON DELETE CASCADE
FOREIGN KEY tag_id  → tags(id)  ON UPDATE CASCADE ON DELETE CASCADE
```

Index:

```text
idx_task_tags_tag_id (tag_id)
```

Tags are generated from task edits. The service removes leading `#`, trims, rejects commas/line breaks, limits length, case-insensitively deduplicates and sorts for display. Tag rows with no remaining joins are deleted. There is no separate tag-colour/management UI yet.

## 5. Task filtering semantics

`TaskFilter` composes:

- status: Open / Completed / All;
- due window:
  - Today = `due_date = local today`;
  - ThisWeek = due date within the Monday-to-Sunday calendar week containing today;
  - Upcoming = `due_date > today`;
  - Overdue = `due_date < today`;
  - NoDue = `due_date IS NULL`;
- optional list, category, priority, tag;
- case-insensitive search over title/notes using SQLite `instr(lower(...), lower(...))`;
- optional SQL `LIMIT`.

Open tasks are ordered by nulls-last due date, then priority (urgent first), then creation time. Completed history is ordered by completion time descending. The current daily/weekly views are fixed filters over the same task table; saved user-defined view records are not yet implemented.

## 6. Configuration file

Default path: `~/.config/personal-command-center/config.toml`.

Shape (abridged; the registry currently adds all module/widget entries):

```toml
schema_version = 1

[appearance]
theme = "dark"              # dark | light
accent = "teal"             # teal | blue | violet | amber | rose
density = "comfortable"     # comfortable | compact

[window]
width = 1440.0
height = 900.0
start_maximized = true

[navigation]
last_module = "home"

[[navigation.modules]]
id = "home"
visible = true
# ... one entry per built-in module, in sidebar order

[[dashboard.widgets]]
id = "quick_capture"
enabled = true
size = "full"               # full | half
# ... one entry per built-in widget

[ai]
panel_open = false
provider = "deepseek"
endpoint = "https://api.deepseek.com"
model = "deepseek-chat"
external_requests_enabled = false  # forced false in this phase

[backup]
auto_backup = true
interval_hours = 24

[startup]
launch_at_login = false
```

Important properties:

- Every field has a serde default; the file can omit sections.
- Unknown module/widget ids are preserved on save but ignored by current UI when they are not in the registry.
- Missing built-in entries are appended during normalization.
- Essential modules are forced visible.
- Unavailable/planned widgets are forced disabled.
- `schema_version` greater than the build's supported version is refused.
- A malformed file yields an error; the app uses defaults in memory, disables writes for the session and shows a warning. It does not overwrite the file.
- Saves are atomic: temp file → file sync → rename, mode 0600 on Unix.
- Exactly one config write is debounced after changes. It is also flushed on exit.
- No API keys or other secrets live in this file.

Configuration source of truth:

- appearance, module order/visibility, dashboard, AI preferences, backup preferences, startup preference: `config.toml`;
- last module: `[navigation] last_module`;
- AI panel visibility: `[ai] panel_open`;
- window geometry/egui layout state: `window-state.ron` (framework-owned);
- currently opened modal/editor contents: in-memory only and intentionally not persisted.

## 7. Backup format

- A backup is a normal standalone SQLite database file.
- Name pattern: `pcc-backup-YYYYMMDD-HHMMSS.sqlite3` (UTC; suffix `-1`, `-2`, … if a name exists).
- The successful backup process:
  1. refuse an existing destination;
  2. write SQLite backup pages to `<name>.partial`;
  3. close the destination;
  4. run `PRAGMA integrity_check`;
  5. refuse to publish if the result is not exactly `ok`;
  6. rename the verified partial file into place.
- Automatic backups run at startup only when enabled and when the latest backup is older than the configured interval (default 24 hours).
- Manual backups run from Settings. Checks and errors surface as toasts.
- There is no backup deletion/retention UI and no automated restore yet.
- Because backups use SQLite's backup API, WAL contents are included in the backup database.

A manual restore while the application is closed is possible by replacing `pcc.sqlite3` with a verified backup. Automated restore is tracked as the next reliability task.

## 8. Eframe state

`window-state.ron` is owned by eframe/egui and contains:

- normal window geometry/position, scale factor and maximized/fullscreen state;
- egui memory, including some panel/scroll/user-interface state.

The app also has an explicit one-time maximize path for the first run when no state file exists. Once the state file exists, restored geometry is respected. This RON state is not a data backup and should not be edited as application configuration.

## 9. Autostart entry

Default, explicitly opt-in location:

```text
$XDG_CONFIG_HOME/autostart/personal-command-center.desktop
```

The file includes:

- a `[Desktop Entry]` with name/exec/type/terminal/categories;
- `Hidden=false` and `X-GNOME-Autostart-enabled=true`;
- the marker `X-PCC-Managed=true`.

The service refuses to overwrite/delete a file at that path without the marker. Disabling removes only that managed file. Hyprland users receive a copyable `exec-once = "..."` snippet only; the application never edits Hyprland config.

## 10. Data integrity and recovery

- `PRAGMA integrity_check` is available from Settings and runs in a background worker.
- A backup is integrity-checked before publication.
- Schema migration failures roll back their transaction.
- Invalid config files are protected from overwrite.
- Fatal database-open errors show a Retry/Quit screen with the diagnostic and instructions.
- Automated restore is not implemented, so a corrupted live database currently requires manual recovery from a backup while the application is closed.
- There is no encryption at rest in this milestone. Protect the filesystem account accordingly.
