# ADR 0028 — Native icons and Home layout correction

- Status: Accepted
- Date: 2026-12-23

## Context

The 0.3.8 Home refactor left a top `Customize` row that consumed the remaining vertical space in the scroll area, pushing the bento below the fold. It also used the default `egui::ProgressBar`, whose minimum-fill cap appeared as a large knob on a 0/1 project, and it still rendered raw Unicode glyphs such as `◇`, `◎`, `☰` and `✧`. The user asked for the 0.4.0 surface to fit 1080p, use native vector icons and a semantic multi-accent palette, and collapse the assistant drawer by default.

## Decision

- Replace the top Home row with a fixed-height 56px Command Focus Strip. The strip is constrained with `allocate_ui_with_layout`; it contains the first today/upcoming task, task counts and the private `customize` navigation target.
- Keep the task widgets enabled and orderable in configuration, but render their focus summary in the strip instead of separate full-width Home rows. The four main Home rows remain hero, goals/events, life tiles and recent/quick capture.
- Add `crates/app/src/ui/icons.rs`, a native painter with rounded 1.75px strokes. Registry glyph keys are mapped to icon names and are never drawn as text. `card_title`, sidebar navigation, the assistant header, top-bar buttons, empty states and compact controls use tinted 24px icon badges.
- Extend `Palette` with semantic amber (timer/goals), indigo (journal/AI), sky (calendar), coral (kitchen/pantry) and rose (wellness) accents. Keep the configured primary accent for CTA, navigation, progress, focus and key status.
- Replace `ProgressBar` on Home with `ui::slim_progress` and `ui::milestone_track`. The milestone track draws a 6px base and one muted/active dot per milestone, so 0/1 has no leading knob.
- Use a 24px dot-grid backdrop with a localized top-left aurora, a 12px card radius, a subtle top-card lift and a 2px teal hero hairline. Accent hover is stronger on cards.
- The AI drawer starts collapsed through the existing `panel_open=false` default. The composer retains chat, voice and credential behavior; the empty state becomes three quick-prompt chips. A saved open state is reset in the real profile only after a config backup, not by changing the existing config schema.

## Consequences

- Home fits its four requested rows on 1080p in the normal data set, and the top of the page is a compact focus strip instead of empty space.
- Icons are consistent across sidebar, cards, assistant and top bar without a new dependency.
- Task overview/today/upcoming widgets remain configured and their handlers remain wired; their compact focus information is rendered in the strip rather than as separate cards.
- Progress bars no longer inherit the default widget knob. The hero card has an additional accent hairline.
- No storage, schema, AI, timer, project, journal, calendar, kitchen, wellness or search handler changed.
