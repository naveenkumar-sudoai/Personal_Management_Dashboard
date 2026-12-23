//! Inventory and maintenance actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_life::{
    InventoryFilter, InventoryItem, InventoryItemDraft, InventoryItemId, InventoryKind,
    InventoryMaintenance, InventoryMaintenanceDraft, MaintenanceRecordId,
};
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_optional_date, apply_string, ensure_allowed, error_text,
    required_id, required_text,
};
use crate::state::Workspace;

const ITEM_FIELDS: &[&str] = &[
    "name",
    "kind",
    "category",
    "description",
    "quantity",
    "unit",
    "location",
    "min_quantity",
    "notes",
    "manufacturer",
    "model",
    "part_number",
    "package",
    "purchase_date",
    "purchase_price",
    "purchase_source",
    "datasheet_url",
];
const MAINTENANCE_FIELDS: &[&str] = &["performed_on", "description", "cost", "next_due_on"];

/// A validated inventory operation.
#[derive(Clone, Debug)]
pub(crate) enum InventoryOp {
    ItemCreate(InventoryItemDraft),
    ItemUpdate {
        id: InventoryItemId,
        draft: InventoryItemDraft,
    },
    ItemDelete {
        id: InventoryItemId,
    },
    MaintenanceAdd {
        item_id: InventoryItemId,
        draft: InventoryMaintenanceDraft,
    },
    MaintenanceUpdate {
        id: MaintenanceRecordId,
        draft: InventoryMaintenanceDraft,
    },
    MaintenanceDelete {
        id: MaintenanceRecordId,
    },
}

/// Read inventory resources.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "inventory_items" => workspace
            .inventory
            .items(&InventoryFilter::default())
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "inventory_maintenance" => {
            let items = workspace
                .inventory
                .items(&InventoryFilter::default())
                .map_err(error_text)?;
            let mut records = Vec::new();
            for item in items {
                for record in workspace
                    .inventory
                    .maintenance(item.id)
                    .map_err(error_text)?
                {
                    records.push(to_value(&record)?);
                }
            }
            records
        }
        _ => {
            return Err(format!(
                "Unknown inventory resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one inventory operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "inventory.item.create" => {
            ensure_allowed(arguments, ITEM_FIELDS)?;
            let name = required_text(arguments, "name")?;
            let _unit = required_text(arguments, "unit")?;
            let mut draft = InventoryItemDraft::new();
            draft.name = name.clone();
            apply_item_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Inventory(InventoryOp::ItemCreate(draft)),
                preview: format!("Create inventory item '{name}'"),
                destructive: false,
            }
        }
        "inventory.item.update" => {
            ensure_allowed(arguments, ITEM_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let item = loader(workspace, id)?;
            let mut draft = item_draft_from(&item);
            let fields = apply_item_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Inventory(InventoryOp::ItemUpdate { id, draft }),
                preview: format!(
                    "Update inventory item '{}'{}",
                    item.name,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "inventory.item.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let item = loader(workspace, id)?;
            AppOp {
                action: AppAction::Inventory(InventoryOp::ItemDelete { id }),
                preview: format!(
                    "Delete inventory item '{}' and its maintenance history. This cannot be undone.",
                    item.name
                ),
                destructive: true,
            }
        }
        "inventory.maintenance.add" => {
            ensure_allowed(
                arguments,
                &[
                    "item_id",
                    "performed_on",
                    "description",
                    "cost",
                    "next_due_on",
                ],
            )?;
            let item_id = required_id(arguments, "item_id")?;
            let item = loader(workspace, item_id)?;
            let performed_on = super::optional_date(arguments, "performed_on")?
                .ok_or_else(|| "The field 'performed_on' is required.".to_owned())?;
            let description = required_text(arguments, "description")?;
            let mut draft = InventoryMaintenanceDraft {
                performed_on,
                description: description.clone(),
                cost: None,
                next_due_on: None,
            };
            if let Some(value) = arguments.get("cost") {
                draft.cost = match value {
                    Value::Null => None,
                    _ => Some(super::required_f64(arguments, "cost")?),
                };
            }
            apply_optional_date(arguments, "next_due_on", &mut draft.next_due_on)?;
            AppOp {
                action: AppAction::Inventory(InventoryOp::MaintenanceAdd { item_id, draft }),
                preview: format!(
                    "Add maintenance record '{}' for inventory item '{}' on {performed_on}",
                    description, item.name
                ),
                destructive: false,
            }
        }
        "inventory.maintenance.update" => {
            ensure_allowed(arguments, MAINTENANCE_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let existing = find_maintenance(workspace, id)?;
            let mut draft = InventoryMaintenanceDraft {
                performed_on: existing.performed_on,
                description: existing.description.clone(),
                cost: existing.cost,
                next_due_on: existing.next_due_on,
            };
            let mut fields = Vec::new();
            if arguments.get("performed_on").is_some() {
                draft.performed_on = super::optional_date(arguments, "performed_on")?
                    .ok_or_else(|| "The field 'performed_on' must be a local date.".to_owned())?;
                fields.push("performed_on".to_owned());
            }
            if apply_string(arguments, "description", &mut draft.description)? {
                fields.push("description".to_owned());
            }
            if let Some(value) = arguments.get("cost") {
                draft.cost = match value {
                    Value::Null => None,
                    _ => Some(super::required_f64(arguments, "cost")?),
                };
                fields.push("cost".to_owned());
            }
            if apply_optional_date(arguments, "next_due_on", &mut draft.next_due_on)? {
                fields.push("next_due_on".to_owned());
            }
            AppOp {
                action: AppAction::Inventory(InventoryOp::MaintenanceUpdate { id, draft }),
                preview: format!(
                    "Update maintenance record for {} ({}){}",
                    existing.performed_on,
                    existing.description,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "inventory.maintenance.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let existing = find_maintenance(workspace, id)?;
            AppOp {
                action: AppAction::Inventory(InventoryOp::MaintenanceDelete { id }),
                preview: format!(
                    "Delete maintenance record for {} ({}). This cannot be undone.",
                    existing.performed_on, existing.description
                ),
                destructive: true,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved inventory operation.
pub(crate) fn execute(
    operation: InventoryOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        InventoryOp::ItemCreate(draft) => {
            let item = workspace
                .inventory
                .create_item(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": item.id.to_string(), "name": item.name}))
        }
        InventoryOp::ItemUpdate { id, draft } => {
            let item = workspace
                .inventory
                .update_item(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": item.id.to_string(), "name": item.name}))
        }
        InventoryOp::ItemDelete { id } => {
            workspace.inventory.delete_item(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        InventoryOp::MaintenanceAdd { item_id, draft } => {
            let record = workspace
                .inventory
                .add_maintenance(item_id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": record.id.to_string()}))
        }
        InventoryOp::MaintenanceUpdate { id, draft } => {
            let record = workspace
                .inventory
                .update_maintenance(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": record.id.to_string()}))
        }
        InventoryOp::MaintenanceDelete { id } => {
            workspace
                .inventory
                .delete_maintenance(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"inventory.item.create","access":"confirmation","fields":"name (required), kind (tool/equipment/component/consumable/other), category, description, quantity, unit (required), location, min_quantity, notes, manufacturer, model, part_number, package, purchase_date, purchase_price, purchase_source, datasheet_url","description":"Create an inventory item."},
            {"type":"inventory.item.update","access":"confirmation","fields":"id (required) plus any item field","description":"Update only supplied inventory fields."},
            {"type":"inventory.item.delete","access":"destructive","fields":"id (required)","description":"Delete an inventory item and its maintenance history."},
            {"type":"inventory.maintenance.add","access":"confirmation","fields":"item_id (required), performed_on (required YYYY-MM-DD), description (required), cost, next_due_on","description":"Add a maintenance record."},
            {"type":"inventory.maintenance.update","access":"confirmation","fields":"id (required), performed_on, description, cost, next_due_on","description":"Update a maintenance record."},
            {"type":"inventory.maintenance.delete","access":"destructive","fields":"id (required)","description":"Delete a maintenance record."}
        ]
    })
}

fn loader(workspace: &Workspace, id: InventoryItemId) -> Result<InventoryItem, String> {
    workspace
        .inventory
        .item(id)
        .map_err(error_text)?
        .ok_or_else(|| "That inventory item no longer exists.".to_owned())
}

fn find_maintenance(
    workspace: &Workspace,
    id: MaintenanceRecordId,
) -> Result<InventoryMaintenance, String> {
    for item in workspace
        .inventory
        .items(&InventoryFilter::default())
        .map_err(error_text)?
    {
        for record in workspace
            .inventory
            .maintenance(item.id)
            .map_err(error_text)?
        {
            if record.id == id {
                return Ok(record);
            }
        }
    }
    Err("That maintenance record no longer exists.".to_owned())
}

fn apply_item_fields(
    arguments: &Value,
    draft: &mut InventoryItemDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if let Some(value) = arguments.get("kind") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'kind' must be a string.".to_owned())?;
        draft.kind = InventoryKind::from_storage(text).ok_or_else(|| {
            "Kind must be tool, equipment, component, consumable or other.".to_owned()
        })?;
        fields.push("kind".to_owned());
    }
    if apply_string(arguments, "category", &mut draft.category)? {
        fields.push("category".to_owned());
    }
    if apply_string(arguments, "description", &mut draft.description)? {
        fields.push("description".to_owned());
    }
    if let Some(value) = arguments.get("quantity") {
        draft.quantity = value
            .as_f64()
            .ok_or_else(|| "The field 'quantity' must be a number.".to_owned())?;
        fields.push("quantity".to_owned());
    }
    if apply_string(arguments, "unit", &mut draft.unit)? {
        fields.push("unit".to_owned());
    }
    if apply_string(arguments, "location", &mut draft.location)? {
        fields.push("location".to_owned());
    }
    if let Some(value) = arguments.get("min_quantity") {
        draft.min_quantity = value
            .as_f64()
            .ok_or_else(|| "The field 'min_quantity' must be a number.".to_owned())?;
        fields.push("min_quantity".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    if apply_string(arguments, "manufacturer", &mut draft.manufacturer)? {
        fields.push("manufacturer".to_owned());
    }
    if apply_string(arguments, "model", &mut draft.model)? {
        fields.push("model".to_owned());
    }
    if apply_string(arguments, "part_number", &mut draft.part_number)? {
        fields.push("part_number".to_owned());
    }
    if apply_string(arguments, "package", &mut draft.package)? {
        fields.push("package".to_owned());
    }
    if apply_optional_date(arguments, "purchase_date", &mut draft.purchase_date)? {
        fields.push("purchase_date".to_owned());
    }
    if let Some(value) = arguments.get("purchase_price") {
        draft.purchase_price = match value {
            Value::Null => None,
            _ => Some(value.as_f64().ok_or_else(|| {
                "The field 'purchase_price' must be a number or null.".to_owned()
            })?),
        };
        fields.push("purchase_price".to_owned());
    }
    if apply_string(arguments, "purchase_source", &mut draft.purchase_source)? {
        fields.push("purchase_source".to_owned());
    }
    if apply_string(arguments, "datasheet_url", &mut draft.datasheet_url)? {
        fields.push("datasheet_url".to_owned());
    }
    Ok(fields)
}

fn item_draft_from(item: &InventoryItem) -> InventoryItemDraft {
    InventoryItemDraft {
        name: item.name.clone(),
        kind: item.kind,
        category: item.category.clone(),
        description: item.description.clone(),
        quantity: item.quantity,
        unit: item.unit.clone(),
        location: item.location.clone(),
        min_quantity: item.min_quantity,
        notes: item.notes.clone(),
        manufacturer: item.manufacturer.clone(),
        model: item.model.clone(),
        part_number: item.part_number.clone(),
        package: item.package.clone(),
        purchase_date: item.purchase_date,
        purchase_price: item.purchase_price,
        purchase_source: item.purchase_source.clone(),
        datasheet_url: item.datasheet_url.clone(),
    }
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value)
        .map_err(|error| format!("Could not serialize local record: {error}"))
}

fn field_summary(fields: &[String]) -> String {
    if fields.is_empty() {
        String::new()
    } else {
        format!(" (fields: {})", fields.join(", "))
    }
}
