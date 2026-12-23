//! Provider-independent AI interfaces.
//!
//! **Status:** contracts, explicit provider networking and read-only application
//! tool calls are implemented. Write/destructive tools and OS keyring support
//! remain future work.
//!
//! Future AI implementations must:
//! - read and write only through application services, never the database;
//! - route reads through explicit tool calls;
//! - require user confirmation for writes and explicit confirmation for deletes;
//! - send the minimum context necessary to the selected provider;
//! - keep credentials out of TOML, logs, errors and source code.

use pcc_core::{PccError, Result};

/// AI provider kinds supported by the architecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiProviderKind {
    /// DeepSeek's hosted API.
    DeepSeek,
    /// Any OpenAI-compatible chat-completions endpoint.
    OpenAiCompatible,
    /// A future local model server.
    Local,
}

/// How a provider expects credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRequirement {
    /// A credential is required for requests.
    Required,
    /// The endpoint may accept a credential or run without one.
    Optional,
    /// The provider is local and does not use a credential.
    None,
}

/// Provider metadata. It contains no credentials.
#[derive(Clone, Copy, Debug)]
pub struct AiProviderDescriptor {
    /// Stable id that may be stored in configuration.
    pub id: &'static str,
    /// Display name.
    pub display_name: &'static str,
    /// One-sentence description.
    pub description: &'static str,
    /// Suggested endpoint, if the provider has one.
    pub default_endpoint: Option<&'static str>,
    /// Suggested model id, if the provider has one.
    pub default_model: Option<&'static str>,
    /// Credential expectations.
    pub credential_requirement: CredentialRequirement,
    /// Whether requests go to a local process rather than a remote service.
    pub local: bool,
}

impl AiProviderKind {
    /// All provider kinds.
    pub const ALL: [Self; 3] = [Self::DeepSeek, Self::OpenAiCompatible, Self::Local];

    /// Stable id used in configuration.
    pub fn id(self) -> &'static str {
        match self {
            Self::DeepSeek => "deepseek",
            Self::OpenAiCompatible => "openai_compatible",
            Self::Local => "local",
        }
    }

    /// Human-readable metadata.
    pub fn descriptor(self) -> AiProviderDescriptor {
        match self {
            Self::DeepSeek => AiProviderDescriptor {
                id: "deepseek",
                display_name: "DeepSeek",
                description: "Hosted DeepSeek chat models using their OpenAI-style API.",
                default_endpoint: Some("https://api.deepseek.com"),
                default_model: Some("deepseek-chat"),
                credential_requirement: CredentialRequirement::Required,
                local: false,
            },
            Self::OpenAiCompatible => AiProviderDescriptor {
                id: "openai_compatible",
                display_name: "OpenAI-compatible endpoint",
                description: "A user-configured endpoint implementing the chat-completions API.",
                default_endpoint: None,
                default_model: None,
                credential_requirement: CredentialRequirement::Optional,
                local: false,
            },
            Self::Local => AiProviderDescriptor {
                id: "local",
                display_name: "Local model",
                description: "A future local model server; no data leaves this machine.",
                default_endpoint: None,
                default_model: None,
                credential_requirement: CredentialRequirement::None,
                local: true,
            },
        }
    }

    /// Resolve a stored provider id.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// Role in an AI conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiRole {
    /// System instructions.
    System,
    /// User input.
    User,
    /// Assistant output.
    Assistant,
    /// A local read-only tool result.
    Tool,
}

/// One message passed to a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiMessage {
    /// Speaker role.
    pub role: AiRole,
    /// Message text or tool-result JSON.
    pub content: String,
    /// Tool call id for a `Tool` message.
    pub tool_call_id: Option<String>,
    /// Tool name for a `Tool` message (used for display).
    pub name: Option<String>,
    /// Tool calls requested by an assistant message.
    pub tool_calls: Vec<AiToolCall>,
}

impl AiMessage {
    /// Build a system instruction message.
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::System,
            content: content.into(),
            tool_call_id: None,
            name: None,
            tool_calls: Vec::new(),
        }
    }

    /// Build a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::User,
            content: content.into(),
            tool_call_id: None,
            name: None,
            tool_calls: Vec::new(),
        }
    }

    /// Build an assistant text message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::Assistant,
            content: content.into(),
            tool_call_id: None,
            name: None,
            tool_calls: Vec::new(),
        }
    }

    /// Build an assistant message containing requested tool calls.
    pub fn assistant_tool_calls(content: impl Into<String>, tool_calls: Vec<AiToolCall>) -> Self {
        Self {
            role: AiRole::Assistant,
            content: content.into(),
            tool_call_id: None,
            name: None,
            tool_calls,
        }
    }

    /// Build a read-only tool result message.
    pub fn tool(
        name: impl Into<String>,
        tool_call_id: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            role: AiRole::Tool,
            content: content.into(),
            tool_call_id: Some(tool_call_id.into()),
            name: Some(name.into()),
            tool_calls: Vec::new(),
        }
    }
}

/// A provider-independent completion request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiCompletionRequest {
    /// Model selected by the user.
    pub model: String,
    /// Conversation context.
    pub messages: Vec<AiMessage>,
    /// Application tools currently exposed to the model.
    pub tools: Vec<AiToolDescriptor>,
    /// Optional maximum output tokens for the provider.
    pub max_output_tokens: Option<u32>,
}

/// A tool call requested by a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiToolCall {
    /// Provider-assigned call id used when returning the result.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// JSON-encoded arguments. The application validates this against the tool's
    /// own schema before invoking it.
    pub arguments_json: String,
}

/// A provider-independent completion response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiCompletionResponse {
    /// Assistant text, which may be empty when tool calls are returned.
    pub content: String,
    /// Requested application tool calls.
    pub tool_calls: Vec<AiToolCall>,
}

/// Contract implemented by future AI providers.
///
/// Implementations should be constructed with an already-resolved credential
/// store, so secrets do not need to be passed through request structs or logs.
pub trait AiProvider: Send + Sync {
    /// Provider metadata.
    fn descriptor(&self) -> AiProviderDescriptor;

    /// Perform one explicit user-initiated completion request.
    ///
    /// Implementations must not be called automatically in the background.
    fn complete(&self, request: &AiCompletionRequest) -> Result<AiCompletionResponse>;
}

/// Credential storage abstraction.
///
/// The desktop implementation will use the OS credential manager (`keyring`)
/// where supported. If secure storage is unavailable, the UI must offer a
/// keyring-backed credential instead of writing plaintext secrets anywhere.
pub trait AiCredentialStore: Send + Sync {
    /// Fetch a provider credential.
    fn get(&self, provider_id: &str) -> Result<Option<String>>;
    /// Store a provider credential.
    fn set(&self, provider_id: &str, secret: &str) -> Result<()>;
    /// Delete a provider credential.
    fn delete(&self, provider_id: &str) -> Result<()>;
}

/// Read/write classification for an application tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiToolAccess {
    /// Read-only. May run only after the user has permitted the operation.
    ReadOnly,
    /// Creates or edits records. Must be confirmed before execution.
    RequiresConfirmation,
    /// Deletes user data. Must be explicitly confirmed, with a clear preview.
    Destructive,
}

/// Metadata for one application tool exposed to an AI model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiToolDescriptor {
    /// Stable tool name, for example `tasks.search`.
    pub name: &'static str,
    /// Description shown to the model.
    pub description: &'static str,
    /// JSON Schema object describing accepted arguments.
    pub parameters_json: &'static str,
    /// Safety classification.
    pub access: AiToolAccess,
}

/// Result returned to the model by an application tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiToolResult {
    /// JSON-encoded result. Never include data the user did not ask the
    /// assistant to inspect.
    pub content_json: String,
}

/// Application-level tool contract.
///
/// Implementations live in the application/integration layer and call public
/// services with validation, not SQLite. Implementations must enforce their own
/// access rules again even if the UI already confirmed the action.
pub trait AiTool: Send + Sync {
    /// Tool metadata.
    fn descriptor(&self) -> AiToolDescriptor;
    /// Execute a validated tool call.
    fn invoke(&self, call: &AiToolCall) -> Result<AiToolResult>;
}

/// Provider registry for settings and future adapters.
pub fn descriptors() -> Vec<AiProviderDescriptor> {
    AiProviderKind::ALL
        .into_iter()
        .map(AiProviderKind::descriptor)
        .collect()
}

/// Check the provider constraint on function names: 1–64 ASCII letters,
/// digits, underscores or hyphens. Dots are rejected by DeepSeek and other
/// OpenAI-compatible APIs.
pub fn tool_name_is_valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// Networked AI providers are implemented for explicit, user-triggered requests.
///
/// Application tools are read-only and explicitly invoked from a user Send.
pub fn network_providers_enabled() -> bool {
    true
}

/// Construct a not-enabled error for callers that accidentally attempt a request
/// before Phase 6.
pub fn provider_not_implemented(kind: AiProviderKind) -> PccError {
    PccError::integration(format!(
        "The {} AI provider is configured for a future phase; no network request was made.",
        kind.descriptor().display_name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_tool_names_exclude_dots_and_respect_the_length_limit() {
        assert!(tool_name_is_valid("tasks_search"));
        assert!(tool_name_is_valid("calendar-upcoming-2"));
        assert!(!tool_name_is_valid("tasks.search"));
        assert!(!tool_name_is_valid(""));
        assert!(!tool_name_is_valid(&"a".repeat(65)));
    }

    #[test]
    fn provider_ids_are_unique_and_resolvable() {
        let mut ids: Vec<&str> = AiProviderKind::ALL.iter().map(|kind| kind.id()).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count);
        assert_eq!(
            AiProviderKind::from_id("deepseek"),
            Some(AiProviderKind::DeepSeek)
        );
        assert!(AiProviderKind::from_id("missing").is_none());
    }

    #[test]
    fn local_provider_requires_no_credential() {
        assert_eq!(
            AiProviderKind::Local.descriptor().credential_requirement,
            CredentialRequirement::None
        );
        assert!(AiProviderKind::Local.descriptor().local);
    }

    #[test]
    fn network_providers_are_available_for_explicit_requests() {
        assert!(network_providers_enabled());
        let error = provider_not_implemented(AiProviderKind::Local);
        assert!(error.to_string().contains("no network request was made"));
    }
}
