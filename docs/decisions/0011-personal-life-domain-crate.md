# ADR 0011 — Personal-life domain modules in a dedicated crate

- Status: Accepted
- Date: 2026-12-23

## Context

After tasks, the application gained goals, calendar, journal, projects, wellness, kitchen and inventory. Keeping these rules in the desktop crate would make storage adapters, future mobile clients and AI tools depend on egui. Putting them into `pcc-tasks` would blur the task aggregate. Each module still needs independent models and repository boundaries.

## Decision

- Add `pcc-life` as the UI-independent home for the personal-life domains.
- Keep one module file per domain (`goals`, `calendar`, `journal`, `projects`, `wellness`, `kitchen`, `inventory`) with typed ids, validation, repository traits and services.
- Keep SQLite implementations and migrations in `pcc-storage`.
- Dependency direction is `pcc-app → pcc-life → pcc-tasks → pcc-core`; `pcc-storage → pcc-life`; no domain crate depends on egui.
- Cross-module links are explicit join/link tables, not hidden task columns. Task, journal and project link operations are identity-preserving.
- Keep schema changes append-only.

## Consequences

- Rules remain reusable outside the desktop shell and testable without a window.
- Storage must implement more repository traits, but each is narrow and independently tested.
- Shared ids and module boundaries are explicit, which makes future sync adapters and mobile clients feasible.
- The task table stays stable; goal/project links can be extended without rewriting task rows.
