# ADR 0022 — Local microphone capture with DeepSeek ASR voice input

- Status: Accepted; the manual-Send-after-transcription decision was superseded by ADR 0025.
- Date: 2026-12-23

## Context

The assistant should accept spoken requests without requiring a keyboard. A native Rust desktop app has no browser speech API, and bundling a local Whisper model would add a large model download, a heavy C++ build and setup work. DeepSeek's API now provides a standalone ASR endpoint, which fits the existing explicit provider and session-key model.

## Decision

- Record locally with `arecord` from `alsa-utils` as 16 kHz mono 16-bit PCM, capped at 120 seconds. The raw temporary file lives under the app data directory and is deleted after transcription.
- Add explicit **Voice** and **Stop & transcribe** controls in the AI panel. Nothing is recorded until Voice is pressed; nothing is uploaded until Stop is pressed.
- Convert the recording to a WAV container in the app and upload it as multipart `file` to DeepSeek's `/v1/tools/asr` endpoint with the saved DeepSeek key. The endpoint is derived from the configured AI endpoint.
- Insert the returned transcript into the chat input, not directly into a sent request. The user can inspect or edit it and then press Send. The normal confirmation rules for write/deletes still apply.
- Keep the ASR request in a background worker with a channel, following the existing AI worker pattern. Voice currently requires the DeepSeek provider; other providers show a clear error.
- Do not store audio, transcripts or keys on disk beyond the temporary raw recording.

## Alternatives considered

- Local Whisper model: better offline privacy, but too large and build-heavy for this pass; the app remains local-first for records and can add a local ASR adapter later.
- Browser speech API: violates the native/no-WebView architecture.
- Auto-send after transcription: rejected because it removes the user's chance to edit and would bypass the explicit Send boundary for provider calls.

## Consequences

- Voice input works with the user's existing DeepSeek key and no additional provider account.
- Audio is uploaded to DeepSeek only as an explicit Stop action. Users who do not want cloud audio should not use the Voice button.
- Voice is Linux-oriented because it depends on `arecord`; a cross-platform capture backend can replace it later.
- Microphone-to-transcript behaviour depends on the provider API and is not exercised by the offline automated tests; the WAV builder and ASR wire protocol are tested.
