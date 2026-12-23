//! Explicit microphone recording and DeepSeek ASR transcription.

use std::fs;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::Context;
use pcc_integrations::{AiProviderKind, endpoint_is_http, transcribe_deepseek_audio};

use crate::app::PccApp;
use crate::state::{ToastKind, VoiceJob, VoiceRecorder};

const SAMPLE_RATE: u32 = 16_000;
const MAX_RECORD_SECONDS: u32 = 120;

impl PccApp {
    pub(crate) fn start_voice_recording(&mut self) {
        if self.voice.recorder.is_some() {
            return;
        }
        if self.voice.job.is_some() {
            self.toast(ToastKind::Info, "A transcription is already running.");
            return;
        }
        if self.ai_chat.busy || !self.ai_chat.pending_writes.is_empty() {
            self.toast(
                ToastKind::Info,
                "Finish the current assistant turn before recording.",
            );
            return;
        }
        let Some(provider) = AiProviderKind::from_id(&self.config.ai.provider) else {
            self.voice.error = Some("Choose a known AI provider in AI settings.".to_owned());
            return;
        };
        if provider != AiProviderKind::DeepSeek {
            self.voice.error = Some(
                "Voice input currently uses DeepSeek ASR. Set the AI provider to DeepSeek first."
                    .to_owned(),
            );
            return;
        }
        if !endpoint_is_http(&self.config.ai.endpoint) {
            self.voice.error =
                Some("Set a valid DeepSeek endpoint before using voice input.".to_owned());
            return;
        }
        if !self.ai_key_loaded() {
            self.voice.error =
                Some("Enter a DeepSeek API key before using voice input.".to_owned());
            return;
        }
        let directory = self.paths.data_dir().join("voice");
        if let Err(error) = fs::create_dir_all(&directory) {
            self.voice.error = Some(format!("Create voice directory: {error}"));
            return;
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let raw_path = directory.join(format!("voice-{}-{stamp}.raw", std::process::id()));
        let child = match Command::new("arecord")
            .args([
                "-q",
                "-f",
                "S16_LE",
                "-r",
                &SAMPLE_RATE.to_string(),
                "-c",
                "1",
                "-t",
                "raw",
                "-d",
                &MAX_RECORD_SECONDS.to_string(),
                raw_path.to_string_lossy().as_ref(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                self.voice.error = Some(format!(
                    "Could not start arecord (install alsa-utils or check the microphone): {error}"
                ));
                return;
            }
        };
        self.voice.error = None;
        self.voice.recorder = Some(VoiceRecorder {
            child,
            raw_path,
            started: Instant::now(),
        });
    }

    pub(crate) fn stop_voice_recording(&mut self, ctx: &Context) {
        let Some(recorder) = self.voice.recorder.take() else {
            return;
        };
        let mut child = recorder.child;
        let _ = child.kill();
        let _ = child.wait();
        let raw = fs::read(&recorder.raw_path);
        let _ = fs::remove_file(&recorder.raw_path);
        let raw = match raw {
            Ok(raw) => raw,
            Err(error) => {
                self.voice.error = Some(format!("Could not read the recording: {error}"));
                return;
            }
        };
        if raw.len() < 3_200 {
            self.voice.error = Some("The recording was too short. Try again.".to_owned());
            return;
        }
        let wav = wav_from_pcm16(&raw, SAMPLE_RATE);
        let endpoint = self.config.ai.endpoint.clone();
        let credentials = std::sync::Arc::clone(&self.ai_credentials);
        let (sender, receiver) = mpsc::channel();
        let handle = thread::spawn(move || {
            let result = transcribe_deepseek_audio(&endpoint, credentials.as_ref(), &wav)
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.voice.job = Some(VoiceJob {
            receiver,
            handle: Some(handle),
        });
        self.voice.error = None;
        ctx.request_repaint();
    }

    pub(crate) fn poll_voice_job(&mut self, ctx: &Context) {
        let result = match self.voice.job.as_ref().map(|job| job.receiver.try_recv()) {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => Some(Err(
                "The voice transcription worker stopped unexpectedly.".to_owned(),
            )),
            _ => None,
        };
        if let Some(result) = result {
            if let Some(job) = self.voice.job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            match result {
                Ok(transcript) => {
                    if !self.ai_chat.input.trim().is_empty() {
                        self.ai_chat.input.push(' ');
                    }
                    self.ai_chat.input.push_str(&transcript);
                    self.ai_chat.error = None;
                    self.voice.error = None;
                    if self.ai_chat.busy || !self.ai_chat.pending_writes.is_empty() {
                        self.toast(
                            ToastKind::Info,
                            "Voice transcribed. Finish the current turn, then press Send.",
                        );
                    } else {
                        self.toast(ToastKind::Success, "Voice transcribed. Sending…");
                        self.send_ai_message(ctx);
                    }
                }
                Err(error) => self.voice.error = Some(error),
            }
        } else if self.voice.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    pub(crate) fn recording_elapsed(&self) -> Option<Duration> {
        self.voice
            .recorder
            .as_ref()
            .map(|recorder| recorder.started.elapsed())
    }
}

fn wav_from_pcm16(raw: &[u8], sample_rate: u32) -> Vec<u8> {
    let even_len = raw.len() - (raw.len() % 2);
    let data = &raw[..even_len];
    let data_len = data.len() as u32;
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(data);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm16_is_wrapped_as_mono_wav() {
        let wav = wav_from_pcm16(&[1, 2, 3, 4], 16_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 4);
        assert_eq!(&wav[44..], &[1, 2, 3, 4]);
    }

    #[test]
    fn odd_pcm_payload_is_truncated_to_whole_samples() {
        let wav = wav_from_pcm16(&[1, 2, 3], 8_000);
        assert_eq!(&wav[44..], &[1, 2]);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 2);
    }
}
