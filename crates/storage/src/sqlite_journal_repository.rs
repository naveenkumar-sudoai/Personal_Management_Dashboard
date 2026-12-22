//! SQLite implementation of the journal repository boundary.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_life::{JournalEntry, JournalEntryId, JournalLinkTarget, JournalRepository};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use uuid::Uuid;

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const ENTRY_SELECT: &str = "SELECT id, entry_date, title, body, created_at, updated_at \
                            FROM journal_entries";

/// SQLite journal repository.
#[derive(Clone, Debug)]
pub struct SqliteJournalRepository {
    database: Database,
}

impl SqliteJournalRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn load_children(
        connection: &Connection,
        entry_id: JournalEntryId,
    ) -> Result<(Vec<String>, Vec<JournalLinkTarget>)> {
        let mut tag_statement = connection
            .prepare(
                "SELECT t.name FROM journal_entry_tags jt JOIN tags t ON t.id = jt.tag_id \
                 WHERE jt.entry_id = ?1 ORDER BY t.name COLLATE NOCASE",
            )
            .map_err(|error| PccError::Database(format!("Prepare journal tags: {error}")))?;
        let tag_rows = tag_statement
            .query_map([entry_id.to_string()], |row| row.get::<_, String>(0))
            .map_err(|error| PccError::Database(format!("Query journal tags: {error}")))?;
        let mut tags = Vec::new();
        for tag in tag_rows {
            tags.push(
                tag.map_err(|error| PccError::Database(format!("Read journal tag: {error}")))?,
            );
        }

        let mut link_statement = connection
            .prepare(
                "SELECT target_type, target_id FROM journal_entry_links \
                 WHERE entry_id = ?1 ORDER BY created_at, target_type, target_id",
            )
            .map_err(|error| PccError::Database(format!("Prepare journal links: {error}")))?;
        let link_rows = link_statement
            .query_map([entry_id.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| PccError::Database(format!("Query journal links: {error}")))?;
        let mut links = Vec::new();
        for link in link_rows {
            let (kind, id) =
                link.map_err(|error| PccError::Database(format!("Read journal link: {error}")))?;
            links.push(JournalLinkTarget::from_storage(&kind, &id)?);
        }
        Ok((tags, links))
    }

    fn hydrate(connection: &Connection, record: EntryRecord) -> Result<JournalEntry> {
        let (tags, links) = Self::load_children(connection, record.id)?;
        Ok(JournalEntry {
            id: record.id,
            entry_date: parse_date(&record.entry_date, "journal entry")?,
            title: record.title,
            body: record.body,
            tags,
            links,
            created_at: parse_timestamp(&record.created_at, "journal creation")?,
            updated_at: parse_timestamp(&record.updated_at, "journal update")?,
        })
    }
}

impl JournalRepository for SqliteJournalRepository {
    fn entries(&self) -> Result<Vec<JournalEntry>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!("{ENTRY_SELECT} ORDER BY entry_date DESC"))
            .map_err(|error| PccError::Database(format!("Prepare journal entries: {error}")))?;
        let rows = statement
            .query_map([], entry_record)
            .map_err(|error| PccError::Database(format!("Query journal entries: {error}")))?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(SqliteJournalRepository::hydrate(
                &connection,
                row.map_err(|error| PccError::Database(format!("Read journal row: {error}")))?,
            )?);
        }
        Ok(entries)
    }

    fn entry(&self, id: JournalEntryId) -> Result<Option<JournalEntry>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{ENTRY_SELECT} WHERE id = ?1"),
                [id.to_string()],
                entry_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read journal entry: {error}")))?;
        record
            .map(|record| SqliteJournalRepository::hydrate(&connection, record))
            .transpose()
    }

    fn entry_for_date(&self, date: NaiveDate) -> Result<Option<JournalEntry>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{ENTRY_SELECT} WHERE entry_date = ?1"),
                [date.to_string()],
                entry_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read journal entry for date: {error}")))?;
        record
            .map(|record| SqliteJournalRepository::hydrate(&connection, record))
            .transpose()
    }

    fn save_entry(&self, entry: &JournalEntry) -> Result<()> {
        let connection = self.database.lock()?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| PccError::Database(format!("Start journal save: {error}")))?;
        transaction
            .execute(
                "INSERT INTO journal_entries (id, entry_date, title, body, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT(entry_date) DO UPDATE SET \
                    title = excluded.title, body = excluded.body, updated_at = excluded.updated_at",
                params![
                    entry.id.to_string(),
                    entry.entry_date.to_string(),
                    entry.title,
                    entry.body,
                    format_timestamp(&entry.created_at),
                    format_timestamp(&entry.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save journal entry: {error}")))?;
        let stored_id: String = transaction
            .query_row(
                "SELECT id FROM journal_entries WHERE entry_date = ?1",
                [entry.entry_date.to_string()],
                |row| row.get(0),
            )
            .map_err(|error| PccError::Database(format!("Resolve journal entry id: {error}")))?;

        transaction
            .execute(
                "DELETE FROM journal_entry_tags WHERE entry_id = ?1",
                [&stored_id],
            )
            .map_err(|error| PccError::Database(format!("Clear journal tags: {error}")))?;
        transaction
            .execute(
                "DELETE FROM journal_entry_links WHERE entry_id = ?1",
                [&stored_id],
            )
            .map_err(|error| PccError::Database(format!("Clear journal links: {error}")))?;

        for tag in &entry.tags {
            let tag_id = ensure_tag(&transaction, tag, entry.updated_at)?;
            transaction
                .execute(
                    "INSERT OR IGNORE INTO journal_entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
                    params![stored_id, tag_id],
                )
                .map_err(|error| PccError::Database(format!("Save journal tag link: {error}")))?;
        }
        for link in &entry.links {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO journal_entry_links \
                        (entry_id, target_type, target_id, created_at) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        stored_id,
                        link.target_type(),
                        link.target_id(),
                        format_timestamp(&entry.updated_at)
                    ],
                )
                .map_err(|error| PccError::Database(format!("Save journal link: {error}")))?;
        }
        transaction
            .commit()
            .map_err(|error| PccError::Database(format!("Commit journal save: {error}")))?;
        Ok(())
    }

    fn delete_entry(&self, id: JournalEntryId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM journal_entries WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete journal entry: {error}")))?;
        Ok(())
    }
}

#[derive(Debug)]
struct EntryRecord {
    id: JournalEntryId,
    entry_date: String,
    title: String,
    body: String,
    created_at: String,
    updated_at: String,
}

fn entry_record(row: &Row<'_>) -> rusqlite::Result<EntryRecord> {
    let id: String = row.get("id")?;
    Ok(EntryRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        entry_date: row.get("entry_date")?,
        title: row.get("title")?,
        body: row.get("body")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn ensure_tag(connection: &Connection, name: &str, now: DateTime<Utc>) -> Result<String> {
    if let Some(id) = connection
        .query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            [name],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| PccError::Database(format!("Read journal tag: {error}")))?
    {
        return Ok(id);
    }
    let id = Uuid::new_v4().to_string();
    connection
        .execute(
            "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![id, name, format_timestamp(&now)],
        )
        .map_err(|error| PccError::Database(format!("Create journal tag: {error}")))?;
    Ok(id)
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}
