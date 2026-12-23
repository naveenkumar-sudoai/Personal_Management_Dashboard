# ADR 0014 — Configurable global shortcuts as validated text bindings

- Status: Accepted
- Date: 2026-12-23

## Context

Global keyboard shortcuts were hard-coded. The application is explicitly configurable, so users should be able to remap them without a runtime plugin system. Binding capture in egui can conflict with normal text input and with the shortcuts themselves, and editing must remain human-readable in TOML.

## Decision

- Store global bindings in `[shortcuts]` in `config.toml` as strings such as `Ctrl+Shift+N`.
- Keep the configuration type in `pcc-core` without an egui dependency. The desktop parses the text into egui shortcuts.
- Require Ctrl, Alt or Command/Meta for non-function-key bindings, preventing an accidental bare key from intercepting text input.
- Edit bindings as validated text fields in Settings; each row can be reset and all can be reset to defaults. Invalid bindings are reported and fall back to defaults at runtime; duplicate bindings report a conflict and use the first matching action.
- Fill empty module slots to nine entries on normalization. Module shortcuts follow sidebar order.
- Keep task-editor save and Esc close editor-local for now; they are displayed as fixed conventions.

## Alternatives considered

- A key-capture recorder: nicer UX, but needs extra modal/input state and avoids conflicts with text fields and shortcuts.
- A dynamic plugin registry: unnecessary for a fixed set of global actions and would complicate startup.
- Storing egui serialized shortcut structs: couples config to a UI library and duplicates its internal representation.

## Consequences

- Users can remap the global actions in TOML or Settings without code changes.
- Configuration schema and docs must describe the textual syntax and fallback behavior.
- Editor-local keys remain a documented extension point for a later pass.
