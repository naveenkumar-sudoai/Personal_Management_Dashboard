# ADR 0007 — Dependency selection and deliberate omissions

- Status: Accepted
- Date: 2026-12-23

## Context

The project prioritizes reliability, low resource consumption, maintainability and portability. The installed toolchain is Rust 1.100.1; eframe requires at least 1.95. We want current stable-compatible crates without pulling in a web runtime or an unnecessary async/network stack.

## Decision

Selected versions (see `Cargo.toml` and `Cargo.lock`):

| Dependency | Resolved | Role / features |
| --- | --- | --- |
| eframe / egui | 0.38.1 | Native UI; glow renderer, x11/wayland, accesskit, clipboard, links, persistence, default/system fonts |
| rusqlite | 0.44.0 | SQLite with bundled SQLite, backup and cache features |
| chrono | 0.4.46 | Local dates and UTC timestamps, serde, clock, std |
| serde | 1.0.230 | Configuration/domain serialization |
| toml | 1.2.3+spec-1.1.0 | Human-editable configuration |
| uuid | 1.29.3 | UUIDv4 stable identifiers |
| directories | 6.0.0 | XDG config/data paths |
| thiserror | 2.0.21 | Shared error enum definitions |

Cargo resolves to highest Rust 1.95-compatible versions and commits the graph in `Cargo.lock`.

Deliberate omissions in this milestone:

- Tokio — no async/network operations yet.
- keyring / secret-service clients — credential UI/provider implementations are Phase 6.
- HTTP clients and AI SDKs — no network call is permitted in Phase 1.
- Git/GitHub libraries — Projects is not started.
- image/chart/PDF libs — no attachment or dashboard-chart feature yet.
- No WebView/JS frontend.

## Alternatives considered

- eframe default renderer/wgpu: heavier; glow is enough for this UI and easier to keep as a baseline.
- An ORM: explicit SQL makes transactions and migration behaviour clear.
- A larger UI toolkit: eframe's custom painting directly supports the desired visual language and custom charts later.
- Adding Tokio early: not justified by two local worker threads.

## Consequences

- A smaller, focused dependency set and a fully native build.
- The workspace pins versions and treats eframe upgrade as a deliberate change.
- No AI/Git/network capability exists yet; future crates will need a new ADR.
- Missing Rust components (`rustfmt`, `clippy`) remain an environment limitation, not a project dependency.
