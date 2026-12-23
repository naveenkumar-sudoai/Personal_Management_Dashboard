//! SQLite implementation of the inventory repository boundary.

use chrono::NaiveDate;
use pcc_core::{PccError, Result};
use pcc_life::{
    InventoryItem, InventoryItemId, InventoryKind, InventoryMaintenance, InventoryRepository,
    MaintenanceRecordId,
};
use rusqlite::{OptionalExtension, Row, params, types::Type};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const ITEM_SELECT: &str = "SELECT id, name, kind, category, description, quantity, unit, location, \
                           min_quantity, notes, manufacturer, model, part_number, package, \
                           purchase_date, purchase_price, purchase_source, datasheet_url, \
                           created_at, updated_at FROM inventory_items";
const MAINTENANCE_SELECT: &str = "SELECT id, item_id, performed_on, description, cost, next_due_on, \
                                  created_at FROM inventory_maintenance";

/// SQLite inventory repository.
#[derive(Clone, Debug)]
pub struct SqliteInventoryRepository {
    database: Database,
}

impl SqliteInventoryRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl InventoryRepository for SqliteInventoryRepository {
    fn items(&self) -> Result<Vec<InventoryItem>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!("{ITEM_SELECT} ORDER BY name COLLATE NOCASE"))
            .map_err(|error| PccError::Database(format!("Prepare inventory items: {error}")))?;
        let rows = statement
            .query_map([], item_record)
            .map_err(|error| PccError::Database(format!("Query inventory items: {error}")))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(hydrate_item(row.map_err(|error| {
                PccError::Database(format!("Read inventory item: {error}"))
            })?)?);
        }
        Ok(items)
    }

    fn item(&self, id: InventoryItemId) -> Result<Option<InventoryItem>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{ITEM_SELECT} WHERE id = ?1"),
                [id.to_string()],
                item_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read inventory item: {error}")))?;
        record.map(hydrate_item).transpose()
    }

    fn save_item(&self, item: &InventoryItem) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO inventory_items \
                    (id, name, kind, category, description, quantity, unit, location, min_quantity, \
                     notes, manufacturer, model, part_number, package, purchase_date, purchase_price, \
                     purchase_source, datasheet_url, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, \
                         ?17, ?18, ?19, ?20) \
                 ON CONFLICT(id) DO UPDATE SET \
                    name = excluded.name, kind = excluded.kind, category = excluded.category, \
                    description = excluded.description, quantity = excluded.quantity, \
                    unit = excluded.unit, location = excluded.location, \
                    min_quantity = excluded.min_quantity, notes = excluded.notes, \
                    manufacturer = excluded.manufacturer, model = excluded.model, \
                    part_number = excluded.part_number, package = excluded.package, \
                    purchase_date = excluded.purchase_date, purchase_price = excluded.purchase_price, \
                    purchase_source = excluded.purchase_source, \
                    datasheet_url = excluded.datasheet_url, updated_at = excluded.updated_at",
                params![
                    item.id.to_string(),
                    item.name,
                    item.kind.as_str(),
                    item.category,
                    item.description,
                    item.quantity,
                    item.unit,
                    item.location,
                    item.min_quantity,
                    item.notes,
                    item.manufacturer,
                    item.model,
                    item.part_number,
                    item.package,
                    item.purchase_date.map(|date| date.to_string()),
                    item.purchase_price,
                    item.purchase_source,
                    item.datasheet_url,
                    format_timestamp(&item.created_at),
                    format_timestamp(&item.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save inventory item: {error}")))?;
        Ok(())
    }

    fn delete_item(&self, id: InventoryItemId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM inventory_items WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete inventory item: {error}")))?;
        Ok(())
    }

    fn maintenance(&self, item_id: InventoryItemId) -> Result<Vec<InventoryMaintenance>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{MAINTENANCE_SELECT} WHERE item_id = ?1 ORDER BY performed_on DESC, created_at DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare maintenance history: {error}")))?;
        let rows = statement
            .query_map([item_id.to_string()], maintenance_record)
            .map_err(|error| PccError::Database(format!("Query maintenance history: {error}")))?;
        let mut records = Vec::new();
        for row in rows {
            records.push(hydrate_maintenance(row.map_err(|error| {
                PccError::Database(format!("Read maintenance record: {error}"))
            })?)?);
        }
        Ok(records)
    }

    fn maintenance_record(&self, id: MaintenanceRecordId) -> Result<Option<InventoryMaintenance>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{MAINTENANCE_SELECT} WHERE id = ?1"),
                [id.to_string()],
                maintenance_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read maintenance record: {error}")))?;
        record.map(hydrate_maintenance).transpose()
    }

    fn save_maintenance(&self, record: &InventoryMaintenance) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO inventory_maintenance \
                    (id, item_id, performed_on, description, cost, next_due_on, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT(id) DO UPDATE SET \
                    performed_on = excluded.performed_on, description = excluded.description, \
                    cost = excluded.cost, next_due_on = excluded.next_due_on",
                params![
                    record.id.to_string(),
                    record.item_id.to_string(),
                    record.performed_on.to_string(),
                    record.description,
                    record.cost,
                    record.next_due_on.map(|date| date.to_string()),
                    format_timestamp(&record.created_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save maintenance record: {error}")))?;
        Ok(())
    }

    fn delete_maintenance(&self, id: MaintenanceRecordId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM inventory_maintenance WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete maintenance record: {error}")))?;
        Ok(())
    }
}

struct ItemRecord {
    id: InventoryItemId,
    name: String,
    kind: String,
    category: String,
    description: String,
    quantity: f64,
    unit: String,
    location: String,
    min_quantity: f64,
    notes: String,
    manufacturer: String,
    model: String,
    part_number: String,
    package: String,
    purchase_date: Option<String>,
    purchase_price: Option<f64>,
    purchase_source: String,
    datasheet_url: String,
    created_at: String,
    updated_at: String,
}

fn item_record(row: &Row<'_>) -> rusqlite::Result<ItemRecord> {
    let id: String = row.get("id")?;
    Ok(ItemRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        kind: row.get("kind")?,
        category: row.get("category")?,
        description: row.get("description")?,
        quantity: row.get("quantity")?,
        unit: row.get("unit")?,
        location: row.get("location")?,
        min_quantity: row.get("min_quantity")?,
        notes: row.get("notes")?,
        manufacturer: row.get("manufacturer")?,
        model: row.get("model")?,
        part_number: row.get("part_number")?,
        package: row.get("package")?,
        purchase_date: row.get("purchase_date")?,
        purchase_price: row.get("purchase_price")?,
        purchase_source: row.get("purchase_source")?,
        datasheet_url: row.get("datasheet_url")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_item(record: ItemRecord) -> Result<InventoryItem> {
    Ok(InventoryItem {
        id: record.id,
        name: record.name,
        kind: InventoryKind::from_storage(&record.kind).ok_or_else(|| {
            PccError::Database(format!("Invalid inventory kind stored: {}", record.kind))
        })?,
        category: record.category,
        description: record.description,
        quantity: record.quantity,
        unit: record.unit,
        location: record.location,
        min_quantity: record.min_quantity,
        notes: record.notes,
        manufacturer: record.manufacturer,
        model: record.model,
        part_number: record.part_number,
        package: record.package,
        purchase_date: record
            .purchase_date
            .as_deref()
            .map(|value| parse_date(value, "purchase"))
            .transpose()?,
        purchase_price: record.purchase_price,
        purchase_source: record.purchase_source,
        datasheet_url: record.datasheet_url,
        created_at: parse_timestamp(&record.created_at, "inventory creation")?,
        updated_at: parse_timestamp(&record.updated_at, "inventory update")?,
    })
}

struct MaintenanceRecord {
    id: MaintenanceRecordId,
    item_id: InventoryItemId,
    performed_on: String,
    description: String,
    cost: Option<f64>,
    next_due_on: Option<String>,
    created_at: String,
}

fn maintenance_record(row: &Row<'_>) -> rusqlite::Result<MaintenanceRecord> {
    let id: String = row.get("id")?;
    let item_id: String = row.get("item_id")?;
    Ok(MaintenanceRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        item_id: item_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        performed_on: row.get("performed_on")?,
        description: row.get("description")?,
        cost: row.get("cost")?,
        next_due_on: row.get("next_due_on")?,
        created_at: row.get("created_at")?,
    })
}

fn hydrate_maintenance(record: MaintenanceRecord) -> Result<InventoryMaintenance> {
    Ok(InventoryMaintenance {
        id: record.id,
        item_id: record.item_id,
        performed_on: parse_date(&record.performed_on, "maintenance")?,
        description: record.description,
        cost: record.cost,
        next_due_on: record
            .next_due_on
            .as_deref()
            .map(|value| parse_date(value, "maintenance due"))
            .transpose()?,
        created_at: parse_timestamp(&record.created_at, "maintenance creation")?,
    })
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}
