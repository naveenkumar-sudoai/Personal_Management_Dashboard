//! Explicit AI chat requests, OS-keyring credentials and background results.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use chrono::Utc;
use eframe::egui::Context;
use pcc_integrations::{
    AiCompletionRequest, AiMessage, AiProvider, AiProviderKind, AiToolAccess, HttpAiProvider,
    endpoint_is_http,
};

const MAX_TOOL_ROUNDS: u8 = 4;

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
                self.toast(ToastKind::Success, "API key saved in your OS keyring.");
            }
            Err(error) => {
                if !key.is_empty() {
                    self.ai_chat.key_input.clear();
                }
                self.ai_chat.error = Some(error.to_string());
            }
        }
    }

    pub(crate) fn forget_ai_key(&mut self) {
        let provider = self.config.ai.provider.clone();
        match self.ai_credentials.delete(&provider) {
            Ok(()) => {
                self.ai_chat.key_input.clear();
                self.ai_chat.error = None;
                self.toast(ToastKind::Info, "API key forgotten.");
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
            "Moved the value to your OS keyring and reset the endpoint to its provider default.",
        );
    }

    fn ai_request_messages(&self) -> Vec<AiMessage> {
        let context = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
        let mut messages = vec![AiMessage::system(format!(
            "You are the optional assistant inside Personal Command Center, a local-first desktop application. The current screen is {context}. Today's local date is {}. \
             You may call read-only tools and the task write tools (tasks_create, tasks_update, tasks_complete). When the user asks to add, change or complete a task, call the matching task tool directly; the UI will show the confirmation preview. Write tools only propose changes; the user must approve them before anything is written. Never claim a change happened until the tool result confirms it. Delete tools are not available. \
             Use task ids returned by tasks_search for tasks_update and tasks_complete. Resolve relative dates such as today or tomorrow against today's local date. Request only the minimum local records needed, do not ask for unrelated data, and never claim an action you cannot perform. \
             Local tool results are sent to the configured provider as part of this explicit chat. Do not reveal API keys or secrets. Answer concisely and honestly.",
            self.current_date
        ))];
        messages.extend(self.ai_chat.protocol.iter().cloned());
        messages
    }

    fn spawn_ai_request(&mut self, ctx: &Context, messages: Vec<AiMessage>) -> bool {
        let Some(provider) = AiProviderKind::from_id(&self.config.ai.provider) else {
            self.ai_chat.error = Some("Choose a known AI provider in AI settings.".to_owned());
            self.ai_chat.busy = false;
            return false;
        };
        if provider == AiProviderKind::Local {
            self.ai_chat.error = Some(
                "The local model adapter is not implemented yet. Choose DeepSeek or an OpenAI-compatible endpoint."
                    .to_owned(),
            );
            self.ai_chat.busy = false;
            return false;
        }
        if !endpoint_is_http(&self.config.ai.endpoint) {
            self.ai_chat.error = Some(
                "The AI endpoint must be an http:// or https:// URL. If an API key is in that field, move it in AI settings to saved credentials."
                    .to_owned(),
            );
            self.ai_chat.busy = false;
            return false;
        }
        if self.config.ai.model.trim().is_empty() {
            self.ai_chat.error = Some("Set an AI model in AI settings first.".to_owned());
            self.ai_chat.busy = false;
            return false;
        }
        if provider.descriptor().credential_requirement
            == pcc_integrations::CredentialRequirement::Required
            && !self.ai_key_loaded()
        {
            self.ai_chat.error =
                Some("Enter an API key before sending to this provider.".to_owned());
            self.ai_chat.busy = false;
            return false;
        }
        let request = AiCompletionRequest {
            model: self.config.ai.model.clone(),
            messages,
            tools: crate::ai_tools::descriptors(),
            max_output_tokens: None,
        };
        let endpoint = self.config.ai.endpoint.clone();
        let credentials = std::sync::Arc::clone(&self.ai_credentials);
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
        self.ai_chat.busy = true;
        ctx.request_repaint();
        true
    }

    pub(crate) fn send_ai_message(&mut self, ctx: &Context) {
        if self.ai_chat.busy || !self.ai_chat.pending_writes.is_empty() {
            return;
        }
        let input = self.ai_chat.input.trim().to_owned();
        if input.is_empty() {
            return;
        }
        let user = AiMessage::user(input.clone());
        self.ai_chat.messages.push(user.clone());
        self.ai_chat.protocol.push(user);
        self.ai_chat.input.clear();
        self.ai_chat.error = None;
        self.ai_chat.tool_rounds = 0;
        let messages = self.ai_request_messages();
        self.spawn_ai_request(ctx, messages);
    }

    pub(crate) fn approve_ai_writes(&mut self, ctx: &Context) {
        if self.ai_chat.pending_writes.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.ai_chat.pending_writes);
        let mut changed = false;
        let results = {
            let Ok(workspace) = &self.workspace else {
                self.ai_chat.error =
                    Some("The local database is unavailable for AI tools.".to_owned());
                return;
            };
            pending
                .into_iter()
                .map(|write| {
                    let content = match write.plan.execute(workspace, Utc::now(), self.current_date)
                    {
                        Ok(result) => {
                            changed = true;
                            result.content_json
                        }
                        Err(error) => serde_json::json!({"error": error}).to_string(),
                    };
                    (write.call, content)
                })
                .collect::<Vec<_>>()
        };
        for (call, content) in results {
            self.ai_chat
                .protocol
                .push(AiMessage::tool(call.name, call.id, content));
        }
        if changed {
            self.invalidate_data();
            ctx.request_repaint();
        }
        self.ai_chat.error = None;
        let messages = self.ai_request_messages();
        self.spawn_ai_request(ctx, messages);
    }

    pub(crate) fn deny_ai_writes(&mut self, ctx: &Context) {
        if self.ai_chat.pending_writes.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.ai_chat.pending_writes);
        for write in pending {
            self.ai_chat.protocol.push(AiMessage::tool(
                write.call.name,
                write.call.id,
                r#"{"status":"denied","message":"The user declined this proposed change."}"#,
            ));
        }
        self.ai_chat.error = None;
        let messages = self.ai_request_messages();
        self.spawn_ai_request(ctx, messages);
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
            match result {
                Ok(response) => {
                    let content = response.content;
                    let tool_calls = response.tool_calls;
                    if tool_calls.is_empty() {
                        if !content.trim().is_empty() {
                            let message = AiMessage::assistant(content);
                            self.ai_chat.messages.push(message.clone());
                            self.ai_chat.protocol.push(message);
                        }
                        self.ai_chat.busy = false;
                        self.ai_chat.tool_rounds = 0;
                    } else {
                        if !content.trim().is_empty() {
                            self.ai_chat
                                .messages
                                .push(AiMessage::assistant(content.clone()));
                        }
                        self.ai_chat
                            .protocol
                            .push(AiMessage::assistant_tool_calls(content, tool_calls.clone()));
                        if self.ai_chat.tool_rounds >= MAX_TOOL_ROUNDS {
                            self.ai_chat.busy = false;
                            self.ai_chat.tool_rounds = 0;
                            self.ai_chat.error = Some(
                                "The assistant requested too many tool rounds. Ask a narrower question."
                                    .to_owned(),
                            );
                            return;
                        }
                        let (tool_results, pending_writes) = {
                            let Ok(workspace) = &self.workspace else {
                                self.ai_chat.busy = false;
                                self.ai_chat.error = Some(
                                    "The local database is unavailable for AI tools.".to_owned(),
                                );
                                self.ai_chat.tool_rounds = 0;
                                return;
                            };
                            let mut tool_results = Vec::new();
                            let mut pending_writes = Vec::new();
                            for call in &tool_calls {
                                match crate::ai_tools::access_for(&call.name) {
                                    Some(AiToolAccess::ReadOnly) => {
                                        let content = match crate::ai_tools::execute(
                                            &call.name,
                                            &call.arguments_json,
                                            workspace,
                                            self.current_date,
                                        ) {
                                            Ok(result) => result.content_json,
                                            Err(error) => {
                                                serde_json::json!({"error": error}).to_string()
                                            }
                                        };
                                        tool_results.push((call.clone(), content));
                                    }
                                    Some(AiToolAccess::RequiresConfirmation) => {
                                        match crate::ai_tools::plan_write(
                                            &call.name,
                                            &call.arguments_json,
                                            workspace,
                                            self.current_date,
                                        ) {
                                            Ok(mut write) => {
                                                write.call.id = call.id.clone();
                                                pending_writes.push(write);
                                            }
                                            Err(error) => tool_results.push((
                                                call.clone(),
                                                serde_json::json!({"error": error}).to_string(),
                                            )),
                                        }
                                    }
                                    Some(AiToolAccess::Destructive) => tool_results.push((
                                        call.clone(),
                                        serde_json::json!({
                                            "error": "Destructive AI tools are not enabled."
                                        })
                                        .to_string(),
                                    )),
                                    None => tool_results.push((
                                        call.clone(),
                                        serde_json::json!({"error": "Unknown tool."}).to_string(),
                                    )),
                                }
                            }
                            (tool_results, pending_writes)
                        };
                        for (call, content) in tool_results {
                            self.ai_chat
                                .protocol
                                .push(AiMessage::tool(call.name, call.id, content));
                        }
                        self.ai_chat.tool_rounds += 1;
                        if !pending_writes.is_empty() {
                            self.ai_chat.pending_writes = pending_writes;
                            self.ai_chat.busy = false;
                            self.ai_chat.error = None;
                            ctx.request_repaint();
                        } else {
                            let messages = self.ai_request_messages();
                            self.spawn_ai_request(ctx, messages);
                        }
                    }
                }
                Err(error) => {
                    self.ai_chat.busy = false;
                    self.ai_chat.tool_rounds = 0;
                    self.ai_chat.error = Some(error);
                }
            }
        } else if self.ai_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}
