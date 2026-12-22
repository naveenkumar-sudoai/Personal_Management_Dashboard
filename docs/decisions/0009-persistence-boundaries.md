# ADR 0009 — TOML for application preferences, eframe RON for window/egui state

- Status: Accepted
- Date: 2026-12-23

## Context

The application needs to remember appearance, module order, dashboard composition, AI preferences, startup, backup and last module. It also needs to remember window position/size, maximized state and interactive egui state. Requirement documents name TOML as the configuration format, but eframe has its own persistence mechanism for window/egui memory.

## Decision

- Use **TOML** (`config.toml`) for application-owned user preferences and layout:
  - appearance;
  - navigation order/visibility and last module;
  - dashboard order/visibility/width;
  - AI provider preferences and panel visibility;
  - backup settings;
  - startup preference.
- Use **eframe's RON state** (`window-state.ron`) only for framework/window state and egui memory.
- Persist eframe state via `NativeOptions::persistence_path` under the data directory.
- On first launch, if no window-state file exists and `startup` window config requests it, explicitly maximize after the first frame. On later launches restore the stored state.
- Do not attempt to serialize egui internals into TOML.

## Alternatives considered

- All settings in eframe RON: less visible, framework-coupled, not human-editable as project configuration.
- All settings in TOML including window state and egui memory: fragile and duplicates framework internals.
- Database-only settings: less transparent than TOML and harder to edit/recover.

## Consequences

- The user-editable preferences remain inspectable as TOML.
- Window/egui state is restored reliably by the framework.
- Window geometry persistence cannot be backed up by copying `config.toml` alone; `window-state.ron` is separate.
- Application config validation/normalization does not operate on egui memory.
- A deleted `window-state.ron` resets window layout and triggers the configured first-run maximized behavior.
