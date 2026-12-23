//! Optional integrations for Personal Command Center.
//!
//! AI and operating-system startup code live here so the application shell and
//! domain modules do not depend on network clients or desktop-specific files.

#![forbid(unsafe_code)]

pub mod ai;
pub mod ai_audio;
mod ai_credentials;
mod ai_http;
pub mod autostart;
pub mod git;
pub mod github_backup;

pub use ai::{
    AiCompletionRequest, AiCompletionResponse, AiCredentialStore, AiMessage, AiProvider,
    AiProviderDescriptor, AiProviderKind, AiRole, AiTool, AiToolAccess, AiToolCall,
    AiToolDescriptor, AiToolResult, CredentialRequirement, descriptors, network_providers_enabled,
    provider_not_implemented, tool_name_is_valid,
};
pub use ai_audio::{deepseek_asr_url, transcribe_deepseek_audio};
pub use ai_credentials::PersistentCredentialStore;
pub use ai_http::{
    HttpAiProvider, SessionCredentialStore, chat_completions_url, endpoint_is_http, provider,
};
pub use autostart::{AUTOSTART_FILE_NAME, AutostartService, AutostartStatus};
pub use git::{GitCommit, GitInspection, inspect};
pub use github_backup::{
    GITHUB_API_BASE, GithubBackupOutcome, GithubBackupRequest, clear_github_backup_token,
    load_github_backup_token, parse_github_repository, store_github_backup_token,
    upload_github_backup, upload_github_backup_to,
};
