# ADR 0030 — Multi-recipe meals, independent reminders and full local export

- Status: Accepted
- Date: 2026-12-23

## Context

The meal planner tied one `(plan_date, slot_id)` to one recipe, but real breakfasts and other meals can contain multiple dishes. Reminder-like behavior existed only for calendar events and only in the app. The user asked for a general “did I do it?” check-in system spanning wellness, meals, projects, journal and other modules, plus a way to export the complete local data record. The data model must stay modular for future module-specific reminder creation.

## Decision

### Meal plan

Migration 14 rebuilds `meal_plan_entries` without the `(plan_date, slot_id)` unique constraint, copying existing rows. The service keeps `set_meal_plan_entry` as a whole-slot replacement and adds `add_meal_plan_entry`; the weekly planner shows every entry per slot with an Add recipe picker and per-entry removal. Home reads all of today’s entries. AI gains `kitchen.meal_plan.add` while `set` remains the replace operation.

### Reminders

Reminders move into the independent `reminders` module with their own tables, domain/service, repository, view, editor and actions. A reminder is a schedule, local time, optional module target and a generic completion log. It does not hold a foreign key to the target record; the target is navigation metadata. This lets any module later add “remind me” shortcuts without taking ownership of reminder storage. `pcc-app` owns the notification sweep; `pcc-life` owns due calculations. Notifications are best-effort `notify-send` plus in-app toasts while PCC is running; there is no daemon in this milestone.

### Export

Settings → Data exports every module record, all reminder records/logs, sanitized settings and an attachments manifest into one JSON file under `exports/full/`. Export runs in a background worker with its own SQLite connection so it does not hold the live UI connection. The original SQLite backup path remains the disaster-recovery mechanism. API keys remain in the OS keyring and are never part of the export.

## Consequences

- Schema version 14; older databases upgrade and preserve existing meal-plan rows.
- Users can add several recipes to a slot and remove them individually; `set` still means “replace the slot”.
- Reminders are independent of target modules, so deleting a routine/project does not delete the reminder. The target module is validated only as a known module.
- Notification delivery is local-session-only. Scheduling while PCC is closed requires a future daemon or a startup-time “missed reminder” policy, which this ADR does not introduce.
- The export is not a binary archive of attachments. It lists attachment relative paths and includes a note; backups remain the complete SQLite recovery copy.
- AI data control now includes reminders, multi-recipe meal add and a confirmation-gated `data_export` tool that starts the same background JSON export. System settings, backups/restores, updates and API keys remain manual.

## Alternatives considered

- Making reminders a field on each module record: rejected because it would duplicate scheduling, logging and notification logic and couple modules.
- A systemd user timer/daemon now: rejected for this milestone because it adds installation and lifecycle surface without a user-visible background service design.
- Putting multiple recipe ids in one JSON column: rejected in favor of normalized rows so ordering, per-entry removal, servings and foreign keys remain first-class.
- Exporting a zip with attachments: deferred; the JSON export is immediately inspectable and the attachment manifest states what to copy.
