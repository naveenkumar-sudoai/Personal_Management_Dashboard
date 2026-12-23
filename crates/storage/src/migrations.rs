//! Versioned SQLite schema migrations.
//!
//! Every schema change must add a new migration with a higher, never-reused
//! version. Applied migrations are recorded in `schema_migrations` and each one
//! runs in its own transaction. Never edit a released migration in place.

use pcc_core::{PccError, Result};
use rusqlite::{Connection, params};

/// One immutable schema migration.
#[derive(Clone, Copy, Debug)]
pub struct Migration {
    /// Monotonically increasing version.
    pub version: i64,
    /// Human-readable name recorded in `schema_migrations`.
    pub name: &'static str,
    /// SQL executed exactly once.
    pub sql: &'static str,
}

/// All migrations known to this build.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "tasks_and_lists",
        sql: r#"
CREATE TABLE task_lists (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    color TEXT NOT NULL,
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_task_lists_single_default
    ON task_lists (is_default)
    WHERE is_default = 1;

CREATE TABLE task_categories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    created_at TEXT NOT NULL
);

CREATE TABLE tasks (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes TEXT NOT NULL DEFAULT '',
    list_id TEXT NOT NULL,
    category_id TEXT,
    priority TEXT NOT NULL CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
    due_date TEXT,
    recurrence TEXT NOT NULL DEFAULT 'none'
        CHECK (recurrence IN ('none', 'daily', 'weekly', 'monthly')),
    recurrence_source_id TEXT,
    completed_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (list_id) REFERENCES task_lists (id)
        ON UPDATE CASCADE
        ON DELETE RESTRICT,
    FOREIGN KEY (category_id) REFERENCES task_categories (id)
        ON UPDATE CASCADE
        ON DELETE SET NULL,
    FOREIGN KEY (recurrence_source_id) REFERENCES tasks (id)
        ON UPDATE CASCADE
        ON DELETE SET NULL,
    CHECK (due_date IS NULL OR due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (recurrence = 'none' OR due_date IS NOT NULL)
);

CREATE INDEX idx_tasks_due_date ON tasks (due_date);
CREATE INDEX idx_tasks_completed_at ON tasks (completed_at);
CREATE INDEX idx_tasks_list_id ON tasks (list_id);
CREATE INDEX idx_tasks_category_id ON tasks (category_id);
CREATE UNIQUE INDEX idx_tasks_recurrence_source
    ON tasks (recurrence_source_id)
    WHERE recurrence_source_id IS NOT NULL;

CREATE TABLE task_subtasks (
    id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (task_id) REFERENCES tasks (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_task_subtasks_task_order ON task_subtasks (task_id, position);

CREATE TABLE tags (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    created_at TEXT NOT NULL
);

CREATE TABLE task_tags (
    task_id TEXT NOT NULL,
    tag_id TEXT NOT NULL,
    PRIMARY KEY (task_id, tag_id),
    FOREIGN KEY (task_id) REFERENCES tasks (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (tag_id) REFERENCES tags (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_task_tags_tag_id ON task_tags (tag_id);

-- The Inbox is structural application data, not sample content.
INSERT INTO task_lists (id, name, color, is_default, created_at, updated_at)
VALUES (
    '00000000-0000-4000-8000-000000000001',
    'Inbox',
    '#2DD4BF',
    1,
    strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
);
"#,
    },
    Migration {
        version: 2,
        name: "goals_and_milestones",
        sql: r#"
CREATE TABLE goals (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT NOT NULL DEFAULT '',
    horizon TEXT NOT NULL DEFAULT 'short' CHECK (horizon IN ('short', 'long')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'archived')),
    target_date TEXT,
    completed_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (target_date IS NULL OR target_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_goals_status ON goals (status);
CREATE INDEX idx_goals_target_date ON goals (target_date);

CREATE TABLE goal_milestones (
    id TEXT PRIMARY KEY NOT NULL,
    goal_id TEXT NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    due_date TEXT,
    completed_at TEXT,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (goal_id) REFERENCES goals (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (due_date IS NULL OR due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_goal_milestones_goal_order ON goal_milestones (goal_id, position);

CREATE TABLE goal_tasks (
    goal_id TEXT NOT NULL,
    task_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (goal_id, task_id),
    FOREIGN KEY (goal_id) REFERENCES goals (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (task_id) REFERENCES tasks (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_goal_tasks_task_id ON goal_tasks (task_id);
"#,
    },
    Migration {
        version: 3,
        name: "calendar_events",
        sql: r#"
CREATE TABLE calendar_events (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes TEXT NOT NULL DEFAULT '',
    location TEXT NOT NULL DEFAULT '',
    event_date TEXT NOT NULL,
    start_minute INTEGER,
    end_minute INTEGER,
    recurrence TEXT NOT NULL DEFAULT 'none'
        CHECK (recurrence IN ('none', 'daily', 'weekly', 'monthly')),
    recurrence_end_date TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (event_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (recurrence_end_date IS NULL OR recurrence_end_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (
        (start_minute IS NULL AND end_minute IS NULL)
        OR (
            start_minute IS NOT NULL AND end_minute IS NOT NULL
            AND start_minute >= 0 AND end_minute <= 1440 AND start_minute < end_minute
        )
    ),
    CHECK (recurrence != 'none' OR recurrence_end_date IS NULL),
    CHECK (recurrence_end_date IS NULL OR recurrence_end_date >= event_date)
);

CREATE INDEX idx_calendar_events_date ON calendar_events (event_date);
"#,
    },
    Migration {
        version: 4,
        name: "journal_entries",
        sql: r#"
CREATE TABLE journal_entries (
    id TEXT PRIMARY KEY NOT NULL,
    entry_date TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (entry_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_journal_entries_date ON journal_entries (entry_date);

CREATE TABLE journal_entry_tags (
    entry_id TEXT NOT NULL,
    tag_id TEXT NOT NULL,
    PRIMARY KEY (entry_id, tag_id),
    FOREIGN KEY (entry_id) REFERENCES journal_entries (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (tag_id) REFERENCES tags (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_journal_entry_tags_tag_id ON journal_entry_tags (tag_id);

CREATE TABLE journal_entry_links (
    entry_id TEXT NOT NULL,
    target_type TEXT NOT NULL CHECK (target_type IN ('task', 'goal', 'project')),
    target_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (entry_id, target_type, target_id),
    FOREIGN KEY (entry_id) REFERENCES journal_entries (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_journal_entry_links_target ON journal_entry_links (target_type, target_id);
"#,
    },
    Migration {
        version: 5,
        name: "projects_and_sessions",
        sql: r#"
CREATE TABLE projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'completed', 'archived')),
    start_date TEXT,
    target_date TEXT,
    repo_path TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT,
    CHECK (start_date IS NULL OR start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (target_date IS NULL OR target_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (start_date IS NULL OR target_date IS NULL OR target_date >= start_date)
);

CREATE INDEX idx_projects_status ON projects (status);

CREATE TABLE project_milestones (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes TEXT NOT NULL DEFAULT '',
    due_date TEXT,
    completed_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (due_date IS NULL OR due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_project_milestones_project_id ON project_milestones (project_id);

CREATE TABLE project_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    note TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (project_id) REFERENCES projects (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (ended_at IS NULL OR ended_at >= started_at)
);

CREATE INDEX idx_project_sessions_project_id ON project_sessions (project_id);
CREATE UNIQUE INDEX idx_project_sessions_one_active
    ON project_sessions ((1)) WHERE ended_at IS NULL;

CREATE TABLE project_tasks (
    project_id TEXT NOT NULL,
    task_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (project_id, task_id),
    FOREIGN KEY (project_id) REFERENCES projects (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (task_id) REFERENCES tasks (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_project_tasks_task_id ON project_tasks (task_id);
"#,
    },
    Migration {
        version: 6,
        name: "wellness_routines",
        sql: r#"
CREATE TABLE routines (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    schedule TEXT NOT NULL DEFAULT 'daily' CHECK (schedule IN ('daily', 'weekly')),
    weekdays TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (schedule != 'weekly' OR length(trim(weekdays)) > 0)
);

CREATE TABLE wellness_logs (
    id TEXT PRIMARY KEY NOT NULL,
    routine_id TEXT NOT NULL,
    log_date TEXT NOT NULL,
    completed_at TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (routine_id, log_date),
    FOREIGN KEY (routine_id) REFERENCES routines (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (log_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_wellness_logs_date ON wellness_logs (log_date);
"#,
    },
    Migration {
        version: 7,
        name: "kitchen",
        sql: r#"
CREATE TABLE ingredients (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    category TEXT NOT NULL DEFAULT '',
    stock_quantity REAL NOT NULL DEFAULT 0 CHECK (stock_quantity >= 0),
    stock_unit TEXT NOT NULL CHECK (length(trim(stock_unit)) > 0),
    reorder_threshold REAL NOT NULL DEFAULT 0 CHECK (reorder_threshold >= 0),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_ingredients_name ON ingredients (name COLLATE NOCASE);

CREATE TABLE recipes (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    base_servings INTEGER NOT NULL CHECK (base_servings > 0),
    prep_minutes INTEGER NOT NULL DEFAULT 0 CHECK (prep_minutes >= 0),
    cook_minutes INTEGER NOT NULL DEFAULT 0 CHECK (cook_minutes >= 0),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE recipe_ingredients (
    id TEXT PRIMARY KEY NOT NULL,
    recipe_id TEXT NOT NULL,
    ingredient_id TEXT NOT NULL,
    quantity REAL NOT NULL CHECK (quantity > 0),
    unit TEXT NOT NULL CHECK (length(trim(unit)) > 0),
    note TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (recipe_id) REFERENCES recipes (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (ingredient_id) REFERENCES ingredients (id)
        ON UPDATE CASCADE
        ON DELETE RESTRICT
);

CREATE INDEX idx_recipe_ingredients_recipe ON recipe_ingredients (recipe_id);
CREATE INDEX idx_recipe_ingredients_ingredient ON recipe_ingredients (ingredient_id);

CREATE TABLE meal_slots (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    position INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE meal_plan_entries (
    id TEXT PRIMARY KEY NOT NULL,
    plan_date TEXT NOT NULL,
    slot_id TEXT NOT NULL,
    recipe_id TEXT NOT NULL,
    servings INTEGER NOT NULL CHECK (servings > 0),
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (plan_date, slot_id),
    FOREIGN KEY (slot_id) REFERENCES meal_slots (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (recipe_id) REFERENCES recipes (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (plan_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

CREATE INDEX idx_meal_plan_entries_date ON meal_plan_entries (plan_date);

CREATE TABLE supplements (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    dosage REAL NOT NULL DEFAULT 0 CHECK (dosage >= 0),
    unit TEXT NOT NULL DEFAULT '',
    schedule TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE shopping_items (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    quantity REAL NOT NULL DEFAULT 1 CHECK (quantity >= 0),
    unit TEXT NOT NULL DEFAULT '',
    checked INTEGER NOT NULL DEFAULT 0 CHECK (checked IN (0, 1)),
    ingredient_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (ingredient_id) REFERENCES ingredients (id)
        ON UPDATE CASCADE
        ON DELETE SET NULL
);

INSERT INTO meal_slots (id, name, position, created_at, updated_at)
VALUES
    ('00000000-0000-4000-8000-000000000201', 'Breakfast', 0, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ('00000000-0000-4000-8000-000000000202', 'Lunch', 1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ('00000000-0000-4000-8000-000000000203', 'Dinner', 2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ('00000000-0000-4000-8000-000000000204', 'Snack', 3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
"#,
    },
    Migration {
        version: 8,
        name: "inventory",
        sql: r#"
CREATE TABLE inventory_items (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL DEFAULT 'tool'
        CHECK (kind IN ('tool', 'equipment', 'component', 'consumable', 'other')),
    category TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity REAL NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    unit TEXT NOT NULL DEFAULT 'pcs',
    location TEXT NOT NULL DEFAULT '',
    min_quantity REAL NOT NULL DEFAULT 0 CHECK (min_quantity >= 0),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_inventory_items_kind ON inventory_items (kind);
CREATE INDEX idx_inventory_items_name ON inventory_items (name COLLATE NOCASE);

CREATE TABLE inventory_maintenance (
    id TEXT PRIMARY KEY NOT NULL,
    item_id TEXT NOT NULL,
    performed_on TEXT NOT NULL,
    description TEXT NOT NULL CHECK (length(trim(description)) > 0),
    cost REAL,
    next_due_on TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (item_id) REFERENCES inventory_items (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (performed_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (next_due_on IS NULL OR next_due_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    CHECK (cost IS NULL OR cost >= 0),
    CHECK (next_due_on IS NULL OR next_due_on >= performed_on)
);

CREATE INDEX idx_inventory_maintenance_item ON inventory_maintenance (item_id);
"#,
    },
    Migration {
        version: 9,
        name: "saved_task_views",
        sql: r#"
CREATE TABLE saved_task_views (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL
        CHECK (kind IN ('all_open', 'today', 'this_week', 'upcoming', 'overdue', 'completed', 'list')),
    list_id TEXT,
    search TEXT NOT NULL DEFAULT '',
    category_id TEXT,
    priority TEXT,
    tag TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (list_id) REFERENCES task_lists (id)
        ON UPDATE CASCADE
        ON DELETE SET NULL,
    FOREIGN KEY (category_id) REFERENCES task_categories (id)
        ON UPDATE CASCADE
        ON DELETE SET NULL,
    CHECK (priority IS NULL OR priority IN ('low', 'medium', 'high', 'urgent'))
);

CREATE INDEX idx_saved_task_views_kind ON saved_task_views (kind);
"#,
    },
    Migration {
        version: 10,
        name: "calendar_reminders",
        sql: r#"
ALTER TABLE calendar_events ADD COLUMN reminder_minutes_before INTEGER
    CHECK (
        reminder_minutes_before IS NULL
        OR (reminder_minutes_before >= 0 AND reminder_minutes_before <= 10080)
    );
"#,
    },
    Migration {
        version: 11,
        name: "inventory_part_details",
        sql: r#"
ALTER TABLE inventory_items ADD COLUMN manufacturer TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN model TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN part_number TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN package TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN purchase_date TEXT;
ALTER TABLE inventory_items ADD COLUMN purchase_price REAL
    CHECK (purchase_price IS NULL OR (purchase_price >= 0 AND purchase_price <= 1000000000000));
ALTER TABLE inventory_items ADD COLUMN purchase_source TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN datasheet_url TEXT NOT NULL DEFAULT '';
"#,
    },
    Migration {
        version: 12,
        name: "kitchen_aliases_expiry_and_intakes",
        sql: r#"
ALTER TABLE ingredients ADD COLUMN aliases TEXT NOT NULL DEFAULT '';
ALTER TABLE ingredients ADD COLUMN location TEXT NOT NULL DEFAULT '';
ALTER TABLE ingredients ADD COLUMN expires_on TEXT
    CHECK (expires_on IS NULL OR expires_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]');

CREATE TABLE supplement_intakes (
    id TEXT PRIMARY KEY NOT NULL,
    supplement_id TEXT NOT NULL,
    taken_on TEXT NOT NULL CHECK (taken_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE (supplement_id, taken_on),
    FOREIGN KEY (supplement_id) REFERENCES supplements (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_supplement_intakes_supplement_date
    ON supplement_intakes (supplement_id, taken_on DESC);
"#,
    },
    Migration {
        version: 13,
        name: "project_paused_timers",
        sql: r#"
CREATE TABLE project_paused_timers (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    project_id TEXT NOT NULL,
    paused_at TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (project_id) REFERENCES projects (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);
"#,
    },
    Migration {
        version: 14,
        name: "multi_recipe_meals_and_reminders",
        sql: r#"
CREATE TABLE meal_plan_entries_v14 (
    id TEXT PRIMARY KEY NOT NULL,
    plan_date TEXT NOT NULL,
    slot_id TEXT NOT NULL,
    recipe_id TEXT NOT NULL,
    servings INTEGER NOT NULL CHECK (servings > 0),
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (slot_id) REFERENCES meal_slots (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    FOREIGN KEY (recipe_id) REFERENCES recipes (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE,
    CHECK (plan_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);

INSERT INTO meal_plan_entries_v14
    (id, plan_date, slot_id, recipe_id, servings, note, created_at, updated_at)
SELECT id, plan_date, slot_id, recipe_id, servings, note, created_at, updated_at
FROM meal_plan_entries;

DROP TABLE meal_plan_entries;
ALTER TABLE meal_plan_entries_v14 RENAME TO meal_plan_entries;
CREATE INDEX idx_meal_plan_entries_date ON meal_plan_entries (plan_date);
CREATE INDEX idx_meal_plan_entries_date_slot
    ON meal_plan_entries (plan_date, slot_id, created_at);

CREATE TABLE reminders (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    notes TEXT NOT NULL DEFAULT '',
    schedule TEXT NOT NULL CHECK (schedule IN ('once', 'daily', 'weekly', 'monthly')),
    time_minute INTEGER NOT NULL CHECK (time_minute >= 0 AND time_minute <= 1439),
    once_date TEXT CHECK (once_date IS NULL OR once_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    weekdays TEXT NOT NULL DEFAULT '',
    month_day INTEGER CHECK (month_day IS NULL OR (month_day >= 1 AND month_day <= 31)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    target_module TEXT NOT NULL DEFAULT '',
    last_notified_on TEXT CHECK (last_notified_on IS NULL OR last_notified_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_reminders_enabled ON reminders (enabled);

CREATE TABLE reminder_logs (
    id TEXT PRIMARY KEY NOT NULL,
    reminder_id TEXT NOT NULL,
    log_date TEXT NOT NULL CHECK (log_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    completed_at TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE (reminder_id, log_date),
    FOREIGN KEY (reminder_id) REFERENCES reminders (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);

CREATE INDEX idx_reminder_logs_reminder_date
    ON reminder_logs (reminder_id, log_date DESC);
"#,
    },
    Migration {
        version: 15,
        name: "project_wrapups",
        sql: r#"
CREATE TABLE project_wrapups (
    project_id TEXT PRIMARY KEY NOT NULL,
    project_name TEXT NOT NULL,
    start_date TEXT CHECK (start_date IS NULL OR start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    target_date TEXT CHECK (target_date IS NULL OR target_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    completed_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    total_seconds INTEGER NOT NULL CHECK (total_seconds >= 0),
    session_count INTEGER NOT NULL CHECK (session_count >= 0),
    active_days INTEGER NOT NULL CHECK (active_days >= 0),
    first_session_at TEXT,
    last_session_at TEXT,
    longest_session_seconds INTEGER NOT NULL DEFAULT 0 CHECK (longest_session_seconds >= 0),
    milestones_total INTEGER NOT NULL CHECK (milestones_total >= 0),
    milestones_completed INTEGER NOT NULL CHECK (milestones_completed >= 0),
    tasks_total INTEGER NOT NULL CHECK (tasks_total >= 0),
    tasks_completed INTEGER NOT NULL CHECK (tasks_completed >= 0),
    note TEXT NOT NULL DEFAULT '',
    CHECK (milestones_completed <= milestones_total),
    CHECK (tasks_completed <= tasks_total),
    FOREIGN KEY (project_id) REFERENCES projects (id)
        ON UPDATE CASCADE
        ON DELETE CASCADE
);
"#,
    },
];

/// Apply all pending migrations and return the current schema version.
pub fn apply(connection: &Connection) -> Result<i64> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )
        .map_err(|error| PccError::Database(format!("Initialize migration table: {error}")))?;

    for migration in MIGRATIONS {
        let already_applied: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                [migration.version],
                |row| row.get(0),
            )
            .map_err(|error| PccError::Database(format!("Check migration state: {error}")))?;
        if already_applied {
            continue;
        }

        let transaction = connection.unchecked_transaction().map_err(|error| {
            PccError::Database(format!(
                "Start migration {} ({}): {error}",
                migration.version, migration.name
            ))
        })?;
        transaction.execute_batch(migration.sql).map_err(|error| {
            PccError::Database(format!(
                "Apply migration {} ({}): {error}",
                migration.version, migration.name
            ))
        })?;
        transaction
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at)
                 VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                params![migration.version, migration.name],
            )
            .map_err(|error| {
                PccError::Database(format!(
                    "Record migration {} ({}): {error}",
                    migration.version, migration.name
                ))
            })?;
        transaction.commit().map_err(|error| {
            PccError::Database(format!(
                "Commit migration {} ({}): {error}",
                migration.version, migration.name
            ))
        })?;
    }

    connection
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|error| PccError::Database(format!("Read schema version: {error}")))
}

/// Highest version known to this build.
pub fn latest_version() -> i64 {
    MIGRATIONS
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0)
}
