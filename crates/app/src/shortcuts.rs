//! Global keyboard shortcuts.

use std::collections::HashMap;

use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};
use pcc_core::{SETTINGS_MODULE, ShortcutConfig};

use crate::app::PccApp;

const FALLBACK_SEARCH: &str = "Ctrl+K";
const FALLBACK_NEW_TASK: &str = "Ctrl+Shift+N";
const FALLBACK_AI_PANEL: &str = "Ctrl+J";
const FALLBACK_SETTINGS: &str = "Ctrl+Comma";
const FALLBACK_MODULES: [&str; 9] = [
    "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8", "Ctrl+9",
];

/// Parse a user-entered binding such as `Ctrl+Shift+N`.
///
/// Global bindings must include Ctrl, Alt, Command/Meta or use a function key.
/// This avoids an accidental bare key intercepting text input.
pub(crate) fn parse_shortcut(value: &str) -> Option<KeyboardShortcut> {
    let mut tokens: Vec<&str> = value
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    let key_name = tokens.pop()?;
    let logical_key = Key::from_name(key_name)?;
    let mut modifiers = Modifiers::NONE;
    for token in tokens {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" | "super" | "meta" => {
                modifiers |= Modifiers::COMMAND;
            }
            "shift" => modifiers |= Modifiers::SHIFT,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            _ => return None,
        }
    }
    let is_function_key = matches!(
        logical_key,
        Key::F1
            | Key::F2
            | Key::F3
            | Key::F4
            | Key::F5
            | Key::F6
            | Key::F7
            | Key::F8
            | Key::F9
            | Key::F10
            | Key::F11
            | Key::F12
    );
    if !(modifiers.ctrl
        || modifiers.mac_cmd
        || modifiers.alt
        || modifiers.command
        || is_function_key)
    {
        return None;
    }
    Some(KeyboardShortcut::new(modifiers, logical_key))
}

fn configured(value: &str, fallback: &str) -> KeyboardShortcut {
    parse_shortcut(value)
        .or_else(|| parse_shortcut(fallback))
        .expect("the built-in fallback shortcut must parse")
}

/// Explain invalid or duplicate bindings for the Settings screen.
pub(crate) fn shortcut_problems(config: &ShortcutConfig) -> Vec<String> {
    let mut entries: Vec<(String, &str)> = vec![
        ("Search".to_owned(), config.search.as_str()),
        ("New task".to_owned(), config.new_task.as_str()),
        ("AI panel".to_owned(), config.ai_panel.as_str()),
        ("Settings".to_owned(), config.settings.as_str()),
    ];
    for (index, binding) in config.modules.iter().take(9).enumerate() {
        entries.push((format!("Module {}", index + 1), binding.as_str()));
    }

    let mut problems = Vec::new();
    let mut seen: HashMap<KeyboardShortcut, String> = HashMap::new();
    for (label, binding) in entries {
        match parse_shortcut(binding) {
            None => problems.push(format!(
                "{label}: invalid binding; the default will be used."
            )),
            Some(shortcut) => {
                if let Some(previous) = seen.insert(shortcut, label.clone()) {
                    problems.push(format!("{label} duplicates {previous}."));
                }
            }
        }
    }
    problems
}

impl PccApp {
    pub(crate) fn handle_shortcuts(&mut self, ctx: &Context) {
        if self.workspace.is_err() {
            return;
        }

        if self.task_editor.is_some() || self.organizer.is_some() || self.confirm.is_some() {
            return;
        }

        let shortcuts = self.config.shortcuts.clone();
        let search_shortcut = configured(&shortcuts.search, FALLBACK_SEARCH);

        if self.search.open {
            let toggle = ctx.input_mut(|input| input.consume_shortcut(&search_shortcut));
            if toggle {
                self.search.close();
            }
            return;
        }

        let open_search = ctx.input_mut(|input| input.consume_shortcut(&search_shortcut));
        if open_search {
            self.open_search();
            return;
        }

        let new_task = ctx.input_mut(|input| {
            input.consume_shortcut(&configured(&shortcuts.new_task, FALLBACK_NEW_TASK))
        });
        if new_task {
            self.open_new_task();
            return;
        }

        let settings = ctx.input_mut(|input| {
            input.consume_shortcut(&configured(&shortcuts.settings, FALLBACK_SETTINGS))
        });
        if settings {
            self.navigate_to(SETTINGS_MODULE);
            return;
        }

        let ai = ctx.input_mut(|input| {
            input.consume_shortcut(&configured(&shortcuts.ai_panel, FALLBACK_AI_PANEL))
        });
        if ai {
            self.toggle_ai_panel();
            return;
        }

        let visible_ids: Vec<String> = self
            .visible_modules()
            .into_iter()
            .map(|definition| definition.id.to_owned())
            .collect();
        let module_shortcuts: Vec<KeyboardShortcut> = (0..9)
            .map(|index| {
                shortcuts
                    .modules
                    .get(index)
                    .and_then(|binding| parse_shortcut(binding))
                    .unwrap_or_else(|| configured(FALLBACK_MODULES[index], FALLBACK_MODULES[index]))
            })
            .collect();
        let selected = ctx.input_mut(|input| {
            module_shortcuts
                .iter()
                .position(|shortcut| input.consume_shortcut(shortcut))
        });
        if let Some(index) = selected
            && let Some(module_id) = visible_ids.get(index)
        {
            let module_id = module_id.clone();
            self.navigate_to(&module_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_bindings() {
        let search = parse_shortcut("Ctrl+K").expect("search binding");
        assert_eq!(search.logical_key, Key::K);
        assert!(search.modifiers.command);
        let new_task = parse_shortcut("Ctrl+Shift+N").expect("new task binding");
        assert_eq!(new_task.logical_key, Key::N);
        assert!(new_task.modifiers.shift);
        assert!(parse_shortcut("Ctrl+Comma").is_some());
        assert!(parse_shortcut("Ctrl+1").is_some());
    }

    #[test]
    fn rejects_bare_keys_and_unknown_syntax() {
        assert!(parse_shortcut("K").is_none());
        assert!(parse_shortcut("Ctrl+NotAKey").is_none());
        assert!(parse_shortcut("Hyper+K").is_none());
        assert!(parse_shortcut("F5").is_some());
    }

    #[test]
    fn reports_invalid_and_duplicate_bindings() {
        let defaults = ShortcutConfig::default();
        assert!(shortcut_problems(&defaults).is_empty());
        let mut invalid = defaults.clone();
        invalid.search = "K".to_owned();
        assert!(
            shortcut_problems(&invalid)
                .iter()
                .any(|problem| problem.contains("Search"))
        );
        let mut duplicate = defaults;
        duplicate.new_task = duplicate.search.clone();
        assert!(
            shortcut_problems(&duplicate)
                .iter()
                .any(|problem| problem.contains("duplicates"))
        );
    }
}
