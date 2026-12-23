# ADR 0027 — Bento Home, grouped sidebar and compact AI drawer

- Status: Accepted
- Date: 2026-12-23

## Context

The Home screen used a uniform two-column card grid with long explanatory empty states, and the assistant panel showed provider, model, credential and storage explanations inline. The user asked for a crafted dark product with stronger hierarchy, a bento Home, a cleaner AI drawer, muted card actions and no loss of existing data bindings or handlers.

## Decision

- Reorganize Home into presentation sections over the existing widget IDs and handlers:
  - a large Active Projects hero with timer/journal stacked beside it;
  - a compact Goal progress / Upcoming events row;
  - a task focus area for Task overview, Today's tasks and Upcoming tasks;
  - a dense four-tile Wellness / Wellness rhythm / Meal plan / Pantry row;
  - a bottom Quick capture + Recent activity strip.
- Keep all widget enable/disable settings and handlers. Size and order continue to apply where the bento sections allow it; the hero and bottom pair are deliberately fixed to preserve the requested hierarchy.
- Replace long empty-state sentences with a muted status plus a compact action chip. Use the existing editor/navigation handlers for those chips.
- Make card titles and action chips navigation targets. Add full-card clicks only where every inner action already has the same destination. Cards get a subtle animated accent border on hover.
- Mute card action text and reserve the primary accent for the primary CTA, active navigation, progress bars, timer pulse, key status dots and small focus states.
- Collapse AI provider/model/key controls into a gear popover. The drawer header keeps a compact provider/key status badge. The composer is one rounded surface with inline Send and Voice icon buttons and a small keyboard hint.
- Group the sidebar into Daily, Life and System sections while preserving the configured module order. Remove the AI status dot and reduce the active nav treatment to a soft tint plus left rail.
- Keep all storage, AI, timer, calendar, journal, kitchen, wellness, project, search, shortcut and editor behavior unchanged. No new dependencies, services or data fields are introduced.

## Alternatives considered

- A new UI framework or design system dependency: rejected; the native egui styling and local primitives are sufficient and keep the binary small.
- A free-form nested widget grid: would require changing the widget model and would make the requested hierarchy hard to guarantee.
- Keeping the uniform two-column grid: rejected by the user's visual direction.
- Removing provider/model actions: rejected; they are all still available in the gear popover and the full Settings page.

## Consequences

- Home is visually calmer and more scannable, with fewer words and stronger emphasis.
- Existing widget data, click handlers and editor entry points remain wired; navigation cards have additional click targets.
- The Home section order is fixed for the bento composition, while widget visibility and within-section order/size remain configurable.
- The AI panel keeps all chat, voice, tool-call and credential behavior but is visually reduced to a drawer with a popover and inline composer.
