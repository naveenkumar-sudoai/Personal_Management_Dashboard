# Reminders

## Purpose

Reminders are lightweight recurring check-ins for the rest of the personal system: “Did you do yoga?”, “Did you eat breakfast?”, “Update the project”, “Write today’s journal”. They are independent records, not fields owned by wellness, kitchen, projects or journal.

## Status

Available. One-time, daily, weekly and monthly reminders; optional target module; completion history; due indicators; desktop notifications while PCC is running.

## Implemented behavior

- Create/edit/delete reminders with a title, notes, local time, schedule, enabled flag and optional target module.
- Schedules: once (a date), daily, weekly (one or more weekdays) and monthly (day clamped to the month’s last day).
- One completion per reminder per local date, with an optional note; unchecking removes that day’s completion.
- Reminders are disabled with a checkbox rather than deleted. Deletion removes the reminder and its completion history after confirmation.
- The Reminders page shows today’s due check-ins, all reminders and recent completion history.
- A top-bar bell and sidebar dot show the due count. Clicking the bell opens Reminders.
- The in-app checker runs while the app is open, once per due reminder per local date. It sends a best-effort `notify-send` desktop notification and an in-app toast. Calendar reminders use the same desktop notification path.
- Full-app AI control includes reminder create/update/delete, enable/disable, completion logging and clearing; deletes and log clearing are marked destructive.
- A full data export includes reminders and their logs.
- The AI target module is validation-only metadata and navigation: the app does not silently complete the target module when a reminder is checked off.

## Data

- `crates/life/src/reminders.rs`: `Reminder`, `ReminderDraft`, `ReminderSchedule`, `ReminderLog`, `ReminderLogDraft`, `ReminderRepository`, `ReminderService`.
- `crates/storage/src/sqlite_reminder_repository.rs`, migration 14 in `crates/storage/src/migrations.rs`.
- `crates/app/src/views/reminders.rs`, `reminder_editor.rs`, `reminder_actions.rs`.
- `crates/app/src/ai_control/reminders.rs`.

Tables:

```text
reminders(id, title, notes, schedule, time_minute, once_date, weekdays, month_day, enabled,
          target_module, last_notified_on, created_at, updated_at)
reminder_logs(id, reminder_id, log_date, completed_at, note, created_at)
```

## Tests and checks

- `pcc-life` reminder due/schedule unit tests.
- `pcc-storage` `reminder_workflow.rs` CRUD, notification marker and completion-log round trip.
- `pcc-app` AI reminder and multi-recipe meal-plan tool test.
- `pcc-app` full-export bundle test includes the reminders section.

## Known gaps

- Notifications only fire while PCC is running. There is no daemon, systemd user timer or offline scheduler.
- `notify-send` must be available and a notification daemon reachable; the in-app toast remains the fallback.
- A reminder cannot target a specific routine, project, task or journal entry yet; the target is a module.
- Checking off a reminder does not mark a linked module record complete.
- Reminder completion notes are available through the AI tool and data model; the module view’s Done button logs an empty note.
