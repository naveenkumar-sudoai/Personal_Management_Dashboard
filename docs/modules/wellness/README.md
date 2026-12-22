# Wellness

## Purpose

A flexible personal wellness tracker covering exercise, yoga, meditation, personal routines and history. It must not hardcode a fixed fitness programme; every activity, pose and routine is user-defined.

## Status

**Planned — not implemented.** The module page is informational only. No wellness tables, activity definitions, routines or history exist.

## Planned features

- Exercise records with name, duration, sets, repetitions, notes, date and completion.
- Yoga poses/sequences and personal routines.
- Meditation activities and history.
- Custom activity definitions rather than hardcoded catalogues.
- Routine builder combining activities into daily or weekly schedules.
- Completion tracking and personal history.
- Dashboard activations: `daily_routines`, `wellness_ritual`.
- Search/filter history by date, activity type and completion.

## Proposed data models (not yet implemented)

- Activity definition: type (exercise/yoga/meditation), name, notes, optional default duration.
- Wellness session record: activity id, date, duration, sets, repetitions, notes, completion timestamp.
- Pose: name, notes, optional default duration.
- Routine: name, description, schedule type (daily/weekly/custom), items with activity/pose references and order.
- Routine occurrence/completion records with local date and UTC timestamps.
- History is derived from sessions/routine completions; do not overwrite past records when a definition is edited.

## Database tables

**None yet.** A future migration must define them. Do not create empty tables ahead of the feature.

## Interfaces

**None yet.** Planned boundaries:

- Wellness service for activity/session/routine CRUD and history.
- Repository trait, independent of egui.
- Routine scheduling (local timezone aware) without requiring a network.

## Dependencies

Planned: `pcc-core`, chrono, a future wellness crate if the domain boundary remains substantial. No fitness API/service dependency.

## Tests

None yet beyond registry/planned-page coverage. Future tests must cover session validation (non-negative durations/counts), routine item ordering, history integrity and custom definitions.

## Extension instructions

1. Design custom activity/pose/routine entities and a migration; keep sessions as immutable history rather than overwriting past activity records.
2. Do not bake in a prescribed fitness programme or medical advice.
3. Provide routine schedule occurrences with clear timezone/date semantics.
4. Add UI for custom definitions, routine builder, sessions and history.
5. Activate the wellness dashboard widgets only when real data is available.
6. Add tests for validation, deletion rules and historical data preservation.
