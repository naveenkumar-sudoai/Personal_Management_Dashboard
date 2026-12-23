# ADR 0025 — Auto-send the transcript after voice transcription

- Status: Accepted
- Date: 2026-12-23

## Context

Voice input was implemented as a way to avoid typing, but the transcript was only inserted into the chat box and the user still had to press Send. The user explicitly asked for the transcript to be sent automatically after **Stop & transcribe**, while keeping the stop/transcribe control.

## Decision

- After a successful DeepSeek ASR transcription, append the transcript to the chat input and immediately call the normal explicit `send_ai_message` path.
- Keep the **Voice** and **Stop & transcribe** controls. Nothing is recorded until Voice is pressed; nothing is uploaded until Stop is pressed. The auto-send happens only after that explicit stop.
- If the assistant is busy or a write confirmation is pending when the transcript arrives, keep the transcript in the input and tell the user to finish the current turn first.
- Continue to require the normal approval preview before any task write. Auto-sending a voice request does not bypass tool confirmations.
- Update docs and the assistant copy so the behavior is explicit.

## Alternatives considered

- Keep manual Send after transcription: rejected by the user's direct request.
- Auto-send without a Stop action: rejected; would remove the user's control over when audio is uploaded.
- Auto-confirm task writes from voice: rejected; task changes still require **Apply changes**.

## Consequences

- Speaking a request and pressing **Stop & transcribe** now leads directly to an assistant turn.
- The transcript is no longer available for review before sending; the user can edit and retry after seeing the sent message.
- The user's broader AI boundary remains explicit: requests/audio uploads begin only after a user action.
