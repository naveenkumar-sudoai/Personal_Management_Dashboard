# ADR 0031 — Local synthesized sound effects

- Status: Accepted
- Date: 2026-12-23

## Context

The user asked for satisfying sound feedback across the app. The application is local-first, the dependency policy deliberately avoids unnecessary libraries, and audio must not block the egui thread or make ordinary use fail when a desktop has no audio server. A new preference also has to survive config upgrades, and sound output should remain optional.

## Decision

- Add an app-layer `sound` module that synthesizes eight short mono 16-bit WAV effects in memory at 44.1 kHz (task complete, task/item added, reminder, success, timer start, timer pause, timer stop, error).
- Do not add an audio crate. Playback uses the first available local player among `pw-play`, `paplay`, `aplay`, `ffplay`, `play` and `mpv`. Missing players or an unavailable server are silent; no error toast is shown.
- Render and cache WAVs per effect and volume under `<data>/sounds/`. The cache is generated output and safe to delete.
- Run playback on a dedicated `pcc-sounds` worker with an `mpsc` queue so the UI thread never waits for audio, and serialize sounds instead of mixing them.
- Add `[sounds]` to configuration: `enabled` (default true) and `volume` 0–100 (default 55). This is configuration schema 6; older configs gain defaults on load. Unknown sections still survive normalization.
- Settings → Sound effects exposes the enable switch, volume slider and a preview button per effect. Hooks are explicit at meaningful actions and error toasts.

## Consequences

- No new Rust dependency, binary asset, download or network request is involved. The cache can be regenerated at any time.
- Sound requires a working local player and audio server. The app stays fully functional without them.
- A new config schema bump is required whenever the sound preference shape changes. The export includes the `[sounds]` settings and never includes keys.
- Sounds fire only while the app is running and are not tied to desktop notifications; there is no daemon or offline delivery.
- The audio worker is desktop-only. Domain and storage crates remain audio-free, preserving reuse by future mobile/background adapters.

## Alternatives considered

- `rodio`/`cpal` or another audio crate: rejected for this milestone; it adds native audio dependencies and device-management surface for a small chime feature.
- Bundling WAV assets in the repository/package: rejected because generated tones are deterministic, tiny on disk and easy to tune, and avoid binary asset review.
- System beep / terminal bell: rejected because it is harsh, lacks volume control and is not a designed sound pal.
- Playing synchronously in the UI: rejected because it would stall frames and could hang on a bad audio server.
