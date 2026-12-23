# ADR 0016 — Supplement intake history keyed by supplement and date

- Status: Accepted
- Date: 2026-12-23

## Context

Supplements have a free-form schedule and dosage, but the app only stored the stack definition. Users need a simple way to record adherence and review history without a full medication-tracking system.

## Decision

- Store intake records in `supplement_intakes` with a unique `(supplement_id, taken_on)`.
- Treat one mark per supplement per date as the initial model; the schedule text can still describe multiple daily doses.
- Load all intake history with the kitchen cache, show today's state on each supplement card, and expose a collapsible history with removal.
- Cascade intake rows with supplement deletion.
- Apply the same local-date convention as other daily records.

## Alternatives considered

- A full dose/time model: more flexible, but requires timezone/schedule parsing the current UI does not need.
- A boolean only on the supplement: loses history.
- Reusing the wellness log table: couples unrelated records and complicates ownership/cascades.

## Consequences

- The UI remains quick: one click marks today, one click undoes.
- A supplement taken multiple times per day cannot currently have multiple marks; this is a documented limitation.
- Existing supplement deletions remove their history as expected.
