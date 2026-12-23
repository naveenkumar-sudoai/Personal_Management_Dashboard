# ADR 0026 — Command-deck visual language and restrained motion

- Status: Accepted
- Date: 2026-12-23

## Context

The functional surface was complete enough for daily use, but the shell read as a generic dark dashboard. The user asked for a distinctive personal command-center look and a few polished animations without adding new features. Motion must not obscure data, steal focus, or require a web runtime.

## Decision

- Use a "command deck" visual language rather than a generic AI/dashboard style:
  - a quiet dot-grid workspace backdrop with a restrained accent bloom and radar rings;
  - a radar-style brand mark in the sidebar;
  - monospace operational labels such as `COMMAND DECK`, `LOCAL`, and `OPTIONAL / COMMS`;
  - deeper layered cards with soft shadows and rounded corners;
  - thin instrument-like edge lines on the sidebar and top bar.
- Add motion only where it clarifies state:
  - animate sidebar and filter selection/hover;
  - fade the central workspace for 0.22 seconds on module change;
  - slide and fade toasts on entry/exit;
  - animate the sidebar brand mark only while the window is focused.
- Keep the visual language usable in both dark and light themes. All accents and density continue to come from the existing appearance config.
- Do not add modules, data fields, interactions, or AI capabilities in this pass. No JavaScript, webview, or animation dependency is introduced.

## Alternatives considered

- Add a third-party icon/animation library: unnecessary and would expand the dependency surface.
- Animate everything continuously: would increase CPU use and make the interface noisy.
- Keep the existing flat dark dashboard: rejected by the user's request for a more distinctive UI.
- Add new customisation controls in this pass: deferred; the existing theme, accent and density settings remain the supported controls.

## Consequences

- The application has a more recognisable identity and subtler feedback when navigating.
- The only recurring animation is the small sidebar mark, and only while the window is focused; the rest are event-driven.
- UI changes are presentation-only. Database, config schema, AI tools and module behavior are unchanged.
