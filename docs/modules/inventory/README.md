# Inventory

## Purpose

Personal tools, equipment and electronics components with stock, locations and maintenance history.

## Status

Available for the documented scope.

## Implemented

- Kind, category, quantity/unit, location, description, low-stock threshold, Markdown notes, manufacturer/model, part number, package, purchase date/price/source and datasheet URL.
- QR label preview, copyable payload and SVG export under the data directory.
- Search, kind filter and low-stock-only filter.
- Maintenance records with date, description, optional cost, optional next-due date and due indicator.
- Delete confirmations, empty states and maintenance cascade.

## Data

- `inventory_items`, `inventory_maintenance`.

## UI and code

- `crates/life/src/inventory.rs`
- `crates/storage/src/sqlite_inventory_repository.rs`
- `crates/app/src/views/inventory.rs`, `inventory_actions.rs`, `inventory_editors.rs`

## Remaining / known gaps

- Photo/binary attachments, purchase-history entries, a label-printer integration and an inventory-specific Home widget.

## Tests

- Low-stock/maintenance date domain tests.
- Storage tests for filters, part-detail search, maintenance CRUD, cascade and validation; migration 11 is covered by the schema-upgrade test.
- App tests cover QR generation, XML escaping, label wrapping and SVG export.

See [IMPLEMENTATION_STATUS.md](../../IMPLEMENTATION_STATUS.md) and [DATA_MODEL.md](../../DATA_MODEL.md) for project-wide details.
