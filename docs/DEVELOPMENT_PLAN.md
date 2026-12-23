# Development plan

Last updated: 2026-12-23

Living roadmap for Personal Command Center. The original brief drives the phases; this file records what is actually done and what remains. See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) for the honest checkbox state.

## Guiding constraints

- Reliable > impressive-looking; working/tested > empty screens.
- Local-first; no mandatory account, cloud, login or AI key.
- Native Rust; egui/eframe; SQLite; TOML.
- No cycles; domain/business logic independent of desktop code.
- Append-only migrations; confirmations for destructive actions.
- Git integration is read-only. AI is explicit-request only. No ambient requests.
- Updates are explicit, checksum-verified and confirmation-gated.
- No cloud/mobile sync in V1 without separate approval.
- Report gaps instead of describing placeholders as complete.

## Phase 0 — environment (done)

Rust 1.100.1/Cargo 1.100.1, edition 2024; graphical prerequisites verified. `rustfmt`/`clippy` installed project-locally from matching Fedora RPMs; no system change. The real GitHub remote was inspected read-only; no tags/releases/pushes were created.

## Phase 1 — foundation (mostly complete)

Done: workspace, native window, sidebar, module registry, Home dashboard, config, theme, SQLite/migrations, backup creation/integrity, task management, packaging, installer/uninstaller, explicit updates, release workflow, docs.

Done in the current checkpoint: confirmed restore from a backup list, integrity/schema validation, pre-restore safety copy, blocked restore screen, rollback attempt after a failed final check.

Remaining:

- Publish the first tagged GitHub release (maintainer action; not done here).

## Phase 2 — Planning and Journal

### Goals/milestones — done

Goal records, horizons, states, target dates, milestones, task links, progress, filters and Home widget.

### Saved/custom task views — done

Named views store a base view, search, category, priority and tag. They can be applied, saved and deleted with confirmation.

### Journal — done except optional vault linking

Daily Markdown entry, editor/preview, autosave with errors, tags, search, links to tasks/goals/projects, previous/today/next, configurable prompts, Markdown export, Home widget and optional Obsidian write/open using a configured vault. Existing notes are not overwritten.

### Remaining planning refinements

- Task drag ordering.
- Configurable custom daily/weekly view definitions beyond the current base-view + filters model.

## Phase 3 — Projects (mostly complete)

Done: project records/status/dates/milestones, task links, Markdown notes, one active timer, session history, total tracked time, read-only local Git inspection and a Home timer widget.

Done: pause/resume as session boundaries with a persisted singleton paused state, and a local-time session-correction modal.

Remaining:

- Better activity-history correlation between commits and sessions.
- GitHub API integration (read-only) if later approved.
- Project milestones and sessions are not projected into the calendar.

## Phase 4 — Calendar and Wellness

### Calendar — partial

Done: local events, all-day/timed, notes/location, daily/weekly/monthly recurrence with optional end date, month/week/day views, navigation, task due-date projection and a Home upcoming-events widget.

Done: in-app timed-event reminders with bounded lead times and per-occurrence session suppression. Remaining: OS notifications, per-occurrence exceptions, timezone-aware events, external sync and calendar preferences (start of week, default view).

### Wellness — done for implemented scope

Done: custom daily/weekly routines, weekday selection, notes, completion check-ins/history, archive/restore and a Home daily-routines widget.

Remaining: structured exercise sets/reps/duration records. Routine completion is currently a single per-date mark with no separate note-entry UI. The Wellness rhythm widget now shows seven-day completion across routines.

## Phase 5 — Kitchen and Inventory

### Kitchen — done for implemented scope

Done: ingredients/stock/units/categories/thresholds with aliases/location/expiry, recipes with unit-aware scaling, missing-ingredient checks, confirmed deduction, custom meal slots/weekly planner, supplements with daily intake history, manual/missing-item shopping and Home meal-plan/ingredient-alert widgets.

Remaining: recipe/ingredient photos, recipe tags/categories, multiple recipes per slot, import/export and a stock-movement ledger.

### Inventory — done for implemented scope

Done: tools/equipment/components/consumables, quantities, units, locations, categories, low-stock filter, notes and maintenance history with next-due dates.

Done: manufacturer/model/part/package, purchase date/price/source, datasheet URL and QR label preview/SVG export. Remaining: photo/binary attachments, purchase-history entries, label-printer integration and a dedicated Home inventory widget.

## Phase 6 — Advanced integrations

Done: explicit DeepSeek/OpenAI-compatible chat networking, OS-keyring credential store, manual Send, no-redirect/no-prompt HTTP hardening, settings/panel key controls, Home widgets for current modules, saved task views and local Git inspection.

Remaining:

- AI control of system settings, backups, updates and API keys (data-module control is implemented in 0.4.0).
- Optional provider streaming/history.
- Optional read-only GitHub API integration.
- `recent_activity` widget and richer `wellness_ritual` widget.
- Broader automation without adding ambient AI or cloud dependence.

## Cross-cutting workstreams

### Reliability

- More tests for migration upgrades from prior databases.
- Robust background-job cancellation where writes may be in progress.
- Consider a stock-movement/audit ledger for kitchen/inventory.

### Data and portability

- Domain/repository interfaces remain desktop-free.
- Stable UUIDs/UTC timestamps; local dates as `YYYY-MM-DD`.
- No direct cloud coupling. Optional export formats can be added later.
- Attachments remain outside SQLite when implemented.

### UX

- Consistent components/spacing; theme-aware colors.
- Keyboard navigation, shortcut help and validation diagnostics for configurable shortcuts.
- Confirmation for destructive actions and useful empty/error states.
- No fake seeded personal data. Only structural defaults.

### Distribution

- Versioned user-level package, installer/uninstaller and data preservation are in place.
- Update checks/downloads are explicit; installation requires confirmation and checksums.
- `current`/`previous` layout supports rollback; source builds cannot self-replace.
- No fake releases or URLs. No push/tag by autonomous agents.
- Future signed releases/AppImage/RPM/Flatpak can be added without weakening the safety path.

## Definition of done

1. Acceptance cases recorded.
2. Domain/business rules with validation.
3. Repository/migration with rollback/upgrade consideration.
4. Application service with tests.
5. UI with loading/empty/success/error states.
6. Destructive confirmation where applicable.
7. Documentation/status updated.
8. Format/check/clippy/tests and a launch/package smoke check.
9. Distribution changes tested in disposable homes.

## Immediate next tasks

1. Optional system-operation AI coverage with separate confirmation/audit design.
2. Project activity feed and commit-to-session correlation.
3. Recipe/ingredient photo attachments and recipe tags/categories.
4. Inventory photo attachments and purchase history.
5. Optional offline reminder/calendar delivery while PCC is closed.

## Parked ideas (not scheduled)

- **Google sign-in and opt-in friend competition/leaderboards.** Parked at the user's request on 2026-12-23; not approved for implementation. A future design needs an ADR covering authentication and account recovery, an optional backend or relay, friend relationships, opt-in data sharing, privacy/export/deletion, anti-cheat/integrity rules and a fully offline fallback. The core application must remain usable without an account.
