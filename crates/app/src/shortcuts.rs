//! Global keyboard shortcuts.

use eframe::egui::{self, Context};
use pcc_core::SETTINGS_MODULE;

use crate::app::PccApp;

impl PccApp {
    pub(crate) fn handle_shortcuts(&mut self, ctx: &Context) {
        if self.workspace.is_err() {
            return;
        }

        if self.task_editor.is_some() || self.organizer.is_some() || self.confirm.is_some() {
            return;
        }

        if self.search.open {
            let toggle = ctx.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::K,
                ))
            });
            if toggle {
                self.search.close();
            }
            return;
        }

        let open_search = ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::K,
            ))
        });
        if open_search {
            self.open_search();
            return;
        }

        let new_task = ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::N,
            ))
        });
        if new_task {
            self.open_new_task();
            return;
        }

        let settings = ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::Comma,
            ))
        });
        if settings {
            self.navigate_to(SETTINGS_MODULE);
            return;
        }

        let ai = ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::J,
            ))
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
        let keys = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
            egui::Key::Num7,
            egui::Key::Num8,
            egui::Key::Num9,
        ];
        let selected = ctx.input_mut(|input| {
            keys.iter().position(|key| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    *key,
                ))
            })
        });
        if let Some(index) = selected
            && let Some(module_id) = visible_ids.get(index)
        {
            let module_id = module_id.clone();
            self.navigate_to(&module_id);
        }
    }

}
