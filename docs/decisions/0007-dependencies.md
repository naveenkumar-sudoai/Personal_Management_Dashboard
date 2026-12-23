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
| ureq | 2.12.1 | Explicit GitHub release updates; TLS via rustls, gzip disabled |
| serde_json | 1.0.157 | GitHub release metadata |
| semver | 1.0.28 | Release version parsing and ordering |
| sha2 | 0.11.3 | SHA-256 verification of update archives |
| hex | 0.4.3 | Checksum formatting/parsing helpers |
| tar | 0.4.47 | Update package extraction |
| flate2 | 1.1.11 | Gzip decoding for update packages |

Cargo resolves to highest Rust 1.95-compatible versions and commits the graph in `Cargo.lock`.

Deliberate omissions in this milestone:

- Tokio — update network work is explicit and runs on dedicated worker threads; no async runtime is needed yet.
- AI SDKs or background network clients — the AI layer remains contracts + shell only. The HTTP client is isolated to `pcc-updates` for explicit user-triggered release checks/downloads.
- keyring / secret-service Rust clients — the OS keyring is accessed through the system `secret-tool` CLI, with a session fallback (ADR 0023).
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
- No AI/Git network capability exists yet; future crates will need a new ADR.
- Update networking is isolated in `pcc-updates`; update packages require `SHA256SUMS` and a user-approved installed layout. See ADR 0010.
- `rustfmt` and `clippy` are development tooling, installed project-locally when needed, not runtime dependencies.
