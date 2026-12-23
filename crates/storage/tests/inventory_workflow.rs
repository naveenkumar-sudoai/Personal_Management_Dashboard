//! Inventory items, filters, maintenance history and cascade over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{
    InventoryFilter, InventoryItemDraft, InventoryKind, InventoryMaintenanceDraft, InventoryService,
};
use pcc_storage::{Database, SqliteInventoryRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn inventory() -> InventoryService<SqliteInventoryRepository> {
    let database = Database::open_in_memory().expect("open database");
    InventoryService::new(SqliteInventoryRepository::new(database))
}

#[test]
fn inventory_filters_low_stock_and_maintenance_history() {
    let inventory = inventory();
    let item = inventory
        .create_item(
            InventoryItemDraft {
                name: "Multimeter".to_owned(),
                kind: InventoryKind::Tool,
                category: "Electronics".to_owned(),
                description: "Bench multimeter".to_owned(),
                quantity: 0.5,
                unit: "pcs".to_owned(),
                location: "Workbench drawer".to_owned(),
                min_quantity: 1.0,
                notes: String::new(),
                manufacturer: "Fluke".to_owned(),
                model: "117".to_owned(),
                part_number: "FL-117".to_owned(),
                package: "1 unit".to_owned(),
                purchase_date: Some(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap()),
                purchase_price: Some(149.95),
                purchase_source: "Local electronics shop".to_owned(),
                datasheet_url: "https://example.com/fluke-117.pdf".to_owned(),
            },
            now(),
        )
        .expect("item");
    assert!(item.is_low_stock());
    assert_eq!(item.manufacturer, "Fluke");
    assert_eq!(item.model, "117");
    assert_eq!(item.part_number, "FL-117");
    assert_eq!(item.purchase_price, Some(149.95));
    assert_eq!(
        item.purchase_date,
        Some(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap())
    );
    assert!(item.qr_payload().contains("PCC-INV|"));
    assert!(item.label_text().contains("Location: Workbench drawer"));
    let component = inventory
        .create_item(
            InventoryItemDraft {
                name: "Resistor 10k".to_owned(),
                kind: InventoryKind::Component,
                category: "Passives".to_owned(),
                quantity: 100.0,
                unit: "pcs".to_owned(),
                location: "Component cabinet".to_owned(),
                min_quantity: 20.0,
                ..InventoryItemDraft::new()
            },
            now(),
        )
        .expect("component");
    assert!(!component.is_low_stock());

    let low = inventory
        .items(&InventoryFilter {
            search: String::new(),
            kind: None,
            low_stock_only: true,
        })
        .expect("low");
    assert_eq!(low.len(), 1);
    assert_eq!(low[0].name, "Multimeter");
    let electronics = inventory
        .items(&InventoryFilter {
            search: "workbench".to_owned(),
            kind: Some(InventoryKind::Tool),
            low_stock_only: false,
        })
        .expect("search");
    assert_eq!(electronics.len(), 1);
    let by_part = inventory
        .items(&InventoryFilter {
            search: "fl-117".to_owned(),
            ..InventoryFilter::default()
        })
        .expect("search by part");
    assert_eq!(by_part.len(), 1);
    let by_brand = inventory
        .items(&InventoryFilter {
            search: "fluke".to_owned(),
            ..InventoryFilter::default()
        })
        .expect("search by brand");
    assert_eq!(by_brand.len(), 1);

    let maintenance = inventory
        .add_maintenance(
            item.id,
            InventoryMaintenanceDraft {
                performed_on: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                description: "Replaced battery".to_owned(),
                cost: Some(4.5),
                next_due_on: Some(NaiveDate::from_ymd_opt(2027, 1, 20).unwrap()),
            },
            now(),
        )
        .expect("maintenance");
    assert_eq!(inventory.maintenance(item.id).expect("history").len(), 1);
    let updated = inventory
        .update_maintenance(
            maintenance.id,
            InventoryMaintenanceDraft {
                performed_on: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                description: "Replaced battery and fuse".to_owned(),
                cost: None,
                next_due_on: Some(NaiveDate::from_ymd_opt(2027, 2, 20).unwrap()),
            },
            now(),
        )
        .expect("update maintenance");
    assert!(updated.description.contains("fuse"));
    inventory
        .delete_maintenance(maintenance.id)
        .expect("delete maintenance");
    assert!(inventory.maintenance(item.id).expect("history").is_empty());
    inventory
        .add_maintenance(
            item.id,
            InventoryMaintenanceDraft {
                performed_on: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                description: "Cleaned".to_owned(),
                cost: None,
                next_due_on: None,
            },
            now(),
        )
        .expect("maintenance");
    inventory.delete_item(item.id).expect("delete item");
    assert!(inventory.item(item.id).expect("lookup").is_none());
    assert!(inventory.maintenance(item.id).expect("history").is_empty());
}

#[test]
fn inventory_validation_and_filter_combinations() {
    let inventory = inventory();
    let result = inventory.create_item(
        InventoryItemDraft {
            name: String::new(),
            ..InventoryItemDraft::new()
        },
        now(),
    );
    assert!(result.is_err());
    let created = inventory
        .create_item(
            InventoryItemDraft {
                name: "Cable".to_owned(),
                kind: InventoryKind::Other,
                quantity: 2.0,
                unit: "pcs".to_owned(),
                ..InventoryItemDraft::new()
            },
            now(),
        )
        .expect("cable");
    let none = inventory
        .items(&InventoryFilter {
            search: "no match".to_owned(),
            ..InventoryFilter::default()
        })
        .expect("filter");
    assert!(none.is_empty());
    let bad_url = inventory.create_item(
        InventoryItemDraft {
            name: "Bad URL".to_owned(),
            datasheet_url: "ftp://example.com/part.pdf".to_owned(),
            ..InventoryItemDraft::new()
        },
        now(),
    );
    assert!(bad_url.is_err());
    let bad_price = inventory.create_item(
        InventoryItemDraft {
            name: "Bad price".to_owned(),
            purchase_price: Some(-1.0),
            ..InventoryItemDraft::new()
        },
        now(),
    );
    assert!(bad_price.is_err());
    assert_eq!(
        inventory
            .item(created.id)
            .expect("lookup")
            .expect("item")
            .kind,
        InventoryKind::Other
    );
}
