//! Explicit AI chat requests, session-only credentials and background results.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use eframe::egui::Context;
use pcc_integrations::{
    AiCompletionRequest, AiCredentialStore, AiMessage, AiProvider, AiProviderKind, AiRole,
    HttpAiProvider, endpoint_is_http,
};

use crate::app::PccApp;
use crate::state::{AiJob, ToastKind};

impl PccApp {
    pub(crate) fn ai_key_loaded(&self) -> bool {
        let provider = self.config.ai.provider.clone();
        self.ai_credentials.get(&provider).ok().flatten().is_some()
    }

    pub(crate) fn store_ai_key(&mut self) {
        let provider = self.config.ai.provider.clone();
        let key = self.ai_chat.key_input.trim().to_owned();
        match self.ai_credentials.set(&provider, &key) {
            Ok(()) => {
                self.ai_chat.key_input.clear();
                self.ai_chat.error = None;
                self.toast(
                    ToastKind::Success,
                    "API key loaded for this session. It is not written to disk.",
                );
            }
            Err(error) => self.ai_chat.error = Some(error.to_string()),
        }
    }

    pub(crate) fn forget_ai_key(&mut self) {
        let provider = self.config.ai.provider.clone();
        match self.ai_credentials.delete(&provider) {
            Ok(()) => {
                self.ai_chat.key_input.clear();
                self.ai_chat.error = None;
                self.toast(ToastKind::Info, "Session API key forgotten.");
            }
            Err(error) => self.ai_chat.error = Some(error.to_string()),
        }
    }

    pub(crate) fn move_endpoint_secret_to_session(&mut self) {
        let provider_id = self.config.ai.provider.clone();
        let Some(provider) = AiProviderKind::from_id(&provider_id) else {
            self.ai_chat.error = Some("Choose a known AI provider first.".to_owned());
            return;
        };
        let endpoint = self.config.ai.endpoint.trim().to_owned();
        if endpoint.is_empty() || endpoint_is_http(&endpoint) {
            return;
        }
        if let Err(error) = self.ai_credentials.set(&provider_id, &endpoint) {
            self.ai_chat.error = Some(error.to_string());
            return;
        }
        self.config.ai.endpoint = provider
            .descriptor()
            .default_endpoint
            .unwrap_or("")
            .to_owned();
        self.ai_chat.error = None;
        self.mark_config_dirty();
        self.toast(
            ToastKind::Success,
            "Moved the value to session credentials and reset the endpoint to its provider default.",
        );
    }

    pub(crate) fn send_ai_message(&mut self, ctx: &Context) {
        if self.ai_chat.busy {
            return;
        }
        let input = self.ai_chat.input.trim().to_owned();
        if input.is_empty() {
            return;
        }
        let Some(provider) = AiProviderKind::from_id(&self.config.ai.provider) else {
            self.ai_chat.error = Some("Choose a known AI provider in AI settings.".to_owned());
            return;
        };
        if provider == AiProviderKind::Local {
            self.ai_chat.error = Some(
                "The local model adapter is not implemented yet. Choose DeepSeek or an OpenAI-compatible endpoint."
                    .to_owned(),
            );
            return;
        }
        if !endpoint_is_http(&self.config.ai.endpoint) {
            self.ai_chat.error = Some(
                "The AI endpoint must be an http:// or https:// URL. If an API key is in that field, move it in AI settings to session credentials."
                    .to_owned(),
            );
            return;
        }
        if self.config.ai.model.trim().is_empty() {
            self.ai_chat.error = Some("Set an AI model in AI settings first.".to_owned());
            return;
        }
        if provider.descriptor().credential_requirement
            == pcc_integrations::CredentialRequirement::Required
            && !self.ai_key_loaded()
        {
            self.ai_chat.error =
                Some("Enter a session API key before sending to this provider.".to_owned());
            return;
        }
        let context = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
        let mut messages = Vec::new();
        messages.push(AiMessage {
            role: AiRole::System,
            content: format!(
                "You are the optional assistant inside Personal Command Center, a local-first desktop application. The current screen is {context}. \
                 This build has no application tools: you cannot inspect, edit or delete the user's tasks, goals, calendar, journal, projects, kitchen, inventory or other records. \
                 Never claim to have read or changed local data. The user explicitly sent this message; do not imply background monitoring. Answer concisely and honestly."
            ),
        });
        let recent_start = self.ai_chat.messages.len().saturating_sub(20);
        messages.extend(self.ai_chat.messages[recent_start..].iter().cloned());
        messages.push(AiMessage {
            role: AiRole::User,
            content: input.clone(),
        });
        let request = AiCompletionRequest {
            model: self.config.ai.model.clone(),
            messages,
            tools: Vec::new(),
            max_output_tokens: None,
        };
        let endpoint = self.config.ai.endpoint.clone();
        let credentials = std::sync::Arc::clone(&self.ai_credentials);
        self.ai_chat.messages.push(AiMessage {
            role: AiRole::User,
            content: input,
        });
        self.ai_chat.input.clear();
        self.ai_chat.error = None;
        self.ai_chat.busy = true;
        let (sender, receiver) = mpsc::channel();
        let handle = thread::spawn(move || {
            let result = HttpAiProvider::new(provider, endpoint, credentials)
                .and_then(|provider| provider.complete(&request))
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.ai_job = Some(AiJob {
            receiver,
            handle: Some(handle),
        });
        ctx.request_repaint();
    }

    pub(crate) fn poll_ai_job(&mut self, ctx: &Context) {
        let result = match self.ai_job.as_ref().map(|job| job.receiver.try_recv()) {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                Some(Err("The AI worker stopped unexpectedly.".to_owned()))
            }
            _ => None,
        };
        if let Some(result) = result {
            let Some(job) = self.ai_job.take() else {
                return;
            };
            if let Some(handle) = job.handle {
                let _ = handle.join();
            }
            self.ai_chat.busy = false;
            match result {
                Ok(response) => {
                    if !response.content.trim().is_empty() {
                        self.ai_chat.messages.push(AiMessage {
                            role: AiRole::Assistant,
                            content: response.content,
                        });
                    }
                    if !response.tool_calls.is_empty() {
                        self.ai_chat.error = Some(
                            "The model requested tools, but application tools are not enabled in this build."
                                .to_owned(),
                        );
                    }
                }
                Err(error) => self.ai_chat.error = Some(error),
            }
        } else if self.ai_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}
