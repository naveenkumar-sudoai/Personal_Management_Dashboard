//! Inventory items, quantities, locations, low-stock filters and maintenance history.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use serde::{Deserialize, Serialize};

use crate::ids::{InventoryItemId, MaintenanceRecordId};

/// Maximum inventory name length.
pub const MAX_INVENTORY_NAME_CHARS: usize = 200;
/// Maximum description length.
pub const MAX_INVENTORY_DESCRIPTION_CHARS: usize = 10_000;
/// Maximum notes length.
pub const MAX_INVENTORY_NOTES_CHARS: usize = 20_000;
/// Maximum location length.
pub const MAX_INVENTORY_LOCATION_CHARS: usize = 160;
/// Maximum manufacturer length.
pub const MAX_MANUFACTURER_CHARS: usize = 160;
/// Maximum model length.
pub const MAX_MODEL_CHARS: usize = 160;
/// Maximum part-number length.
pub const MAX_PART_NUMBER_CHARS: usize = 160;
/// Maximum package/format length.
pub const MAX_PACKAGE_CHARS: usize = 160;
/// Maximum purchase-source length.
pub const MAX_PURCHASE_SOURCE_CHARS: usize = 300;
/// Maximum datasheet URL length.
pub const MAX_DATASHEET_URL_CHARS: usize = 500;
/// Maximum maintenance description length.
pub const MAX_MAINTENANCE_DESCRIPTION_CHARS: usize = 10_000;

/// Broad inventory category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InventoryKind {
    /// Hand tools and small instruments.
    #[default]
    Tool,
    /// Larger machines and equipment.
    Equipment,
    /// Electronic components.
    Component,
    /// Consumables and supplies.
    Consumable,
    /// Anything else.
    Other,
}

impl InventoryKind {
    /// Every kind in display order.
    pub const ALL: [Self; 5] = [
        Self::Tool,
        Self::Equipment,
        Self::Component,
        Self::Consumable,
        Self::Other,
    ];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Tool => "Tool",
            Self::Equipment => "Equipment",
            Self::Component => "Component",
            Self::Consumable => "Consumable",
            Self::Other => "Other",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Equipment => "equipment",
            Self::Component => "component",
            Self::Consumable => "consumable",
            Self::Other => "other",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "tool" => Some(Self::Tool),
            "equipment" => Some(Self::Equipment),
            "component" => Some(Self::Component),
            "consumable" => Some(Self::Consumable),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// One inventory item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InventoryItem {
    /// Identifier.
    pub id: InventoryItemId,
    /// Required name.
    pub name: String,
    /// Kind.
    pub kind: InventoryKind,
    /// Free-form category.
    pub category: String,
    /// Description.
    pub description: String,
    /// Current quantity.
    pub quantity: f64,
    /// Unit.
    pub unit: String,
    /// Storage location.
    pub location: String,
    /// Low-stock threshold; zero disables the threshold.
    pub min_quantity: f64,
    /// Optional notes.
    pub notes: String,
    /// Manufacturer or brand.
    pub manufacturer: String,
    /// Manufacturer model identifier.
    pub model: String,
    /// Distributor/manufacturer part number.
    pub part_number: String,
    /// Package or physical format (for example 0603, 8-pin DIP, 1 kg bag).
    pub package: String,
    /// Purchase date, if recorded.
    pub purchase_date: Option<NaiveDate>,
    /// Unit purchase price, if recorded.
    pub purchase_price: Option<f64>,
    /// Shop/vendor/source.
    pub purchase_source: String,
    /// Datasheet URL.
    pub datasheet_url: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl InventoryItem {
    /// Whether stock is empty or at/below the threshold.
    pub fn is_low_stock(&self) -> bool {
        self.quantity <= 0.0 || (self.min_quantity > 0.0 && self.quantity <= self.min_quantity)
    }

    /// Compact, printable QR payload for this item.
    pub fn qr_payload(&self) -> String {
        format!(
            "PCC-INV|{}|{}|{}|{}|{} {}",
            self.id,
            self.name.replace('|', "/"),
            self.part_number.replace('|', "/"),
            self.location.replace('|', "/"),
            self.quantity,
            self.unit
        )
    }

    /// Human-readable label text used beside a QR code.
    pub fn label_text(&self) -> String {
        let mut lines = vec![self.name.clone()];
        let part = [
            self.manufacturer.as_str(),
            self.model.as_str(),
            self.part_number.as_str(),
        ]
        .into_iter()
        .filter(|value| !value.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        if !part.is_empty() {
            lines.push(part);
        }
        if !self.location.trim().is_empty() {
            lines.push(format!("Location: {}", self.location));
        }
        lines.push(format!("Quantity: {} {}", self.quantity, self.unit));
        lines.join("\n")
    }
}

/// User-entered item fields.
#[derive(Clone, Debug, PartialEq)]
pub struct InventoryItemDraft {
    /// Required name.
    pub name: String,
    /// Kind.
    pub kind: InventoryKind,
    /// Free-form category.
    pub category: String,
    /// Description.
    pub description: String,
    /// Current quantity.
    pub quantity: f64,
    /// Unit.
    pub unit: String,
    /// Storage location.
    pub location: String,
    /// Low-stock threshold.
    pub min_quantity: f64,
    /// Optional notes.
    pub notes: String,
    /// Manufacturer or brand.
    pub manufacturer: String,
    /// Manufacturer model identifier.
    pub model: String,
    /// Distributor/manufacturer part number.
    pub part_number: String,
    /// Package or physical format.
    pub package: String,
    /// Purchase date, if recorded.
    pub purchase_date: Option<NaiveDate>,
    /// Unit purchase price, if recorded.
    pub purchase_price: Option<f64>,
    /// Shop/vendor/source.
    pub purchase_source: String,
    /// Datasheet URL.
    pub datasheet_url: String,
}

impl InventoryItemDraft {
    /// Start a blank tool.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            kind: InventoryKind::Tool,
            category: String::new(),
            description: String::new(),
            quantity: 1.0,
            unit: "pcs".to_owned(),
            location: String::new(),
            min_quantity: 0.0,
            notes: String::new(),
            manufacturer: String::new(),
            model: String::new(),
            part_number: String::new(),
            package: String::new(),
            purchase_date: None,
            purchase_price: None,
            purchase_source: String::new(),
            datasheet_url: String::new(),
        }
    }
}

impl Default for InventoryItemDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// Inventory list filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InventoryFilter {
    /// Case-insensitive name/description/category/location search.
    pub search: String,
    /// Kind filter.
    pub kind: Option<InventoryKind>,
    /// Only items at or below threshold.
    pub low_stock_only: bool,
}

/// One maintenance record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InventoryMaintenance {
    /// Identifier.
    pub id: MaintenanceRecordId,
    /// Item.
    pub item_id: InventoryItemId,
    /// Date performed.
    pub performed_on: NaiveDate,
    /// Work description.
    pub description: String,
    /// Optional cost.
    pub cost: Option<f64>,
    /// Optional next-due date.
    pub next_due_on: Option<NaiveDate>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
}

impl InventoryMaintenance {
    /// Whether maintenance is due on or before a date.
    pub fn is_due(&self, date: NaiveDate) -> bool {
        self.next_due_on.is_some_and(|next| next <= date)
    }
}

/// User-entered maintenance fields.
#[derive(Clone, Debug, PartialEq)]
pub struct InventoryMaintenanceDraft {
    /// Date performed.
    pub performed_on: NaiveDate,
    /// Work description.
    pub description: String,
    /// Optional cost.
    pub cost: Option<f64>,
    /// Optional next-due date.
    pub next_due_on: Option<NaiveDate>,
}

/// Persistence operations for inventory and maintenance history.
pub trait InventoryRepository: Send + Sync {
    /// All items.
    fn items(&self) -> Result<Vec<InventoryItem>>;
    /// Look up one item.
    fn item(&self, id: InventoryItemId) -> Result<Option<InventoryItem>>;
    /// Insert or update an item.
    fn save_item(&self, item: &InventoryItem) -> Result<()>;
    /// Delete an item and its maintenance history.
    fn delete_item(&self, id: InventoryItemId) -> Result<()>;
    /// Maintenance history for an item, newest first.
    fn maintenance(&self, item_id: InventoryItemId) -> Result<Vec<InventoryMaintenance>>;
    /// Look up one maintenance record.
    fn maintenance_record(&self, id: MaintenanceRecordId) -> Result<Option<InventoryMaintenance>>;
    /// Insert or update a maintenance record.
    fn save_maintenance(&self, record: &InventoryMaintenance) -> Result<()>;
    /// Delete a maintenance record.
    fn delete_maintenance(&self, id: MaintenanceRecordId) -> Result<()>;
}

/// Inventory validation, filtering and maintenance operations.
#[derive(Clone, Debug)]
pub struct InventoryService<R> {
    repository: R,
}

impl<R: InventoryRepository> InventoryService<R> {
    /// Wrap an inventory repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// Items matching the filter, sorted by name.
    pub fn items(&self, filter: &InventoryFilter) -> Result<Vec<InventoryItem>> {
        let search = filter.search.trim().to_lowercase();
        let mut items = self.repository.items()?;
        items.retain(|item| {
            filter.kind.is_none_or(|kind| item.kind == kind)
                && (!filter.low_stock_only || item.is_low_stock())
                && (search.is_empty()
                    || item.name.to_lowercase().contains(&search)
                    || item.description.to_lowercase().contains(&search)
                    || item.category.to_lowercase().contains(&search)
                    || item.location.to_lowercase().contains(&search)
                    || item.notes.to_lowercase().contains(&search)
                    || item.manufacturer.to_lowercase().contains(&search)
                    || item.model.to_lowercase().contains(&search)
                    || item.part_number.to_lowercase().contains(&search)
                    || item.package.to_lowercase().contains(&search)
                    || item.purchase_source.to_lowercase().contains(&search))
        });
        items.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.created_at.cmp(&right.created_at))
        });
        Ok(items)
    }

    /// Look up an item.
    pub fn item(&self, id: InventoryItemId) -> Result<Option<InventoryItem>> {
        self.repository.item(id)
    }

    /// Create an item.
    pub fn create_item(
        &self,
        draft: InventoryItemDraft,
        now: DateTime<Utc>,
    ) -> Result<InventoryItem> {
        let draft = normalize_item(draft)?;
        let item = InventoryItem {
            id: InventoryItemId::new(),
            name: draft.name,
            kind: draft.kind,
            category: draft.category,
            description: draft.description,
            quantity: draft.quantity,
            unit: draft.unit,
            location: draft.location,
            min_quantity: draft.min_quantity,
            notes: draft.notes,
            manufacturer: draft.manufacturer,
            model: draft.model,
            part_number: draft.part_number,
            package: draft.package,
            purchase_date: draft.purchase_date,
            purchase_price: draft.purchase_price,
            purchase_source: draft.purchase_source,
            datasheet_url: draft.datasheet_url,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_item(&item)?;
        Ok(item)
    }

    /// Update an item.
    pub fn update_item(
        &self,
        id: InventoryItemId,
        draft: InventoryItemDraft,
        now: DateTime<Utc>,
    ) -> Result<InventoryItem> {
        let draft = normalize_item(draft)?;
        let existing = self
            .repository
            .item(id)?
            .ok_or_else(|| PccError::not_found("That inventory item no longer exists."))?;
        let updated = InventoryItem {
            name: draft.name,
            kind: draft.kind,
            category: draft.category,
            description: draft.description,
            quantity: draft.quantity,
            unit: draft.unit,
            location: draft.location,
            min_quantity: draft.min_quantity,
            notes: draft.notes,
            manufacturer: draft.manufacturer,
            model: draft.model,
            part_number: draft.part_number,
            package: draft.package,
            purchase_date: draft.purchase_date,
            purchase_price: draft.purchase_price,
            purchase_source: draft.purchase_source,
            datasheet_url: draft.datasheet_url,
            updated_at: now,
            ..existing
        };
        self.repository.save_item(&updated)?;
        Ok(updated)
    }

    /// Delete an item.
    pub fn delete_item(&self, id: InventoryItemId) -> Result<()> {
        self.repository.delete_item(id)
    }

    /// Maintenance history for an item.
    pub fn maintenance(&self, item_id: InventoryItemId) -> Result<Vec<InventoryMaintenance>> {
        self.repository.maintenance(item_id)
    }

    /// Look up a maintenance record.
    pub fn maintenance_record(
        &self,
        id: MaintenanceRecordId,
    ) -> Result<Option<InventoryMaintenance>> {
        self.repository.maintenance_record(id)
    }

    /// Add a maintenance record.
    pub fn add_maintenance(
        &self,
        item_id: InventoryItemId,
        draft: InventoryMaintenanceDraft,
        now: DateTime<Utc>,
    ) -> Result<InventoryMaintenance> {
        self.repository
            .item(item_id)?
            .ok_or_else(|| PccError::not_found("That inventory item no longer exists."))?;
        let draft = normalize_maintenance(draft)?;
        let record = InventoryMaintenance {
            id: MaintenanceRecordId::new(),
            item_id,
            performed_on: draft.performed_on,
            description: draft.description,
            cost: draft.cost,
            next_due_on: draft.next_due_on,
            created_at: now,
        };
        self.repository.save_maintenance(&record)?;
        Ok(record)
    }

    /// Update a maintenance record.
    pub fn update_maintenance(
        &self,
        id: MaintenanceRecordId,
        draft: InventoryMaintenanceDraft,
        _now: DateTime<Utc>,
    ) -> Result<InventoryMaintenance> {
        let draft = normalize_maintenance(draft)?;
        let existing = self
            .repository
            .maintenance_record(id)?
            .ok_or_else(|| PccError::not_found("That maintenance record no longer exists."))?;
        let updated = InventoryMaintenance {
            performed_on: draft.performed_on,
            description: draft.description,
            cost: draft.cost,
            next_due_on: draft.next_due_on,
            ..existing
        };
        self.repository.save_maintenance(&updated)?;
        Ok(updated)
    }

    /// Delete a maintenance record.
    pub fn delete_maintenance(&self, id: MaintenanceRecordId) -> Result<()> {
        self.repository.delete_maintenance(id)
    }
}

fn normalize_item(mut draft: InventoryItemDraft) -> Result<InventoryItemDraft> {
    draft.name = draft.name.trim().to_owned();
    draft.category = draft.category.trim().to_owned();
    draft.description = draft.description.trim().to_owned();
    draft.unit = draft.unit.trim().to_owned();
    draft.location = draft.location.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    draft.manufacturer = draft.manufacturer.trim().to_owned();
    draft.model = draft.model.trim().to_owned();
    draft.part_number = draft.part_number.trim().to_owned();
    draft.package = draft.package.trim().to_owned();
    draft.purchase_source = draft.purchase_source.trim().to_owned();
    draft.datasheet_url = draft.datasheet_url.trim().to_owned();
    if draft.name.is_empty() {
        return Err(PccError::validation("An inventory item needs a name."));
    }
    validate_label(&draft.name, MAX_INVENTORY_NAME_CHARS, "Inventory names")?;
    validate_label(
        &draft.description,
        MAX_INVENTORY_DESCRIPTION_CHARS,
        "Inventory descriptions",
    )?;
    validate_label(&draft.notes, MAX_INVENTORY_NOTES_CHARS, "Inventory notes")?;
    validate_label(&draft.location, MAX_INVENTORY_LOCATION_CHARS, "Locations")?;
    validate_label(&draft.category, 80, "Categories")?;
    validate_label(&draft.unit, 40, "Units")?;
    validate_label(&draft.manufacturer, MAX_MANUFACTURER_CHARS, "Manufacturers")?;
    validate_label(&draft.model, MAX_MODEL_CHARS, "Models")?;
    validate_label(&draft.part_number, MAX_PART_NUMBER_CHARS, "Part numbers")?;
    validate_label(&draft.package, MAX_PACKAGE_CHARS, "Packages")?;
    validate_label(
        &draft.purchase_source,
        MAX_PURCHASE_SOURCE_CHARS,
        "Purchase sources",
    )?;
    validate_label(
        &draft.datasheet_url,
        MAX_DATASHEET_URL_CHARS,
        "Datasheet URLs",
    )?;
    if draft.unit.is_empty() {
        return Err(PccError::validation("Choose a unit for this item."));
    }
    if !draft.datasheet_url.is_empty()
        && !(draft.datasheet_url.starts_with("http://")
            || draft.datasheet_url.starts_with("https://"))
    {
        return Err(PccError::validation(
            "A datasheet URL must start with http:// or https://.",
        ));
    }
    if let Some(price) = draft.purchase_price
        && (!price.is_finite() || price < 0.0)
    {
        return Err(PccError::validation(
            "Purchase price must be finite and zero or greater.",
        ));
    }
    validate_quantity(draft.quantity, "Inventory quantities")?;
    validate_quantity(draft.min_quantity, "Low-stock thresholds")?;
    Ok(draft)
}

fn normalize_maintenance(
    mut draft: InventoryMaintenanceDraft,
) -> Result<InventoryMaintenanceDraft> {
    draft.description = draft.description.trim().to_owned();
    if draft.description.is_empty() {
        return Err(PccError::validation(
            "A maintenance record needs a description.",
        ));
    }
    validate_label(
        &draft.description,
        MAX_MAINTENANCE_DESCRIPTION_CHARS,
        "Maintenance descriptions",
    )?;
    if let Some(cost) = draft.cost
        && (!cost.is_finite() || cost < 0.0)
    {
        return Err(PccError::validation(
            "Maintenance cost must be finite and zero or greater.",
        ));
    }
    if let Some(next) = draft.next_due_on
        && next < draft.performed_on
    {
        return Err(PccError::validation(
            "The next maintenance date cannot be before the performed date.",
        ));
    }
    Ok(draft)
}

fn validate_label(value: &str, max: usize, label: &str) -> Result<()> {
    if value.chars().count() > max {
        return Err(PccError::validation(format!(
            "{label} must be {max} characters or fewer."
        )));
    }
    Ok(())
}

fn validate_quantity(value: f64, label: &str) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(PccError::validation(format!(
            "{label} must be finite and zero or greater."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_stock_and_maintenance_due_are_date_aware() {
        let now = Utc::now();
        let mut item = InventoryItem {
            id: InventoryItemId::new(),
            name: "Multimeter".to_owned(),
            kind: InventoryKind::Tool,
            category: String::new(),
            description: String::new(),
            quantity: 0.0,
            unit: "pcs".to_owned(),
            location: String::new(),
            min_quantity: 1.0,
            notes: String::new(),
            manufacturer: String::new(),
            model: String::new(),
            part_number: String::new(),
            package: String::new(),
            purchase_date: None,
            purchase_price: None,
            purchase_source: String::new(),
            datasheet_url: String::new(),
            created_at: now,
            updated_at: now,
        };
        assert!(item.is_low_stock());
        item.quantity = 2.0;
        assert!(!item.is_low_stock());
        item.min_quantity = 0.0;
        item.quantity = 0.0;
        assert!(item.is_low_stock());

        let record = InventoryMaintenance {
            id: MaintenanceRecordId::new(),
            item_id: item.id,
            performed_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            description: "Cleaned".to_owned(),
            cost: None,
            next_due_on: Some(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()),
            created_at: now,
        };
        assert!(record.is_due(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));
        assert!(!record.is_due(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
    }

    #[test]
    fn maintenance_validation_rejects_backwards_due_dates() {
        let draft = InventoryMaintenanceDraft {
            performed_on: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            description: "Service".to_owned(),
            cost: Some(10.0),
            next_due_on: Some(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()),
        };
        assert!(normalize_maintenance(draft).is_err());
    }
}
