# Inventory

## Purpose

Two related but distinct personal inventories: tools/equipment and electronics components. Users must be able to define their own records and categories; no fixed global component database is imposed.

## Status

**Planned — not implemented.** No equipment or component records exist. The page only lists intended scope.

## Planned features

### Personal tools and equipment

- Equipment name, category, manufacturer and model.
- Purchase information.
- Condition and storage location.
- Notes.
- Datasheet or manual link.
- Maintenance history.

### Electronics component inventory

- Component name, manufacturer, part number and category.
- Package.
- Quantity and unit.
- Storage location.
- Datasheet URL.
- Minimum stock.
- Personal notes.

### Cross-cutting

- Search and filtering.
- User-defined component categories and locations.
- Future QR-code labels.
- Low-stock alerts exposed through the `stock_alerts` Home widget when appropriate (the widget is currently registered for kitchen ingredients; inventory may add its own widget or integrate carefully).

## Proposed data models (not yet implemented)

- Tool/equipment record, purchase details, maintenance event history.
- Component record with quantity/minimum stock and unit.
- User-defined categories, storage locations and units.
- Attachments/links for datasheets/manuals should be references or files in the managed attachments directory, not large binary DB records.

## Database tables

**None yet.** Do not assume tables exist. A future migration must decide whether maintenance history is its own table and how quantity adjustments are recorded/audited.

## Interfaces

**None yet.** Planned:

- Equipment service and component service (or one inventory service with separate views/entities).
- Repository trait independent of egui.
- Search/filter queries at the service boundary.
- Future QR label generator encodes only a stable record id, not personal details.

## Dependencies

Planned: `pcc-core`, possibly chrono, a dedicated inventory crate if justified. Do not add a fixed component database or an external catalog API. No mandatory network.

## Tests

None yet beyond registry/planned-page coverage. Future tests must cover quantity/minimum-stock calculations, unique part-number semantics if any, maintenance history, search, category deletion behavior and label URLs.

## Extension instructions

1. Keep equipment and electronics components as distinct entities, even if they share a view shell.
2. Make categories/storage locations/units user-defined.
3. Use stable UUIDs for future QR labels.
4. Store datasheets/manuals as links/files, not embedded binary blobs.
5. Define whether deleting a component with history is restricted or archives records; never silently delete maintenance history.
6. Add tests and update the dashboard widget coverage before claiming the module available.
