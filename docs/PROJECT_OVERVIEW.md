# Project overview

## Vision

Personal Command Center is a single native desktop home for everyday life and engineering work. It should eventually be the first place to check in the morning and the last place to record progress at night, without becoming a web app, a social product or someone else's cloud.

The system is intentionally integrated but modular: tasks can connect to goals, projects and the calendar; journal entries can reference project sessions; recipes can check ingredients; inventory can support those projects; and an optional assistant can search across modules through safe application services. Each module must remain independently understandable and testable.

## Core principles

1. **Local-first.** SQLite and local files are the source of truth. No account, cloud backend, login or mandatory network is required.
2. **Native Rust.** egui/eframe for the desktop shell, rusqlite for local SQL, TOML for configuration. No React, Electron, JavaScript frontend or WebView.
3. **Reliable over flashy.** Atomic writes, explicit confirmations, safe migrations, real error states and honest implementation status.
4. **Working before wide.** A narrow, tested feature is better than a module-shaped placeholder.
5. **Modular.** Domain logic and storage interfaces live outside desktop window code; modules communicate through service contracts.
6. **Customisable.** Modules, navigation order, dashboard widgets, categories, lists, recipes, units and prompts are user data, not hardcoded application constants.
7. **Low dependency weight.** Add libraries only for a concrete need. Tokio and cloud SDKs are not present in this milestone.
8. **Portable.** Keep IDs, domain types, repository interfaces and business rules independent of Linux/egui where possible.
9. **Future-sync ready by design, not implementation.** Stable UUIDs, UTC event times, separate attachments and repository boundaries make future adapters possible without adding sync complexity now.
10. **Truthful handoff.** Never describe a contract, shell or planned page as a finished feature.

## Product shape

A persistent left navigation sidebar exposes the declared modules. A top bar provides global search, a new-task action and the optional AI panel toggle. The central area changes by module. A page can be added or hidden, but Home and Settings remain available.

The AI assistant is a collapsible panel that can be opened over any module. It is optional and makes no request unless the user presses Send. The current build supports explicit DeepSeek/OpenAI-compatible chat with OS-keyring credentials, full read/write control over local data modules through confirmation-gated `app_catalog`/`app_read`/`app_apply` tools, and DeepSeek ASR voice input. System settings, backups/restores, updates and API keys remain manual.

The default visual language is dark and calm: deep neutral surfaces, a single accent colour, clear typography, compact metadata and restrained cards. Light mode, accent choices and density are user-configurable. The application should feel professional rather than decorative.

## Main modules

| Module | Intended role | Current state |
| --- | --- | --- |
| Home | Configurable overview of tasks, goals, projects, routines, meals, stock and derived activity | Available for all implemented data-backed widgets |
| Planning | Tasks, goals, lists, priorities, deadlines, history, saved views, bulk actions and shared tags | Available |
| Calendar | Local events, recurrence, in-app/desktop reminders, task due dates and navigation | Available for the in-app scope; external sync missing |
| Reminders | One-time/daily/weekly/monthly check-ins, target modules, completion history and due indicators | Available; notifications while PCC is running |
| Wellness | Custom daily/weekly routines and completion history | Available |
| Kitchen | Ingredients with aliases/location/expiry, recipes/scaling, multi-recipe meal plans, supplements/history and shopping | Available for documented scope; no photos |
| Projects | Projects, milestones, pause/resume timer segments, session correction, frozen completion wrap-ups and read-only local Git | Available for local Git scope; no GitHub remote API |
| Journal | Markdown daily entries, prompts, search, links, export and optional Obsidian write/open | Available |
| Inventory | Personal tools/equipment, electronics components, part/purchase details and QR labels | Available for documented scope; no photo attachments |
| AI Assistant | Optional explicit chat | Partial; explicit chat with OS-keyring credentials, full-app read/write tools with confirmations and DeepSeek ASR voice; system operations remain manual |
| Settings | Appearance, sound effects, navigation, dashboard, startup, data/backup restore, full JSON export, GitHub backup, AI, updates, shortcut editing and about | Available; several refinements remain gaps |

## Current milestone scope

Phase 0 and almost all of Phase 1 are implemented, including safe backup restore. The current 0.6.0 line adds project completion wrap-ups and an opt-in scheduled GitHub backup of the full export, on top of local sound effects and the goals, calendar events, journal, projects/timer/read-only Git, wellness routines, multi-recipe kitchen meal plans, reminders, inventory, saved task views, full local JSON export and explicit AI chat with OS-keyring credentials. AI control of system operations, offline notification delivery and several optional refinements remain. Native screens store no fake personal data.

V1 also has a user-level Linux package and desktop integration: a versioned
`~/.local/opt/pcc` installation, stable launcher, application menu entry, icon
and preserving uninstall. Settings → Updates performs an explicit GitHub release
check, shows release notes, downloads and SHA-256 verifies the package, asks for
confirmation, atomically installs while retaining the previous version, can
restore the previous version and restarts PCC. Source/development builds cannot
self-replace. GitHub releases **v0.4.0**, **v0.5.0** and **v0.6.0** are published with the Linux
package and `SHA256SUMS`; v0.6.0 is current. The update card checks that real release feed rather than inventing an update.

The next feature priorities are offline reminder delivery, system-operation AI boundaries and the remaining optional refinements; see [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) for the exact checklist.

## Explicit non-goals for V1

- A Notion-style block editor, database builder or generic dashboard product.
- A browser/WebView shell.
- A cloud account, hosted database or mandatory login.
- GitHub as the application database.
- Automatic Git write operations.
- Medical, nutrition or supplement dosage recommendations. The application stores only user-supplied information.
- Background AI requests or silent data transmission.
- Cloud sync in the current implementation phase.
- A dynamic executable plugin system.
- A fixed exercise programme, fixed Indian ingredient catalogue or fixed electronics component database.

## Target environment

Primary target: Fedora Linux with GNOME, with compatibility for Hyprland and other Wayland/X11 desktops. The application is natively compiled and uses the installed windowing/GL stack. It should not require a desktop-specific runtime.

The architecture deliberately keeps the following independent from egui and windowing:

- domain models in `pcc-tasks` and `pcc-life`;
- repository interfaces;
- configuration models and paths in `pcc-core`;
- future modules' domain and storage interfaces.

That separation is the preparation for future mobile apps and multiple-device sync. No mobile app or sync service is implemented.

## Runtime data philosophy

- Configuration is human-editable TOML under the application's own XDG config directory.
- Structured personal records are in a local SQLite database under its own XDG data directory.
- Attachments will live in a managed directory rather than as binary blobs in ordinary records.
- Backups are verified SQLite databases in the application's backup directory.
- Downloaded update archives are cache data under the application's own data directory; installation, update and uninstall never touch the database, configuration or attachments.
- The application manages its own autostart entry only when explicitly enabled.
- No unrelated configuration files, repositories, vaults or startup entries should be modified.

## Documentation map

- [README](../README.md) — build, run, features, limitations.
- [AGENTS](../AGENTS.md) — working agreement for coding agents.
- [AI_CONTEXT](AI_CONTEXT.md) — continuation entry point.
- [ARCHITECTURE](ARCHITECTURE.md) — crate boundaries, runtime flow, storage and AI contracts.
- [DATA_MODEL](DATA_MODEL.md) — schema and configuration details.
- [MODULE_REGISTRY](MODULE_REGISTRY.md) — navigation/widget metadata and extension rules.
- [DEVELOPMENT_GUIDE](DEVELOPMENT_GUIDE.md) — workflows and conventions.
- [DEVELOPMENT_PLAN](DEVELOPMENT_PLAN.md) — phased roadmap.
- [IMPLEMENTATION_STATUS](IMPLEMENTATION_STATUS.md) — exact current status.
- [INSTALLATION](INSTALLATION.md) — package format, install/launch/update/rollback/uninstall.
- [decisions/](decisions/) — ADRs for significant choices.
- [modules/](modules/) — per-module documentation.

## Definition of success

The project succeeds if it becomes a dependable daily tool that can be extended for years without becoming brittle: data remains recoverable, new modules can be added without rewriting the shell, every significant feature has tests and clear documentation, and the user never has to trade privacy for ordinary functionality.
