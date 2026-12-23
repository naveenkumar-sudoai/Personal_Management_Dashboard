# ADR 0033 — Opt-in scheduled GitHub backup of the full export

- Status: Accepted
- Date: 2026-12-23
- Supersedes the part of ADR 0010/0029 that kept all backups local and manual.

## Context

The user asked for a way to keep an up-to-date copy of everything outside the machine, using their own GitHub repository and a schedule. PCC is local-first and already has a full local JSON export, a complete SQLite backup and an OS-keyring credential pattern for AI keys. The new feature must not put tokens in config, exports, logs or errors, must not overwrite unrelated repository content, and must not block the UI.

## Decision

- Add `[github_backup]` to configuration (schema 7): enabled, repository (`owner/repo` or URL), branch, schedule (`manual/hourly/daily/weekly`), local time, weekday, last success and last commit. No token field.
- Store the GitHub token in the OS keyring with `secret-tool`, separate from AI keys (service `personal-command-center`, purpose `github-backup`). A session-only fallback is allowed when the keyring is unavailable; the UI says which mode is active.
- Use the GitHub Git Data API to replace only a `pcc-backup/` subtree in one commit:
  - `backup.json` — the existing full local export (all records, sanitized settings, attachment manifest);
  - `attachments.tar.gz` — the managed attachments, when any exist;
  - `README.md` — a generated description of the folder.
  The root tree uses `base_tree` so unrelated repository files survive. An empty repository is bootstrapped through the Contents API and then receives the normal commit. The branch is created when absent.
- The backup commits are the history. The working tree always holds the latest snapshot; users can browse older commits on GitHub. The `pcc-backup/` directory is managed and should not be hand-edited.
- A background worker opens its own SQLite connection, builds the export and archive, and uploads; the UI thread never waits on DB, file or network work. The Settings card has "Back up now" and a schedule spinner/status.
- Schedules run only while PCC is open. Hourly is anchored to the last success; daily/weekly use the configured local time/weekday. A failed run retries after a backoff. The app is not a daemon; enabling autostart plus the schedule is the supported way to keep it running across login.
- AI approval is not used for GitHub credentials or repository settings. The assistant can read data that is already part of the export, but the backup settings and token remain manual. A future explicit tool can be added without exposing credentials.
- Restore from GitHub is not automated in this milestone. The backup is an off-site copy of the same export and attachments; local SQLite backup/restore remains the disaster-recovery path.

## Consequences

- Tokens never enter TOML, SQLite, AI prompts, commit messages or the JSON export. Errors are redacted.
- Users need a GitHub repo and a token with Contents read/write (classic `repo` scope or a fine-grained token for that repo).
- The backup contains personal data. The repository must be private unless the user accepts public exposure. The UI states this.
- GitHub rate limits and repository size limits apply. Attachments are included in a compressed archive, not as individual repo files.
- Empty repositories work via a bootstrap README commit; non-empty repositories retain unrelated files. Replacing only `pcc-backup/` removes stale attachment files from the latest tree.
- Commit history grows with every run. Users can prune history or lower the schedule; the app never force-pushes or deletes the repo.
- The schedule is not background/offline delivery. This is documented in the Settings card and docs.

## Alternatives considered

- A single JSON file via Contents API: simpler, but binary attachments would need base64-in-JSON or a second inconsistent commit. The tree API gives one atomic commit and a clean directory.
- Git LFS or a release asset: adds service complexity and repository configuration. Plain Git history is enough for personal data.
- A separate daemon/systemd timer: rejected for this milestone due to install/lifecycle surface; the existing app-open scheduler follows the reminder pattern.
- Storing the token in config: rejected; secrets go to the OS keyring.
- Overwriting the repository root: rejected; preserving unrelated files and managing only `pcc-backup/` is safer.
