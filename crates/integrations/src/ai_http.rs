//! Explicit, user-triggered AI networking against OpenAI-compatible chat APIs.
//!
//! Credentials come from an [`AiCredentialStore`]. This build ships a
//! keyring-backed store, so a key typed in the desktop UI is never written to
//! configuration, logs or source files. The application constructs this
//! provider only after the user clicks Send.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pcc_core::{PccError, Result};
use serde_json::{Value, json};

use crate::ai::{
    AiCompletionRequest, AiCompletionResponse, AiCredentialStore, AiProvider, AiProviderDescriptor,
    AiProviderKind, AiRole, AiToolCall, CredentialRequirement, provider_not_implemented,
    tool_name_is_valid,
};

/// In-memory credential fallback. Nothing is persisted by this store.
#[derive(Default)]
pub struct SessionCredentialStore {
    credentials: Mutex<HashMap<String, String>>,
}

impl SessionCredentialStore {
    /// Create an empty session store.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, String>>> {
        self.credentials
            .lock()
            .map_err(|_| PccError::integration("The in-memory AI credential store is unavailable."))
    }
}

impl AiCredentialStore for SessionCredentialStore {
    fn get(&self, provider_id: &str) -> Result<Option<String>> {
        Ok(self.lock()?.get(provider_id).cloned())
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<()> {
        let secret = secret.trim();
        if secret.is_empty() {
            return Err(PccError::validation("Enter an API key first."));
        }
        self.lock()?
            .insert(provider_id.to_owned(), secret.to_owned());
        Ok(())
    }

    fn delete(&self, provider_id: &str) -> Result<()> {
        self.lock()?.remove(provider_id);
        Ok(())
    }
}

/// HTTP provider for DeepSeek and OpenAI-compatible chat completions.
pub struct HttpAiProvider {
    kind: AiProviderKind,
    endpoint: String,
    credential_store: Arc<dyn AiCredentialStore>,
}

impl HttpAiProvider {
    /// Create a provider for one explicit request.
    pub fn new(
        kind: AiProviderKind,
        endpoint: impl Into<String>,
        credential_store: Arc<dyn AiCredentialStore>,
    ) -> Result<Self> {
        let endpoint = endpoint.into().trim().to_owned();
        if endpoint.is_empty() {
            return Err(PccError::validation("Configure an AI endpoint first."));
        }
        if !endpoint.starts_with("https://") && !endpoint.starts_with("http://") {
            return Err(PccError::validation(
                "The AI endpoint must be an http:// or https:// URL. API keys belong in the credential field, not the endpoint.",
            ));
        }
        Ok(Self {
            kind,
            endpoint: endpoint.trim_end_matches('/').to_owned(),
            credential_store,
        })
    }
}

impl AiProvider for HttpAiProvider {
    fn descriptor(&self) -> AiProviderDescriptor {
        self.kind.descriptor()
    }

    fn complete(&self, request: &AiCompletionRequest) -> Result<AiCompletionResponse> {
        if self.kind == AiProviderKind::Local {
            return Err(provider_not_implemented(self.kind));
        }
        let credential = self.credential_store.get(self.kind.id())?;
        if credential.is_none()
            && self.kind.descriptor().credential_requirement == CredentialRequirement::Required
        {
            return Err(PccError::integration(
                "Enter an API key before sending a request.",
            ));
        }
        let body = request_body(request)?;
        let body = serde_json::to_string(&body).map_err(|error| {
            PccError::integration(format!("Could not encode the AI request: {error}"))
        })?;
        let url = chat_completions_url(&self.endpoint);
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(60))
            .redirects(0)
            .build();
        let mut call = agent
            .post(&url)
            .set("Accept", "application/json")
            .set("Content-Type", "application/json");
        if let Some(credential) = credential {
            call = call.set("Authorization", &format!("Bearer {credential}"));
        }
        let response = match call.send_string(&body) {
            Ok(response) => response,
            Err(ureq::Error::Status(status, response)) => {
                let detail = response.into_string().unwrap_or_default();
                let detail = provider_error_message(&detail);
                return Err(PccError::integration(if detail.is_empty() {
                    format!("The AI provider returned HTTP {status}.")
                } else {
                    format!("The AI provider returned HTTP {status}: {detail}")
                }));
            }
            Err(error) => {
                return Err(PccError::integration(format!(
                    "The AI request could not be sent: {error}"
                )));
            }
        };
        let response_text = response.into_string().map_err(|error| {
            PccError::integration(format!("Could not read the AI response: {error}"))
        })?;
        let value: Value = serde_json::from_str(&response_text).map_err(|error| {
            PccError::integration(format!("The AI response was not valid JSON: {error}"))
        })?;
        let message = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
            .and_then(|choice| choice.get("message"))
            .ok_or_else(|| PccError::integration("The AI response did not contain a message."))?;
        let content = message
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let mut tool_calls = Vec::new();
        if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
            for call in calls {
                let Some(function) = call.get("function") else {
                    continue;
                };
                let Some(name) = function.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let Some(id) = call.get("id").and_then(Value::as_str) else {
                    continue;
                };
                tool_calls.push(AiToolCall {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    arguments_json: function
                        .get("arguments")
                        .and_then(Value::as_str)
                        .unwrap_or("{}")
                        .to_owned(),
                });
            }
        }
        if content.trim().is_empty() && tool_calls.is_empty() {
            return Err(PccError::integration(
                "The AI provider returned an empty response.",
            ));
        }
        Ok(AiCompletionResponse {
            content,
            tool_calls,
        })
    }
}

fn request_body(request: &AiCompletionRequest) -> Result<Value> {
    for tool in &request.tools {
        if !tool_name_is_valid(tool.name) {
            return Err(PccError::validation(format!(
                "AI tool name '{}' is not provider-compatible; use letters, digits, underscores or hyphens.",
                tool.name
            )));
        }
    }
    for message in &request.messages {
        for call in &message.tool_calls {
            if !tool_name_is_valid(&call.name) {
                return Err(PccError::validation(format!(
                    "AI tool call name '{}' is not provider-compatible.",
                    call.name
                )));
            }
        }
    }
    let messages: Vec<Value> = request
        .messages
        .iter()
        .map(|message| {
            let content = if message.content.is_empty() && !message.tool_calls.is_empty() {
                Value::Null
            } else {
                json!(message.content)
            };
            let mut value = json!({
                "role": role_name(message.role),
                "content": content,
            });
            if let Some(tool_call_id) = &message.tool_call_id {
                value["tool_call_id"] = json!(tool_call_id);
            }
            if !message.tool_calls.is_empty() {
                value["tool_calls"] = Value::Array(
                    message
                        .tool_calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": {
                                    "name": call.name,
                                    "arguments": call.arguments_json,
                                },
                            })
                        })
                        .collect(),
                );
            }
            value
        })
        .collect();
    let mut body = json!({
        "model": request.model,
        "messages": messages,
        "stream": false,
    });
    if let Some(max_tokens) = request.max_output_tokens {
        body["max_tokens"] = json!(max_tokens);
    }
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": serde_json::from_str::<Value>(tool.parameters_json)
                            .unwrap_or_else(|_| json!({"type": "object", "properties": {}})),
                    }
                })
            })
            .collect();
        body["tools"] = Value::Array(tools);
    }
    Ok(body)
}

fn provider_error_message(body: &str) -> String {
    let trimmed = body.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed)
        && let Some(message) = value
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
    {
        return message.trim().chars().take(500).collect();
    }
    trimmed.chars().take(500).collect()
}

fn role_name(role: AiRole) -> &'static str {
    match role {
        AiRole::System => "system",
        AiRole::User => "user",
        AiRole::Assistant => "assistant",
        AiRole::Tool => "tool",
    }
}

/// Build the chat-completions URL from a provider base URL.
pub fn chat_completions_url(endpoint: &str) -> String {
    let endpoint = endpoint.trim_end_matches('/');
    if endpoint.ends_with("/chat/completions") {
        endpoint.to_owned()
    } else {
        format!("{endpoint}/chat/completions")
    }
}

/// Whether a configured endpoint is a safe http(s) URL.
pub fn endpoint_is_http(endpoint: &str) -> bool {
    let endpoint = endpoint.trim();
    endpoint.starts_with("https://") || endpoint.starts_with("http://")
}

/// Construct a provider for one user-triggered request.
pub fn provider(
    kind: AiProviderKind,
    endpoint: &str,
    credential_store: Arc<dyn AiCredentialStore>,
) -> Result<HttpAiProvider> {
    HttpAiProvider::new(kind, endpoint, credential_store)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;
    use crate::ai::{AiCompletionRequest, AiMessage, AiToolAccess, AiToolCall, AiToolDescriptor};

    #[test]
    fn chat_url_is_joined_once() {
        assert_eq!(
            chat_completions_url("https://api.deepseek.com"),
            "https://api.deepseek.com/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://example.test/v1/"),
            "https://example.test/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://example.test/v1/chat/completions"),
            "https://example.test/v1/chat/completions"
        );
    }

    #[test]
    fn session_credentials_are_memory_only_and_deletable() {
        let store = SessionCredentialStore::new();
        assert!(store.get("deepseek").expect("get").is_none());
        store.set("deepseek", "secret").expect("set");
        assert_eq!(
            store.get("deepseek").expect("get").as_deref(),
            Some("secret")
        );
        store.delete("deepseek").expect("delete");
        assert!(store.get("deepseek").expect("get").is_none());
    }

    #[test]
    fn explicit_chat_request_sends_bearer_and_parses_the_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let address = listener.local_addr().expect("server address");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            let mut request_line = String::new();
            reader
                .read_line(&mut request_line)
                .expect("read request line");
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("read header");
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
            reader.read_exact(&mut body).expect("read body");
            let response = r#"{"choices":[{"message":{"role":"assistant","content":"Hello from the local test server."}}]}"#;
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
        let provider = HttpAiProvider::new(
            AiProviderKind::DeepSeek,
            format!("http://{address}/v1"),
            credentials,
        )
        .expect("provider");
        let result = provider
            .complete(&AiCompletionRequest {
                model: "deepseek-chat".to_owned(),
                messages: vec![AiMessage::user("Hello")],
                tools: vec![],
                max_output_tokens: Some(64),
            })
            .expect("completion");
        assert_eq!(result.content, "Hello from the local test server.");
        let (line, headers, body) = server.join().expect("server thread");
        assert_eq!(line.trim(), "POST /v1/chat/completions HTTP/1.1");
        assert!(
            headers
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key")
        );
        assert!(body.contains("\"model\":\"deepseek-chat\""));
        assert!(body.contains("\"role\":\"user\""));
    }

    #[test]
    fn tool_messages_and_schemas_use_openai_wire_shape() {
        let body = request_body(&AiCompletionRequest {
            model: "test-model".to_owned(),
            messages: vec![
                AiMessage::user("Read my tasks"),
                AiMessage::assistant_tool_calls(
                    "",
                    vec![AiToolCall {
                        id: "call-1".to_owned(),
                        name: "tasks_search".to_owned(),
                        arguments_json: r#"{"query":"home"}"#.to_owned(),
                    }],
                ),
                AiMessage::tool("tasks_search", "call-1", r#"{"tasks":[]}"#),
            ],
            tools: vec![AiToolDescriptor {
                name: "tasks_search",
                description: "Search task titles.",
                parameters_json: r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}"#,
                access: AiToolAccess::ReadOnly,
            }],
            max_output_tokens: None,
        })
        .expect("request body");
        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(body["messages"][1]["content"], Value::Null);
        assert_eq!(body["messages"][1]["tool_calls"][0]["id"], "call-1");
        assert_eq!(
            body["messages"][1]["tool_calls"][0]["function"]["name"],
            "tasks_search"
        );
        assert_eq!(body["messages"][2]["role"], "tool");
        assert_eq!(body["messages"][2]["tool_call_id"], "call-1");
        assert_eq!(
            body["tools"][0]["function"]["parameters"]["required"][0],
            "query"
        );
    }

    #[test]
    fn provider_error_json_is_unwrapped_and_invalid_tool_names_are_refused() {
        assert_eq!(
            provider_error_message(
                r#"{"error":{"message":"Invalid tools[0].function.name","type":"invalid_request_error"}}"#
            ),
            "Invalid tools[0].function.name"
        );
        let body = AiCompletionRequest {
            model: "test-model".to_owned(),
            messages: vec![AiMessage::user("Add a task")],
            tools: vec![AiToolDescriptor {
                name: "tasks.create",
                description: "Invalid dotted name.",
                parameters_json: r#"{"type":"object"}"#,
                access: AiToolAccess::RequiresConfirmation,
            }],
            max_output_tokens: None,
        };
        assert!(request_body(&body).is_err());
    }

    #[test]
    fn endpoints_that_look_like_keys_are_refused() {
        assert!(
            HttpAiProvider::new(
                AiProviderKind::DeepSeek,
                "sk-example",
                Arc::new(SessionCredentialStore::new())
            )
            .is_err()
        );
        assert!(endpoint_is_http("https://api.deepseek.com"));
        assert!(!endpoint_is_http("sk-example"));
    }
}
