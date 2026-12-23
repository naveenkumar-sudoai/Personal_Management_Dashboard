//! Explicit AI chat requests, OS-keyring credentials and background results.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use chrono::Utc;
use eframe::egui::Context;
use pcc_integrations::{
    AiCompletionRequest, AiMessage, AiProvider, AiProviderKind, AiRole, AiToolAccess, AiToolCall,
    HttpAiProvider, endpoint_is_http,
};

const MAX_TOOL_ROUNDS: u8 = 32;

use crate::ai_tools::WritePlan;
use crate::app::PccApp;
use crate::sound::SoundEffect;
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

    fn ai_request_messages(&mut self) -> Vec<AiMessage> {
        let context = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
        repair_tool_protocol(&mut self.ai_chat.protocol);
        let mut messages = vec![AiMessage::system(format!(
            "You are the optional assistant inside Personal Command Center, a local-first desktop application. The current screen is {context}. Today's local date is {}. \
             You have full read and write access to the app's local user-data modules through app_catalog, app_read and app_apply. Call app_catalog once before multi-step work to learn exact resource names, operation types and fields. Use app_read to inspect current records and ids. Use app_apply with one or more operations to create, update, log, complete, link or delete records. The existing tasks_* tools are shortcuts; app_apply can also manage tasks, goals, calendar, journal, projects, timer, wellness, kitchen, meal plan, supplements, shopping and inventory. Use data_export to start a full local JSON export when the user asks to export all data; it runs in the background. \
             Write tools only propose changes. Every write and deletion is shown as a preview and requires the user to press Apply changes before anything is written. Deletions are destructive and must never be proposed unless the user explicitly asks for that deletion. Never claim a change happened until the tool result confirms it. \
             For updates, read the current record first and send only the fields you want to change; the app preserves unspecified fields. Use ids returned by app_read. Resolve relative dates against today's local date; use YYYY-MM-DD for dates, RFC3339 UTC for timestamps, and correct enum strings. Request only the records needed for the request, do not ask for unrelated data, and never claim an action you cannot perform. When the user asks to save a diet or nutrition plan, map it to existing records: use supplement records for supplements, recipe notes (and meal-plan entries where appropriate) for a meal/diet plan, and a journal entry for a general note. Do not claim a dedicated diet-plan entity exists. Read-only record results and proposed changes are sent to the configured provider as part of this explicit chat. Do not reveal API keys or secrets. Answer concisely and honestly.",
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

    fn append_unstarted_tool_results(&mut self, tool_calls: &[AiToolCall], reason: &str) {
        for call in tool_calls {
            self.ai_chat.protocol.push(AiMessage::tool(
                call.name.clone(),
                call.id.clone(),
                serde_json::json!({
                    "status": "not_run",
                    "error": reason,
                })
                .to_string(),
            ));
        }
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
        let mut results = Vec::new();
        for write in pending {
            if matches!(&write.plan, WritePlan::ExportData) {
                let content = match self.export_all_data(ctx) {
                    Ok(()) => serde_json::json!({
                        "status": "export_started",
                        "directory": self.paths.full_export_dir().to_string_lossy(),
                        "message": "The full local JSON export is running in the background. The file appears in the export directory; Settings shows the latest path.",
                    })
                    .to_string(),
                    Err(error) => serde_json::json!({"error": error}).to_string(),
                };
                results.push((write.call, content));
                continue;
            }
            let content = match &self.workspace {
                Ok(workspace) => match write.plan.execute(workspace, Utc::now(), self.current_date)
                {
                    Ok(result) => {
                        changed = true;
                        result.content_json
                    }
                    Err(error) => serde_json::json!({"error": error}).to_string(),
                },
                Err(_) => {
                    serde_json::json!({"error": "The local database is unavailable for AI tools."})
                        .to_string()
                }
            };
            results.push((write.call, content));
        }
        for (call, content) in results {
            self.ai_chat
                .protocol
                .push(AiMessage::tool(call.name, call.id, content));
        }
        if changed {
            self.invalidate_data();
            self.play_sound(SoundEffect::Success);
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
                            self.append_unstarted_tool_results(
                                &tool_calls,
                                "The assistant reached the tool-round limit for this turn. The user can ask it to continue.",
                            );
                            self.ai_chat.busy = false;
                            self.ai_chat.tool_rounds = 0;
                            self.ai_chat.error = Some(
                                "The assistant reached the tool-round limit. Ask it to continue with the remaining steps."
                                    .to_owned(),
                            );
                            return;
                        }
                        let (tool_results, pending_writes) = {
                            let Ok(workspace) = &self.workspace else {
                                self.append_unstarted_tool_results(
                                    &tool_calls,
                                    "Local data was unavailable, so this tool call did not run.",
                                );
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

/// Keep the provider protocol valid after a turn is interrupted before all tool
/// results were produced. Every assistant tool-call block must be followed by
/// one tool message per call; this inserts clear not-run results for any gaps.
fn repair_tool_protocol(messages: &mut Vec<AiMessage>) {
    let mut index = 0;
    while index < messages.len() {
        if messages[index].role != AiRole::Assistant || messages[index].tool_calls.is_empty() {
            index += 1;
            continue;
        }
        let calls = messages[index].tool_calls.clone();
        let mut next = index + 1;
        let mut answered = std::collections::HashSet::new();
        while next < messages.len() && messages[next].role == AiRole::Tool {
            if let Some(id) = &messages[next].tool_call_id {
                answered.insert(id.clone());
            }
            next += 1;
        }
        let missing: Vec<AiToolCall> = calls
            .into_iter()
            .filter(|call| !answered.contains(&call.id))
            .collect();
        if missing.is_empty() {
            index = next;
            continue;
        }
        let insert_at = next;
        let added = missing.len();
        for (offset, call) in missing.into_iter().enumerate() {
            messages.insert(
                insert_at + offset,
                AiMessage::tool(
                    call.name,
                    call.id,
                    serde_json::json!({
                        "status": "not_run",
                        "error": "The assistant turn ended before this tool result was returned.",
                    })
                    .to_string(),
                ),
            );
        }
        index = insert_at + added;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_loop_allows_large_confirmed_work_before_stopping() {
        assert!(
            std::hint::black_box(MAX_TOOL_ROUNDS) >= 32,
            "multi-step app batches need room for reads, writes and verification"
        );
    }

    #[test]
    fn repair_tool_protocol_fills_every_missing_tool_result_before_the_next_turn() {
        let mut messages = vec![
            AiMessage::assistant_tool_calls(
                "",
                vec![
                    AiToolCall {
                        id: "call-a".to_owned(),
                        name: "app_read".to_owned(),
                        arguments_json: "{}".to_owned(),
                    },
                    AiToolCall {
                        id: "call-b".to_owned(),
                        name: "app_apply".to_owned(),
                        arguments_json: "{}".to_owned(),
                    },
                ],
            ),
            AiMessage::tool("app_read", "call-a", "{}"),
            AiMessage::user("continue"),
        ];
        repair_tool_protocol(&mut messages);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[2].role, AiRole::Tool);
        assert_eq!(messages[2].tool_call_id.as_deref(), Some("call-b"));
        assert_eq!(messages[3].role, AiRole::User);
        // A second pass is idempotent.
        repair_tool_protocol(&mut messages);
        assert_eq!(messages.len(), 4);
    }

    #[test]
    fn repair_tool_protocol_leaves_a_complete_protocol_unchanged() {
        let mut messages = vec![
            AiMessage::assistant_tool_calls(
                "",
                vec![AiToolCall {
                    id: "call-a".to_owned(),
                    name: "app_read".to_owned(),
                    arguments_json: "{}".to_owned(),
                }],
            ),
            AiMessage::tool("app_read", "call-a", "{}"),
            AiMessage::assistant("done"),
        ];
        let before = messages.clone();
        repair_tool_protocol(&mut messages);
        assert_eq!(messages, before);
    }
}
