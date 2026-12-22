# Calendar

## Purpose

An independent local calendar for events, appointments, reminders and task due dates. External calendar synchronization is a later feature; the initial module must not depend on network services.

## Status

**Planned — not implemented.** The navigation entry is visible by default and opens an honest planned page. No calendar tables, events or reminders exist and no calendar data is stored.

## Planned features

- Monthly, weekly and daily views.
- Local events and appointments with descriptions.
- Recurring events.
- Reminders.
- Calendar navigation.
- Task due dates displayed alongside events.
- Independent local calendar; optional external synchronization later.
- Upcoming-events dashboard widget (`upcoming_events` is already registered as planned).
- Configurable calendar views and start-of-week preferences if needed.

## Proposed data models (not yet implemented)

- Event: id, title, description, start/end, all-day flag, timezone/UTC semantics, recurrence, reminder policy.
- Reminder: event id, offset/time, sent/acknowledged state.
- Recurrence rule with explicit series identity to avoid duplicate-instance problems.
- Task integration reads due dates from tasks; it must not copy or mutate tasks.

## Database tables

**None yet.** Do not assume a schema exists. Follow the append-only migration process when designing it.

## Interfaces

**None yet.** Planned boundaries:

- Calendar service for event CRUD and recurrence expansion.
- Reminder scheduling in the application layer (explicit local notifications; no background network).
- A repository trait in a future calendar domain crate if the boundary is substantial.

## Dependencies

Planned: `pcc-core`, `pcc-tasks` for due-date display, local time/date handling. Do not add cloud calendar SDKs for V1.

## Tests

None yet; only registry/planned-page coverage exists.

## Extension instructions

1. Design UTC event storage/local display semantics and recurrence expansion.
2. Add migration(s) and schema tests with FK/cascade rules.
3. Add domain validation (end after start, reminder bounds).
4. Add application services and tests.
5. Add month/week/day views with empty/loading/error states.
6. Add task due-date queries through `TaskService` without mutating tasks.
7. Activate `upcoming_events` and document it.
8. Do not implement external sync unless separately approved.
