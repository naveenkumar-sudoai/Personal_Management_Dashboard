# ADR 0003 — Compile-time module/widget registry plus TOML preferences

- Status: Accepted
- Date: 2026-12-23

## Context

The application must be extensible and customisable without building a dynamic plugin loader in V1. Navigation and dashboard layout must be user-editable and persist across releases. Features are introduced over years; newer registries must not destroy preferences for ids an older build does not know.

## Decision

- Keep a central, static, compile-time registry in `pcc-core` with module and dashboard-widget definitions.
- Include stable id, name, description, icon, navigation metadata, default visibility, essential flag and truthful status/phase in each definition.
- Store its user-controlled visibility/order (and widget enabled/width) in TOML.
- Normalize on load/save:
  - append missing built-ins;
  - deduplicate;
  - preserve unknown ids;
  - force essential modules visible;
  - force unavailable widgets disabled.
- Use a single dispatch match for the current module and a single Home widget match.

## Alternatives considered

- Hardcoded navigation and dashboard in the UI: fast initially, but duplicated and fragile.
- A database-backed dynamic module list: adds runtime states without solving the missing code problem.
- A dynamic executable plugin loader: violates the V1 scope and portability/security goals.
- Storing only overrides: less complete config, more migration logic.

## Consequences

- New modules/widgets are added by code changes plus registry entries; display metadata is central.
- Settings automatically knows how to show modules and availability.
- Unknown future ids survive a downgrade.
- A module is not "available" just because it is in the registry; status is disciplined.
- Changing order can move modules but does not make essential modules hideable.
- A future dynamic plugin system would be a separate, explicit decision.

## Schema 2 amendment (2026-12-23)

- Configuration schema 2 adds optional journal prompts and upgrades schema-1 dashboard preferences by enabling the Home widgets that became available after schema 1 once. Order and width are preserved. A schema-2 user's later choice to disable a widget is respected.
- Unknown ids remain preserved. Unavailable widgets remain forced off.

## Schema 3 amendment (2026-12-23)

- Configuration schema 3 adds a `[shortcuts]` table for global search, new-task, AI-panel, Settings and nine module bindings.
- Schema-2 configs receive defaults on normalization. Empty module slots are filled; invalid bindings are reported in Settings and fall back to defaults at runtime.
- Task-editor save and Esc close remain editor-local conventions; they are not part of the global shortcut table.

## Schema 4 amendment (2026-12-23)

- Configuration schema 4 marks the Wellness rhythm and Recent activity widgets available and enables them once for older configs.
- Both widgets are derived from existing records; Recent activity has no dedicated table.
- Unknown/unavailable widget ids still cannot reach the Home renderer.
