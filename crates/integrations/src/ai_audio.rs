//! Explicit DeepSeek speech-to-text requests for the optional voice input.
//!
//! Audio is recorded locally and uploaded only when the user stops a recording
//! and asks for transcription. The session credential store is used; no key is
//! persisted by this module.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pcc_core::{PccError, Result};
use serde_json::Value;

use crate::ai::AiCredentialStore;

/// Build the DeepSeek ASR endpoint for the configured provider endpoint.
pub fn deepseek_asr_url(endpoint: &str) -> String {
    let endpoint = endpoint.trim().trim_end_matches('/');
    if endpoint.ends_with("/v1/tools/asr") {
        return endpoint.to_owned();
    }
    let base = endpoint
        .strip_suffix("/v1/chat/completions")
        .or_else(|| endpoint.strip_suffix("/chat/completions"))
        .unwrap_or(endpoint)
        .trim_end_matches('/');
    if base.ends_with("/v1") {
        format!("{base}/tools/asr")
    } else {
        format!("{base}/v1/tools/asr")
    }
}

/// Transcribe a 16-bit PCM WAV buffer with DeepSeek ASR.
///
/// The code is explicit-request only and never called automatically. The caller
/// is responsible for obtaining the user's microphone permission.
pub fn transcribe_deepseek_audio(
    endpoint: &str,
    credentials: &dyn AiCredentialStore,
    wav: &[u8],
) -> Result<String> {
    if wav.is_empty() {
        return Err(PccError::validation("The voice recording was empty."));
    }
    let credential = credentials.get("deepseek")?.ok_or_else(|| {
        PccError::integration("Enter a DeepSeek session API key before using voice input.")
    })?;
    let boundary = multipart_boundary();
    let body = multipart_body(wav, &boundary);
    let url = deepseek_asr_url(endpoint);
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .redirects(0)
        .build();
    let response = match agent
        .post(&url)
        .set("Accept", "application/json")
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .set("Authorization", &format!("Bearer {credential}"))
        .send_bytes(&body)
    {
        Ok(response) => response,
        Err(ureq::Error::Status(status, response)) => {
            let detail = response.into_string().unwrap_or_default();
            let detail: String = detail.chars().take(500).collect();
            return Err(PccError::integration(if detail.trim().is_empty() {
                format!("DeepSeek ASR returned HTTP {status}.")
            } else {
                format!("DeepSeek ASR returned HTTP {status}: {}", detail.trim())
            }));
        }
        Err(error) => {
            return Err(PccError::integration(format!(
                "The voice transcription request could not be sent: {error}"
            )));
        }
    };
    let text = response.into_string().map_err(|error| {
        PccError::integration(format!("Could not read the ASR response: {error}"))
    })?;
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        PccError::integration(format!("The ASR response was not valid JSON: {error}"))
    })?;
    value
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| PccError::integration("DeepSeek ASR did not return any transcript text."))
}

fn multipart_boundary() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("----pcc-voice-{nanos}")
}

fn multipart_body(wav: &[u8], boundary: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav.len() + 256);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;

    use super::*;
    use crate::ai_http::SessionCredentialStore;

    #[test]
    fn asr_url_is_joined_once() {
        assert_eq!(
            deepseek_asr_url("https://api.deepseek.com"),
            "https://api.deepseek.com/v1/tools/asr"
        );
        assert_eq!(
            deepseek_asr_url("https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1/tools/asr"
        );
        assert_eq!(
            deepseek_asr_url("https://proxy.example/v1/tools/asr"),
            "https://proxy.example/v1/tools/asr"
        );
        assert_eq!(
            deepseek_asr_url("https://api.deepseek.com/chat/completions"),
            "https://api.deepseek.com/v1/tools/asr"
        );
        assert_eq!(
            deepseek_asr_url("https://api.deepseek.com/v1/chat/completions"),
            "https://api.deepseek.com/v1/tools/asr"
        );
    }

    #[test]
    fn transcription_sends_multipart_audio_and_parses_text() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let address = listener.local_addr().expect("server address");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            let mut request_line = String::new();
            reader.read_line(&mut request_line).expect("request line");
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("header");
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                headers.push_str(&line);
            }
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            let mut body = vec![0; content_length];
            reader.read_exact(&mut body).expect("request body");
            let response = r#"{"request_id":"test","text":"open my tasks","duration_ms":1234}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .expect("write response");
            (
                request_line,
                headers,
                String::from_utf8_lossy(&body).into_owned(),
            )
        });

        let credentials = Arc::new(SessionCredentialStore::new());
        credentials
            .set("deepseek", "test-key")
            .expect("session key");
        let wav = b"RIFFtestWAVDATA";
        let text =
            transcribe_deepseek_audio(&format!("http://{address}"), credentials.as_ref(), wav)
                .expect("transcription");
        assert_eq!(text, "open my tasks");
        let (line, headers, body) = server.join().expect("server thread");
        assert_eq!(line.trim(), "POST /v1/tools/asr HTTP/1.1");
        assert!(
            headers
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key")
        );
        assert!(headers.to_ascii_lowercase().contains("multipart/form-data"));
        assert!(body.contains("name=\"file\""));
        assert!(body.contains("voice.wav"));
        assert!(body.contains("RIFFtestWAVDATA"));
    }
}
