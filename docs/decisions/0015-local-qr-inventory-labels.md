# ADR 0015 — Local QR inventory labels with SVG export

- Status: Accepted
- Date: 2026-12-23

## Context

Inventory items need printable identification. QR labels should work offline, use local item data and avoid a label-printer dependency. The desktop app already uses egui and has no web/JS runtime.

## Decision

- Add the pure-Rust `qrcode` crate to `pcc-app` with only its `std` feature, avoiding the image/PNG feature path.
- Derive a compact payload from item id, name, part number, location, quantity and unit; never store QR data separately.
- Render a QR preview directly with egui's painter.
- Export a self-contained SVG under `exports/inventory-labels/` with a quiet zone, QR modules and wrapped text. The SVG is plain XML and needs no application to open.
- Validate datasheet links as http(s) and open them only on an explicit UI click.

## Alternatives considered

- Full raster image export: more dependencies and larger files than needed for a label.
- A QR service or web API: violates local-first/offline behavior.
- Storing QR bitmaps: duplicates derivable data and bloats SQLite.
- Label-printer driver integration: platform-specific and outside the app's current scope.

## Consequences

- Labels are generated completely offline and are reproducible from the item.
- A scanned payload exposes the item's identifying text; it is not a secret or a deep-link handler yet.
- Printing is delegated to the user's tools via the exported SVG.
