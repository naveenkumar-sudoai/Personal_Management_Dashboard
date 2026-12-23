use std::fs;
use std::path::PathBuf;

use pcc_storage::{Database, MIGRATIONS, latest_version};
use rusqlite::{Connection, params};
use uuid::Uuid;

fn temp_directory(name: &str) -> PathBuf {
    let directory =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).expect("create target test directory");
    directory
}

#[test]
fn schema_nine_rows_gain_calendar_and_inventory_columns() {
    let directory = temp_directory("migration-calendar-reminder");
    let path = directory.join("pcc.sqlite3");
    let connection = Connection::open(&path).expect("create schema-9 database");
    connection
        .execute_batch(
            "CREATE TABLE schema_migrations (
                version INTEGER PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )
        .expect("create migration table");
    for migration in MIGRATIONS.iter().filter(|migration| migration.version <= 9) {
        connection
            .execute_batch(migration.sql)
            .expect("apply old migration");
        connection
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, "2026-12-23T00:00:00Z"],
            )
            .expect("record old migration");
    }
    connection
        .execute(
            "INSERT INTO calendar_events
                (id, title, notes, location, event_date, start_minute, end_minute,
                 recurrence, recurrence_end_date, created_at, updated_at)
             VALUES (?1, 'Existing appointment', '', '', '2026-12-23', 540, 600,
                     'none', NULL, '2026-12-23T00:00:00Z', '2026-12-23T00:00:00Z')",
            params![Uuid::new_v4().to_string()],
        )
        .expect("insert schema-9 event");
    connection
        .execute(
            "INSERT INTO inventory_items
                (id, name, kind, category, description, quantity, unit, location, min_quantity,
                 notes, created_at, updated_at)
             VALUES (?1, 'Existing item', 'tool', 'Tools', '', 2, 'pcs', 'Shelf', 1, '',
                     '2026-12-23T00:00:00Z', '2026-12-23T00:00:00Z')",
            params![Uuid::new_v4().to_string()],
        )
        .expect("insert schema-9 inventory item");
    connection
        .execute(
            "INSERT INTO ingredients
                (id, name, category, stock_quantity, stock_unit, reorder_threshold, notes,
                 created_at, updated_at)
             VALUES (?1, 'Existing ingredient', 'Pantry', 1.0, 'kg', 0.0, '',
                     '2026-12-23T00:00:00Z', '2026-12-23T00:00:00Z')",
            params![Uuid::new_v4().to_string()],
        )
        .expect("insert schema-9 ingredient");
    drop(connection);

    let database = Database::open(&path).expect("upgrade database");
    assert_eq!(
        database.schema_version().expect("schema version"),
        latest_version()
    );

    let verify = Connection::open(&path).expect("verify database");
    let (title, reminder): (String, Option<i64>) = verify
        .query_row(
            "SELECT title, reminder_minutes_before FROM calendar_events",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read upgraded event");
    assert_eq!(title, "Existing appointment");
    assert_eq!(
        reminder, None,
        "existing events must have no reminder by default"
    );
    assert!(database.integrity_check().expect("integrity").ok);
    let _ = fs::remove_dir_all(directory);
}
