# Architectural decision records

These ADRs capture the decisions that would be expensive to rediscover later. ADR style is lightweight: context, decision, consequences and follow-up.

| ADR | Decision |
| --- | --- |
| [0001](0001-native-rust-egui.md) | Native Rust desktop shell with egui/eframe and the glow backend |
| [0002](0002-local-first-sqlite.md) | Local-first SQLite storage with versioned migrations and verified backups |
| [0003](0003-module-registry-and-config.md) | Compile-time module/widget registry plus user-editable TOML preferences |
| [0004](0004-task-aggregate-and-recurrence.md) | Single task entity, atomic aggregate writes and recurrence provenance |
| [0005](0005-background-workers-and-backup.md) | Background workers with `std::thread` + channels; staged backups |
| [0006](0006-ai-boundaries-and-secrets.md) | Optional AI with explicit tools, confirmations and no stored secrets |
| [0007](0007-dependencies.md) | Dependency choices and deliberately avoided libraries |
| [0008](0008-startup-integration.md) | Opt-in, application-owned autostart integration |
| [0009](0009-persistence-boundaries.md) | TOML for app preferences, eframe RON for window/egui state |
| [0010](0010-distribution-and-in-app-updates.md) | User-level tarball installation, explicit first-party GitHub update source and retained-version rollback |
| [0011](0011-personal-life-domain-crate.md) | Personal-life domain modules live in `pcc-life` with independent repository boundaries |
| [0012](0012-explicit-ai-chat-and-session-credentials.md) | Explicit AI chat with session-only credentials; no tools in this build |
| [0013](0013-safe-in-app-backup-restore.md) | Confirmed in-app restore with validation, safety backup and live-connection blocking |
| [0014](0014-configurable-global-shortcuts.md) | Configurable global shortcuts stored as validated text bindings |
| [0015](0015-local-qr-inventory-labels.md) | Offline QR inventory labels derived from item data and exported as SVG |
| [0016](0016-supplement-intake-history.md) | Supplement intake history with one mark per supplement/date |
| [0017](0017-project-pause-segments-and-session-correction.md) | Pause/resume as persisted project-session segments and editable completed sessions |
| [0018](0018-shared-tag-management-and-bulk-tasks.md) | Shared task/journal tag management and explicit bulk task operations |
| [0019](0019-obsidian-journal-write-open.md) | Optional Obsidian journal write/open with non-overwrite and path-safety rules |
| [0020](0020-read-only-ai-application-tools.md) | Explicit AI chat with allow-listed read-only local tools and bounded tool rounds |
| [0021](0021-confirmation-gated-ai-task-writes.md) | Confirmation-gated AI task create/update/complete tools |
| [0022](0022-deepseek-asr-voice-input.md) | Local microphone capture with explicit DeepSeek ASR transcription |
| [0023](0023-os-keyring-credential-persistence.md) | API keys persist in the OS keyring with session fallback |
| [0024](0024-provider-safe-ai-tool-names.md) | Provider-safe underscore tool names and preflight validation |
| [0025](0025-voice-auto-send-after-transcription.md) | Voice transcription auto-sends after Stop & transcribe |
| [0026](0026-command-deck-visual-language.md) | Command-deck visual language, animation rules and no functional changes |
| [0027](0027-bento-home-and-compact-ai-drawer.md) | Bento Home, grouped sidebar and compact AI drawer |
| [0028](0028-native-icons-and-home-layout-correction.md) | Native icons and Home layout correction |
| [0029](0029-full-app-ai-control.md) | Full-app AI control through confirmation-gated app actions |

A decision should be revised by editing the relevant ADR or adding a new superseding record, not by silently changing behavior in code.
| [0030](0030-multi-recipe-reminders-and-export.md) | Multi-recipe meal slots, independent reminders with local notifications, and full local JSON export |
| [0031](0031-local-synthesized-sound-effects.md) | Local synthesized sound effects with a background audio worker and system-player fallbacks |
| [0032](0032-project-completion-wrapups.md) | Frozen project completion wrap-ups with auto-stopped timers and captured stats |
| [0033](0033-scheduled-github-backup.md) | Opt-in scheduled GitHub backup of the full export with OS-keyring token and pcc-backup/ tree |
