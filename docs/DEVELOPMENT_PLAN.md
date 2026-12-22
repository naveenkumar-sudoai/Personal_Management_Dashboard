# Development plan

This is a living roadmap. Requirements come from the project brief; details are tracked here so future agents do not need the original conversation.

## Guiding constraints

- Reliable > impressive-looking.
- Working, tested functionality > empty screens.
- Local-first; no mandatory account, cloud, login or AI key.
- Native Rust throughout; egui/eframe desktop shell; SQLite local store; TOML configuration.
- Modular boundaries with no cycles; domain/business logic independent of window code.
- Every schema change is an append-only migration.
- Feature work ends with tests, documentation updates and a build/run check.
- Git integration is read-only until explicitly expanded.
- Do not implement cloud or mobile synchronization in V1 unless separately approved.
- Updates are explicit, checksum-verified and confirmed; never install silently.

## Phase 0 — environment inspection (complete)

- Inspect only the workspace and development toolchain.
- Confirm Rust and Linux build prerequisites.
- Do not install system packages automatically; report missing ones.
- Preserve existing files.

Status: done. Rust 1.100.1 and all graphical/native prerequisites are present. `rustfmt`/`clippy` were initially missing; the follow-up pass installed matching components project-locally (no system modification) and the full formatting/lint gates pass.

## Phase 1 — foundation (mostly complete)

Required:

- [x] Cargo workspace with meaningful crate boundaries.
- [x] Native window.
- [x] Persistent left navigation.
- [x] Home dashboard with usable widgets.
- [x] Main content framework.
- [x] Collapsible AI panel shell.
- [x] Settings.
- [x] Theme system.
- [x] Module registry.
- [x] SQLite initialization.
- [x] Versioned migrations.
- [x] Configuration storage.
- [x] Backup foundation with integrity verification and automatic backups.
- [ ] Automated restore with confirmation and safe rollback/restart semantics.
- [x] Documentation set.
- [x] First functional feature module: task management.
- [x] Versioned user-level Linux packaging, launcher/menu/icon integration and in-app updates (follow-up V1 work).

Residual work before declaring Phase 1 fully complete:

1. Safe restore of a selected backup.
2. Configurable keyboard shortcuts (acceptable to defer if documented).
3. Publish the first tagged GitHub release when the maintainer chooses; no release has been pushed.

Formatting/lint are complete. Distribution/update code is implemented; its live GitHub-release path remains unexercised until a release exists.

## Phase 2 — Planning and Journal

### Goals and milestones

- Goal records independent from tasks: long-term/short-term, target date, notes, completion history.
- Milestones with due dates and completion.
- Link tasks to goals.
- Goal progress view.
- Goal widgets on Home (`goal_progress` is already registered as planned).
- Search/filter goals.
- Tests and docs.

### Planning views

- Saved custom task views built on the existing `TaskFilter`.
- Configurable daily/weekly views rather than fixed filters.
- Tag management (organisation-level rename/delete) if needed by real use.
- Optional bulk operations.

### Journal

- Daily Markdown entry keyed by date.
- Editor + preview, autosave with error handling.
- Tags, search, project-linked and activity-linked entries.
- Previous-entry navigation.
- Customisable end-of-day prompts:
  1. What did I accomplish?
  2. What did I learn?
  3. What problems did I encounter?
  4. What should I do tomorrow?
  5. Additional personal notes.
- Export to Markdown.
- Optional Obsidian link/open; never modify an existing vault without explicit configuration.

### Home integration

- Journal widget (`journal_entry`, planned).
- Goal-progress widget activation.

## Phase 3 — Projects

- Project records: description, status, dates, milestones, tasks, repository URL/path, notes, history, time tracking.
- Project-task integration.
- Local Git repository registration selected by the user.
- Read-only Git inspection: commits, authors, dates, branches, changed-file summaries and status.
- Current-day commits and association with project activity.
- Project timer: start/pause/resume/stop, survives restarts, prevents duplicate active sessions, manual correction, notes.
- Session review: time, new commits, changed files, notes, completed tasks; optional journal link.
- Never auto-commit/push/pull/reset/checkout or modify repository files.
- GitHub API design optional later; no setup-time token required; never expose credentials.
- Do not assume commits equal work time.
- Activate project-related dashboard widgets.

## Phase 4 — Calendar and Wellness

### Calendar

- Independent local calendar.
- Month/week/day views.
- Events/appointments with descriptions and reminders.
- Recurring events.
- Show task due dates.
- Navigation.
- External calendar sync later.

### Wellness

- Custom exercise, yoga, meditation and personal-routine records.
- Name, duration, sets, repetitions, notes, date, completion and history.
- Routine builder for daily/weekly schedules.
- No hardcoded fitness programme.
- History and future wellness widgets.

## Phase 5 — Kitchen and Inventory

### Kitchen

- Ingredients with quantities, units, custom units, categories, storage location, expiry, low-stock threshold, notes and custom aliases.
- Flexibly support Indian cooking terms without enforcing a fixed catalogue.
- Recipes: name, ingredients/quantities, servings, prep time, instructions, categories, tags, optional photographs, personal modifications.
- Serving-size adjustment and quantity recalculation.
- Ingredient availability and missing-ingredient lists.
- Meal planner: daily/weekly, breakfast/lunch/dinner/custom slots, saved recipes, custom diet plans.
- Supplements: user-entered records, schedules, notes, intake history; no medical or dosage advice.
- Shopping list from missing recipe ingredients and manual items.
- Never deduct pantry stock without explicit user confirmation.

### Inventory

- Personal tools/equipment: name, category, manufacturer, model, purchase info, condition, storage location, notes, manual link, maintenance history.
- Electronics components: name, manufacturer, part number, category, package, quantity, unit, storage location, datasheet URL, minimum stock, notes.
- Search/filter; future QR labels.
- No fixed global component catalogue.
- Activate kitchen/inventory widgets.

## Phase 6 — Advanced integrations

- Working DeepSeek provider and OpenAI-compatible endpoints; explicit requests only.
- OS credential-store integration; session-only fallback when secure storage is unavailable.
- Application tool layer with confirmation and data minimisation.
- AI tools for task search/create, goals, projects, activity summaries, ingredients/recipes, journal drafts, inventory and schedule organisation.
- Optional GitHub API integration.
- Additional configurable widgets and automation.
- No cloud synchronization unless separately approved.

## Cross-cutting workstreams

### Reliability

- Append-only migrations, transactions, integrity checks, safe backups.
- Restore and rollback semantics.
- Better empty/loading/error states.
- Avoid UI blocking for all file/network/Git work.
- Background workers need cancellation, status and tests.

### Data and portability

- Keep domain and repository interfaces free of desktop code.
- Stable UUIDs and UTC timestamps from the beginning.
- Export/restore and future sync adapters through repository boundaries.
- Keep attachments outside SQLite.
- No direct cloud coupling.

### UX

- Consistent components and spacing.
- Theme support for every new surface.
- Keyboard navigation and shortcut help.
- Confirmation for destructive operations.
- Meaningful empty states, not sample fake data.
- Responsive layout.

### Distribution and updates

- Versioned user-level package, install/uninstall integration and data preservation are in place.
- Update checks/downloads are explicit; packages require `SHA256SUMS`; installation requires confirmation.
- The `current`/`previous` layout supports recoverable rollback; source builds cannot self-replace.
- The actual GitHub repository is the release source. No fake URLs and no silent upgrades.
- An AppImage, RPM/Flatpak channel or signed releases can be added later without weakening this path.
- Publishing a release requires a maintainer to bump the version and push a matching tag; agents do not push tags/releases.

### Documentation

- Update module READMEs, `DATA_MODEL.md`, `IMPLEMENTATION_STATUS.md`, `AI_CONTEXT.md` and ADRs every milestone.
- Document new contracts and safety boundaries.

## Definition of done for a feature

1. Requirement/acceptance cases recorded.
2. Domain and business rules implemented with validation.
3. Storage interfaces and migrations implemented.
4. Application service implemented.
5. UI implemented with loading, empty, success and error states.
6. Tests added for business rules and storage.
7. Documentation and status updated.
8. `check`, tests, and launch smoke test completed.
9. Formatting/lint tools run; gaps reported.
10. For distribution changes, install/uninstall and update safety are exercised in a disposable home.

## Immediate next tasks

1. Implement safe backup restore and close the Phase 1 reliability gap.
2. Goals and milestones.
3. Journal.
4. Projects and read-only Git plus timer.
5. Calendar/wellness, kitchen/inventory, integrations.
