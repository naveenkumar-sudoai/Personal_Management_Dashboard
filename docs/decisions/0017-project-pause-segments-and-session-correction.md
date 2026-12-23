# ADR 0017 — Project pause/resume as session segments and editable completed sessions

- Status: Accepted
- Date: 2026-12-23

## Context

Project sessions already had one running timer with UTC start/end timestamps. Users need to pause without counting break time and correct mistakes in completed sessions. A pause can span an app restart, and only one timer should be active/paused at a time.

## Decision

- Represent pause/resume as session segments: Pause stops the current session and stores a singleton `project_paused_timers` row (project, pause time, carried note); Resume starts a new session segment.
- Persist the paused state in SQLite so it survives restart.
- Starting any new timer clears the paused row, enforcing one timer state globally.
- Allow correction of completed sessions through a local-time modal; convert to UTC at the boundary. Active sessions cannot be edited until stopped.
- Keep the unique active-session index and add cascade for the paused row.
- Expose Pause/Resume/Discard in the project view and Home active-timer card.

## Alternatives considered

- Pause timestamps inside one session with accumulated active time: more columns and arithmetic, harder to review as segments.
- In-memory pause state: lost on restart.
- Editing raw UTC timestamps: precise but hostile to users in local time.
- Multiple simultaneous paused timers: adds a timer-state list without a clear user need.

## Consequences

- Session history shows pause gaps as separate segments, which is transparent.
- Starting a timer on another project intentionally discards the prior paused state.
- Completed session times can be corrected safely; the note is preserved.
- Timer pause/resume and correction UI still need manual smoke verification in a working desktop session.
