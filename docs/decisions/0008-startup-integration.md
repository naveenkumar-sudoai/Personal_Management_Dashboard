# ADR 0008 — Opt-in, application-owned autostart integration

- Status: Accepted
- Date: 2026-12-23

## Context

The primary desktop is Fedora/GNOME with future Hyprland compatibility. Users should be able to start the application automatically without the installer or app touching unrelated startup entries. Desktop startup is a sensitive boundary.

## Decision

- Default `startup.launch_at_login = false`.
- Enabling is an explicit Settings toggle.
- Only manage `$XDG_CONFIG_HOME/autostart/personal-command-center.desktop`.
- Write an XDG desktop entry with a managed marker.
- Refuse to overwrite or delete a file at that path that lacks our marker.
- Use atomic temp-write/rename and reasonable Unix permissions.
- For Hyprland, show a copyable `exec-once = "..."` snippet; never edit Hyprland configuration.
- The application remains manually launchable regardless of the setting.

## Alternatives considered

- Adding the binary to `~/.config/autostart` unconditionally: violates explicit opt-in and may be surprising.
- Editing shell/GNOME/Hyprland dotfiles: out of scope and risky.
- A system service or sudo installation: forbidden and unnecessary.
- Auto-enabling at first launch: rejected; startup is opt-in.

## Consequences

- The app can manage its own startup behavior and clearly show when an unmanaged collision exists.
- An unmanaged file at the same filename is protected.
- GNOME/XDG-compatible desktops read the file directly; Hyprland users copy the snippet themselves.
- Tests use an injected temp directory; development never modifies the user's real autostart folder.
