# ADR 0001 — Native Rust desktop shell with egui/eframe

- Status: Accepted
- Date: 2026-12-23

## Context

Personal Command Center needs a polished interactive desktop UI that can grow into many modules, remain fast and resource-efficient, and avoid a browser runtime. The project direction is native Rust; no React, Electron, JavaScript frontend or WebView is permitted.

Candidates considered included a native WebView wrapper (Tauri-like), GTK/Relm4, Iced and egui/eframe.

## Decision

Use **egui/eframe 0.38.1** with the **glow** renderer and native winit windowing.

- Compile with X11 and Wayland support.
- Use the default fonts plus system font fallback for broad glyph coverage.
- Build a custom theme and custom-painted navigation/card controls instead of relying on a prebuilt widget set.
- Use the same immediate-mode shell for all modules; domain/storage crates remain independent of egui.

## Consequences

Positive:

- Fully native Rust binary; no Node runtime, WebView or JS APIs.
- Direct control over the visual language and responsive layout.
- Easy custom widgets, charts and canvas-like displays later.
- Lightweight compared with mixing in a full browser engine.
- eframe supplies windowing, persistence, clipboard and accessibility support.

Trade-offs:

- Immediate-mode UI requires care with ID stability, caching and borrow patterns.
- UI is not built from native desktop controls; screen-reader behaviour depends on egui/AccessKit.
- No HTML/CSS ecosystem; charts and rich text must be built in Rust.
- eframe 0.38 has a different app/panel API from many older tutorials (`App::ui`, `Panel::...`, `Id::unique`).

## Follow-up

- Keep all SQL, domain logic and AI tool contracts out of egui code.
- Add UI automation tests when a practical mechanism is available.
- Re-evaluate the renderer only for a concrete performance/feature need; avoid casual dependency upgrades.
- If future mobile clients use a different UI layer, reuse `pcc-tasks`/future module crates and repository interfaces, not the desktop views.
