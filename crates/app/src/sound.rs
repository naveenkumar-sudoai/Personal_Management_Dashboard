//! Short, locally synthesized sound effects.
//!
//! No audio crate or network service is involved: each effect is an additive
//! sine/triangle-style WAV rendered in memory at the configured volume, cached
//! under `<data>/sounds`, and handed to the first available local player
//! (`pw-play`, `paplay`, `aplay`, `ffplay`, `play`, `mpv`). Playback runs on a
//! dedicated worker thread so the egui thread never waits on audio.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;

use crate::app::PccApp;

const SAMPLE_RATE: u32 = 44_100;

/// A short sound for a meaningful app moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundEffect {
    TaskComplete,
    TaskCreated,
    Reminder,
    Success,
    TimerStart,
    TimerPause,
    TimerStop,
    Error,
}

impl SoundEffect {
    /// All effects, in Settings preview order.
    pub(crate) const ALL: [Self; 8] = [
        Self::TaskComplete,
        Self::TaskCreated,
        Self::Reminder,
        Self::Success,
        Self::TimerStart,
        Self::TimerPause,
        Self::TimerStop,
        Self::Error,
    ];

    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::TaskComplete => "task-complete",
            Self::TaskCreated => "task-created",
            Self::Reminder => "reminder",
            Self::Success => "success",
            Self::TimerStart => "timer-start",
            Self::TimerPause => "timer-pause",
            Self::TimerStop => "timer-stop",
            Self::Error => "error",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TaskComplete => "Task complete",
            Self::TaskCreated => "Task / item added",
            Self::Reminder => "Reminder",
            Self::Success => "Success",
            Self::TimerStart => "Timer start",
            Self::TimerPause => "Timer pause",
            Self::TimerStop => "Timer stop",
            Self::Error => "Error",
        }
    }
}

impl PccApp {
    /// Play a sound if the user has effects enabled. Never blocks the UI.
    pub(crate) fn play_sound(&self, effect: SoundEffect) {
        if !self.config.sounds.enabled {
            return;
        }
        self.sounds.play(effect, self.config.sounds.volume);
    }
}

/// Sender side of the audio worker.
pub(crate) struct SoundPlayer {
    sender: Sender<Request>,
}

struct Request {
    effect: SoundEffect,
    volume: u8,
}

impl SoundPlayer {
    /// Start the audio worker. Sounds are rendered and cached lazily.
    pub(crate) fn new(directory: PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel::<Request>();
        let _ = thread::Builder::new()
            .name("pcc-sounds".to_owned())
            .spawn(move || {
                let _ = fs::create_dir_all(&directory);
                for request in receiver {
                    play_request(&directory, request);
                }
            });
        Self { sender }
    }

    pub(crate) fn play(&self, effect: SoundEffect, volume: u8) {
        let volume = volume.min(100);
        if volume == 0 {
            return;
        }
        let _ = self.sender.send(Request { effect, volume });
    }
}

fn play_request(directory: &Path, request: Request) {
    let path = directory.join(format!("{}-{}.wav", request.effect.slug(), request.volume));
    if !path.is_file() {
        let bytes = wav_bytes(request.effect, request.volume);
        let temporary = path.with_extension("wav.tmp");
        if fs::write(&temporary, bytes).is_err() || fs::rename(&temporary, &path).is_err() {
            let _ = fs::remove_file(&temporary);
            return;
        }
    }
    let _ = play_file(&path);
}

/// Try local players in order. Waiting happens on the audio worker, not in the
/// UI. Missing players and a missing audio server are silent failures.
fn play_file(path: &Path) -> bool {
    const PLAYERS: &[(&str, &[&str])] = &[
        ("pw-play", &[]),
        ("paplay", &[]),
        ("aplay", &["-q"]),
        ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
        ("play", &["-q"]),
        ("mpv", &["--no-video", "--really-quiet"]),
    ];
    for (program, arguments) in PLAYERS {
        let Ok(status) = Command::new(program)
            .args(*arguments)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        else {
            continue;
        };
        if status.success() {
            return true;
        }
    }
    false
}

/// Volume-independent PCM samples for one effect. The gain is applied here so
/// the cached file matches the configured volume.
fn synthesize(effect: SoundEffect, volume: u8) -> Vec<i16> {
    let notes = effect.notes();
    let duration = notes
        .iter()
        .map(|note| note.start + note.duration)
        .fold(0.0_f32, f32::max);
    let tail = 0.24_f32;
    let mut buffer = vec![0.0_f32; ((duration + tail) * SAMPLE_RATE as f32) as usize];
    for note in notes {
        let start = (note.start * SAMPLE_RATE as f32) as usize;
        let length = (note.duration * SAMPLE_RATE as f32) as usize;
        for index in 0..length.min(buffer.len().saturating_sub(start)) {
            let time = index as f32 / SAMPLE_RATE as f32;
            let envelope = envelope(time, note.duration, note.timbre);
            let value = timbre(note.timbre, note.frequency, time) * envelope;
            if let Some(sample) = buffer.get_mut(start + index) {
                *sample += value * note.amplitude;
            }
        }
    }
    // A quiet two-tap room tail makes the chimes feel finished rather than
    // abruptly truncated.
    let dry = buffer.clone();
    let delay = (0.105 * SAMPLE_RATE as f32) as usize;
    for index in delay..buffer.len() {
        let echo = if index >= delay * 2 {
            dry[index - delay] * 0.20 + dry[index - delay * 2] * 0.07
        } else {
            dry[index - delay] * 0.20
        };
        buffer[index] += echo;
    }
    let gain = (volume.min(100) as f32 / 100.0) * 1.15;
    let fade = (0.02 * SAMPLE_RATE as f32) as usize;
    let total = buffer.len();
    buffer
        .into_iter()
        .enumerate()
        .map(|(index, sample)| {
            let fade_out = if index + fade >= total {
                ((total - index) as f32 / fade as f32).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let value = (sample * gain).tanh() * 0.92 * fade_out;
            (value.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
        })
        .collect()
}

fn envelope(time: f32, duration: f32, timbre: Timbre) -> f32 {
    let attack: f32 = match timbre {
        Timbre::Bell => 0.006,
        Timbre::Low => 0.018,
        _ => 0.004,
    };
    let attack = attack.min(duration * 0.35);
    let release = 0.035_f32.min(duration * 0.35);
    let attack_gain = (time / attack.max(0.0001)).clamp(0.0, 1.0);
    let release_gain = ((duration - time) / release.max(0.0001)).clamp(0.0, 1.0);
    let decay = match timbre {
        Timbre::Bell => 3.3,
        Timbre::Pluck => 5.8,
        Timbre::Low => 5.2,
        Timbre::Glass => 4.5,
    };
    attack_gain * release_gain * (-decay * time / duration.max(0.001)).exp()
}

#[derive(Clone, Copy)]
enum Timbre {
    Glass,
    Bell,
    Pluck,
    Low,
}

fn timbre(timbre: Timbre, frequency: f32, time: f32) -> f32 {
    let (partials, decay): (&[(f32, f32)], f32) = match timbre {
        Timbre::Glass => (&[(1.0, 1.0), (2.0, 0.22), (3.0, 0.08)], 1.4),
        Timbre::Bell => (
            &[
                (1.0, 1.0),
                (2.0, 0.42),
                (3.01, 0.24),
                (4.2, 0.11),
                (5.4, 0.05),
            ],
            1.8,
        ),
        Timbre::Pluck => (&[(1.0, 1.0), (2.0, 0.32), (3.0, 0.14), (4.0, 0.06)], 2.4),
        Timbre::Low => (&[(1.0, 1.0), (2.0, 0.10)], 1.2),
    };
    let mut value = 0.0;
    for (ratio, weight) in partials {
        let partial_decay = (-decay * (ratio - 1.0) * time).exp();
        value += (std::f32::consts::TAU * frequency * ratio * time).sin() * weight * partial_decay;
    }
    value * 0.72
}

struct Note {
    frequency: f32,
    start: f32,
    duration: f32,
    amplitude: f32,
    timbre: Timbre,
}

const E5: f32 = 659.25;
const G5: f32 = 783.99;
const C6: f32 = 1046.50;
const D6: f32 = 1174.66;
const E6: f32 = 1318.51;
const C5: f32 = 523.25;
const D5: f32 = 587.33;
const G4: f32 = 392.00;
const B4: f32 = 493.88;
const B5: f32 = 987.77;
const A3: f32 = 220.00;
const B_FLAT3: f32 = 233.08;

impl SoundEffect {
    fn notes(self) -> Vec<Note> {
        let note = |frequency, start, duration, amplitude, timbre| Note {
            frequency,
            start,
            duration,
            amplitude,
            timbre,
        };
        match self {
            Self::TaskComplete => vec![
                note(C5, 0.00, 0.38, 0.10, Timbre::Pluck),
                note(E5, 0.00, 0.28, 0.25, Timbre::Glass),
                note(G5, 0.085, 0.30, 0.25, Timbre::Glass),
                note(C6, 0.170, 0.40, 0.27, Timbre::Glass),
                note(E6, 0.265, 0.36, 0.10, Timbre::Glass),
            ],
            Self::TaskCreated => vec![
                note(G5, 0.00, 0.14, 0.24, Timbre::Pluck),
                note(D6, 0.060, 0.18, 0.17, Timbre::Pluck),
            ],
            Self::Reminder => vec![
                note(B4, 0.00, 0.62, 0.07, Timbre::Low),
                note(E5, 0.00, 0.72, 0.27, Timbre::Bell),
                note(B5, 0.00, 0.72, 0.18, Timbre::Bell),
                note(E6, 0.030, 0.68, 0.11, Timbre::Bell),
            ],
            Self::Success => vec![
                note(C5, 0.00, 0.28, 0.19, Timbre::Pluck),
                note(E5, 0.070, 0.28, 0.21, Timbre::Glass),
                note(G5, 0.140, 0.32, 0.23, Timbre::Glass),
                note(C6, 0.210, 0.40, 0.25, Timbre::Glass),
                note(E6, 0.300, 0.40, 0.12, Timbre::Glass),
            ],
            Self::TimerStart => vec![
                note(C5, 0.00, 0.20, 0.22, Timbre::Pluck),
                note(G5, 0.080, 0.28, 0.23, Timbre::Glass),
            ],
            Self::TimerPause => vec![
                note(E5, 0.00, 0.16, 0.20, Timbre::Glass),
                note(C5, 0.070, 0.22, 0.18, Timbre::Glass),
            ],
            Self::TimerStop => vec![
                note(G5, 0.00, 0.22, 0.22, Timbre::Glass),
                note(D5, 0.080, 0.28, 0.20, Timbre::Glass),
                note(G4, 0.180, 0.36, 0.13, Timbre::Low),
            ],
            Self::Error => vec![
                note(A3, 0.00, 0.25, 0.24, Timbre::Low),
                note(B_FLAT3, 0.140, 0.32, 0.22, Timbre::Low),
            ],
        }
    }
}

/// A complete mono 16-bit PCM WAV for the effect.
fn wav_bytes(effect: SoundEffect, volume: u8) -> Vec<u8> {
    let samples = synthesize(effect, volume);
    let data_bytes = samples.len() * 2;
    let mut bytes = Vec::with_capacity(44 + data_bytes);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_renders_a_non_silent_pcm_wav() {
        for effect in SoundEffect::ALL {
            let bytes = wav_bytes(effect, 60);
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WAVE");
            assert_eq!(bytes.len() % 2, 0);
            assert!(bytes.len() > 44, "{effect:?} should contain samples");
            let samples: Vec<i16> = bytes[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| i16::from_le_bytes(*pair))
                .collect();
            assert!(samples.iter().any(|sample| *sample != 0), "{effect:?}");
            let peak = samples
                .iter()
                .map(|sample| (*sample as i32).abs())
                .max()
                .unwrap_or(0);
            assert!(peak > 1000, "{effect:?} is too quiet");
            assert!(peak <= i16::MAX as i32);
        }
    }

    #[test]
    fn zero_volume_is_silent_and_effects_have_unique_names() {
        let silent = synthesize(SoundEffect::Success, 0);
        assert!(silent.iter().all(|sample| *sample == 0));
        let mut slugs: Vec<_> = SoundEffect::ALL
            .iter()
            .map(|effect| effect.slug())
            .collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), SoundEffect::ALL.len());
    }
}
