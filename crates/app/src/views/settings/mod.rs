//! Settings module. All changes are applied to the in-memory configuration and
//! written via the debounced, atomic TOML store.

mod github_backup;
mod system;
mod updates;

use eframe::egui::{self, Align, Checkbox, Layout, RichText, ScrollArea, TextEdit, Ui};
use pcc_core::{Accent, Density, ModuleStatus, ThemeMode, WidgetSize, dashboard_widget, module};

use crate::app::PccApp;
use crate::sound::SoundEffect;
use crate::theme::Palette;
use crate::ui;

impl PccApp {
    pub(crate) fn settings_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let width = ui.available_width().min(980.0);
        let height = ui.available_height();
        ui.allocate_ui_with_layout(
            egui::vec2(width, height),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Preferences for this device")
                                .size(20.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(
                                "Changes save automatically. Settings never leave this device.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                        ui.add_space(12.0);

                        self.settings_warnings(ui, &palette);
                        self.settings_appearance(ui, &palette);
                        self.settings_sound(ui, &palette);
                        self.settings_navigation(ui, &palette);
                        self.settings_dashboard(ui, &palette);
                        self.settings_ai(ui, &palette);
                        self.settings_journal(ui, &palette);
                        self.settings_startup(ui, &palette);
                        self.settings_data(ui, &palette);
                        self.settings_github_backup(ui, &palette);
                        self.settings_updates(ui, &palette);
                        self.settings_shortcuts(ui, &palette);
                        settings_about(ui, &palette);
                    });
            },
        );
    }

    fn settings_journal(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut prompts = self.config.journal.prompts.clone();
        let mut obsidian_vault = self.config.journal.obsidian_vault.clone();
        let mut obsidian_folder = self.config.journal.obsidian_folder.clone();
        let mut changed = false;
        settings_card(
            ui,
            palette,
            "✎",
            "Journal prompts",
            "Custom end-of-day questions shown in the journal editor. They are stored in config.toml and never sent anywhere.",
            |ui| {
                if prompts.is_empty() {
                    ui.label(
                        RichText::new(
                            "No prompts. Add one below or write the journal without prompts.",
                        )
                        .size(11.5)
                        .color(palette.muted),
                    );
                }
                let mut remove = None;
                for index in 0..prompts.len() {
                    ui.horizontal(|ui| {
                        if let Some(prompt) = prompts.get_mut(index) {
                            let response = ui.add(
                                egui::TextEdit::singleline(prompt)
                                    .desired_width((ui.available_width() - 86.0).max(80.0)),
                            );
                            changed |= response.changed();
                        }
                        if ui.small_button("Remove").clicked() {
                            remove = Some(index);
                        }
                    });
                    ui.add_space(2.0);
                }
                if let Some(index) = remove {
                    prompts.remove(index);
                    changed = true;
                }
                if ui::secondary_button(ui, "+ Add prompt").clicked() {
                    prompts.push("New prompt".to_owned());
                    changed = true;
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Obsidian (optional)")
                        .size(12.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.label(
                    RichText::new(
                        "Set an existing absolute vault path to enable writing the current journal entry into a relative subfolder. Existing note files are never overwritten.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
                ui.add_space(4.0);
                ui::field_label(ui, palette, "Vault path");
                changed |= ui
                    .add(
                        TextEdit::singleline(&mut obsidian_vault)
                            .hint_text("/home/you/Documents/MyVault")
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.add_space(4.0);
                ui::field_label(ui, palette, "Daily-note subfolder");
                changed |= ui
                    .add(
                        TextEdit::singleline(&mut obsidian_folder)
                            .hint_text("PCC Journal")
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
            },
        );
        if changed {
            self.config.journal.prompts = prompts;
            self.config.journal.obsidian_vault = obsidian_vault;
            self.config.journal.obsidian_folder = obsidian_folder;
            self.mark_config_dirty();
        }
    }

    fn settings_warnings(&self, ui: &mut Ui, palette: &Palette) {
        if let Some(error) = &self.config_load_error {
            warning_box(
                ui,
                palette,
                "Configuration file could not be read",
                &format!(
                    "{error}\n\nSettings changes in this session are not saved, so the existing \
                     file is left untouched. Fix or move the file and restart the application."
                ),
            );
        }
        if let Some(error) = &self.config_save_error {
            warning_box(
                ui,
                palette,
                "Settings could not be saved",
                &format!(
                    "{error}\n\nYour latest changes are still active for this session. The \
                     previous configuration file was left in place."
                ),
            );
        }
    }

    fn settings_appearance(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut changed = false;
        let current_theme = self.config.appearance.theme;
        settings_card(
            ui,
            palette,
            "◐",
            "Appearance",
            "Dark is the default and designed for long working sessions. Theme, accent and density are stored in config.toml.",
            |ui| {
                ui::field_label(ui, palette, "Theme");
                ui.horizontal_wrapped(|ui| {
                    for theme in [ThemeMode::Dark, ThemeMode::Light] {
                        changed |= ui
                            .selectable_value(
                                &mut self.config.appearance.theme,
                                theme,
                                theme.label(),
                            )
                            .clicked();
                    }
                });

                ui.add_space(10.0);
                ui::field_label(ui, palette, "Accent");
                ui.horizontal_wrapped(|ui| {
                    for accent in Accent::ALL {
                        let color = match current_theme {
                            ThemeMode::Dark => Palette::dark(accent).accent,
                            ThemeMode::Light => Palette::light(accent).accent,
                        };
                        changed |= ui
                            .selectable_value(
                                &mut self.config.appearance.accent,
                                accent,
                                RichText::new(format!("● {}", accent.label())).color(color),
                            )
                            .clicked();
                    }
                });

                ui.add_space(10.0);
                ui::field_label(ui, palette, "Density");
                ui.horizontal_wrapped(|ui| {
                    for density in [Density::Comfortable, Density::Compact] {
                        changed |= ui
                            .selectable_value(
                                &mut self.config.appearance.density,
                                density,
                                density.label(),
                            )
                            .clicked();
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Density adjusts spacing, not text size. Window geometry is remembered \
                         automatically after you resize or move the window.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
            },
        );
        if changed {
            self.mark_config_dirty();
        }
    }

    fn settings_sound(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut changed = false;
        settings_card(
            ui,
            palette,
            "♪",
            "Sound effects",
            "Short synthesized chimes for completed tasks, reminders, timers, saves, exports and errors. Generated locally and played through your system audio; nothing is downloaded or sent.",
            |ui| {
                let enabled_response = ui.add(Checkbox::new(
                    &mut self.config.sounds.enabled,
                    "Play sound effects",
                ));
                changed |= enabled_response.changed();
                ui.add_space(4.0);
                let slider = egui::Slider::new(&mut self.config.sounds.volume, 0..=100)
                    .text("Volume")
                    .suffix("%")
                    .clamping(egui::SliderClamping::Always);
                changed |= ui.add_enabled(self.config.sounds.enabled, slider).changed();
                ui.label(
                    RichText::new(
                        "Volume changes apply to the next sound; cached WAVs are rendered per volume. If no local player (pw-play, paplay, aplay, ffplay, play, mpv) or audio server is available, PCC stays silent.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Preview")
                        .size(11.5)
                        .color(palette.text)
                        .strong(),
                );
                ui.horizontal_wrapped(|ui| {
                    for effect in SoundEffect::ALL {
                        if ui
                            .add_enabled(
                                self.config.sounds.enabled,
                                egui::Button::new(format!("♪ {}", effect.label())),
                            )
                            .clicked()
                        {
                            self.play_sound(effect);
                        }
                    }
                });
            },
        );
        if changed {
            self.mark_config_dirty();
        }
    }

    fn settings_navigation(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut modules = self.config.navigation.modules.clone();
        let mut changed = false;
        let mut move_request: Option<(usize, isize)> = None;

        settings_card(
            ui,
            palette,
            "☰",
            "Navigation",
            "Hide modules you do not use and arrange the sidebar. Home and Settings are always available.",
            |ui| {
                for index in 0..modules.len() {
                    let preference = modules[index].clone();
                    let Some(definition) = module(&preference.id).copied() else {
                        continue;
                    };
                    let mut visible = preference.visible;

                    ui.horizontal(|ui| {
                        let checkbox = ui
                            .add_enabled(
                                !definition.essential,
                                Checkbox::without_text(&mut visible),
                            )
                            .on_hover_text(if definition.essential {
                                "This module is essential and cannot be hidden."
                            } else {
                                "Show or hide this module in the sidebar"
                            });
                        if checkbox.changed() {
                            modules[index].visible = visible;
                            changed = true;
                        }
                        ui.label(
                            RichText::new(format!("{}  {}", definition.icon, definition.name))
                                .size(13.0)
                                .color(if visible { palette.text } else { palette.muted }),
                        );
                        let status_color = match definition.status {
                            ModuleStatus::Available => palette.muted,
                            ModuleStatus::Partial => palette.accent,
                            ModuleStatus::Planned => palette.muted,
                        };
                        ui.label(
                            RichText::new(definition.status.label())
                                .size(10.5)
                                .color(status_color),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    index + 1 < modules.len(),
                                    egui::Button::new(
                                        RichText::new("↓").size(13.0).color(palette.muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Move down")
                                .clicked()
                            {
                                move_request = Some((index, 1));
                            }
                            if ui
                                .add_enabled(
                                    index > 0,
                                    egui::Button::new(
                                        RichText::new("↑").size(13.0).color(palette.muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Move up")
                                .clicked()
                            {
                                move_request = Some((index, -1));
                            }
                        });
                    });
                    ui.add_space(2.0);
                }
            },
        );

        if let Some((index, direction)) = move_request {
            let target = index as isize + direction;
            if (0..modules.len() as isize).contains(&target) {
                let target = target as usize;
                modules.swap(index, target);
                changed = true;
            }
        }
        if changed {
            self.config.navigation.modules = modules;
            self.config.normalize();
            self.mark_config_dirty();
        }
    }

    fn settings_dashboard(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut widgets = self.config.dashboard.widgets.clone();
        let mut changed = false;
        let mut move_request: Option<(usize, isize)> = None;

        settings_card(
            ui,
            palette,
            "▦",
            "Dashboard",
            "Choose what appears on Home and how it is arranged. Widgets marked as planned cannot be enabled yet.",
            |ui| {
                for index in 0..widgets.len() {
                    let preference = widgets[index].clone();
                    let Some(definition) = dashboard_widget(&preference.id).copied() else {
                        continue;
                    };
                    let mut enabled = preference.enabled;
                    let mut size = preference.size;

                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        if ui
                            .add_enabled(
                                index + 1 < widgets.len(),
                                egui::Button::new(
                                    RichText::new("↓").size(13.0).color(palette.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Move down")
                            .clicked()
                        {
                            move_request = Some((index, 1));
                        }
                        if ui
                            .add_enabled(
                                index > 0,
                                egui::Button::new(
                                    RichText::new("↑").size(13.0).color(palette.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Move up")
                            .clicked()
                        {
                            move_request = Some((index, -1));
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(size.label()).size(10.5).color(palette.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Click to switch card width")
                            .clicked()
                        {
                            size = match size {
                                WidgetSize::Half => WidgetSize::Full,
                                WidgetSize::Full => WidgetSize::Half,
                            };
                        }

                        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                            let checkbox = ui
                                .add_enabled(
                                    definition.available,
                                    Checkbox::without_text(&mut enabled),
                                )
                                .on_hover_text(if definition.available {
                                    "Show or hide this widget on Home"
                                } else {
                                    "This widget is planned for a future phase."
                                });
                            if checkbox.changed() {
                                widgets[index].enabled = enabled;
                                changed = true;
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}  {}",
                                        definition.icon, definition.name
                                    ))
                                    .size(12.5)
                                    .color(
                                        if definition.available {
                                            palette.text
                                        } else {
                                            palette.muted
                                        },
                                    ),
                                );
                                ui.label(
                                    RichText::new(definition.description)
                                        .size(10.5)
                                        .color(palette.muted),
                                );
                            });
                        });
                    });
                    if widgets[index].size != size {
                        widgets[index].size = size;
                        changed = true;
                    }
                    if !definition.available {
                        ui.label(
                            RichText::new(format!("Planned for {}", definition.phase))
                                .size(10.0)
                                .color(palette.muted),
                        );
                    }
                    ui.add_space(4.0);
                }
            },
        );

        if let Some((index, direction)) = move_request {
            let target = index as isize + direction;
            if (0..widgets.len() as isize).contains(&target) {
                let target = target as usize;
                widgets.swap(index, target);
                changed = true;
            }
        }
        if changed {
            self.config.dashboard.widgets = widgets;
            self.config.normalize();
            self.mark_config_dirty();
        }
    }
}

pub(super) fn settings_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    icon: &str,
    title: &str,
    description: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut inner = None;
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui::card_title(ui, palette, icon, title);
        ui.label(RichText::new(description).size(11.5).color(palette.muted));
        ui.add_space(8.0);
        inner = Some(add_contents(ui));
    });
    ui.add_space(12.0);
    inner.expect("settings card always runs its contents")
}

fn warning_box(ui: &mut Ui, palette: &Palette, title: &str, detail: &str) {
    egui::Frame::new()
        .fill(palette.warning.gamma_multiply(0.11))
        .stroke(egui::Stroke::new(1.0, palette.warning.gamma_multiply(0.45)))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .size(12.5)
                    .color(palette.warning)
                    .strong(),
            );
            ui.label(RichText::new(detail).size(11.5).color(palette.text));
        });
    ui.add_space(12.0);
}

impl PccApp {
    fn settings_shortcuts(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut shortcuts = self.config.shortcuts.clone();
        shortcuts.normalize();
        let defaults = pcc_core::ShortcutConfig::default();
        let mut changed = false;

        settings_card(
            ui,
            palette,
            "⌨",
            "Keyboard shortcuts",
            "Global bindings are saved in config.toml. Use Ctrl, Alt or Command plus a key (for example Ctrl+Shift+N). Invalid bindings fall back to the default; duplicate bindings use the first matching action. Module shortcuts follow sidebar order. The editor-local Ctrl+Enter save and Esc close remain fixed.",
            |ui| {
                if ui.small_button("Reset all to defaults").clicked() {
                    shortcuts = defaults.clone();
                    changed = true;
                }
                ui.add_space(6.0);
                let mut row = |ui: &mut Ui, label: &str, value: &mut String, default: &str| {
                    ui.label(RichText::new(label).size(11.5).color(palette.muted));
                    let response = ui.add(
                        TextEdit::singleline(value)
                            .hint_text("Ctrl+Shift+N")
                            .desired_width(210.0),
                    );
                    if response.changed() {
                        changed = true;
                    }
                    if ui.small_button("Reset").clicked() {
                        *value = default.to_owned();
                        changed = true;
                    }
                    ui.end_row();
                };
                egui::Grid::new("global_shortcut_grid")
                    .num_columns(3)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        row(ui, "Search", &mut shortcuts.search, &defaults.search);
                        row(ui, "New task", &mut shortcuts.new_task, &defaults.new_task);
                        row(ui, "AI panel", &mut shortcuts.ai_panel, &defaults.ai_panel);
                        row(ui, "Settings", &mut shortcuts.settings, &defaults.settings);
                    });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Module shortcuts")
                        .size(12.0)
                        .color(palette.text)
                        .strong(),
                );
                let module_defaults = defaults.modules.clone();
                egui::Grid::new("module_shortcut_grid")
                    .num_columns(3)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for index in 0..9 {
                            let label = format!("Module {}", index + 1);
                            if let (Some(value), Some(default)) =
                                (shortcuts.modules.get_mut(index), module_defaults.get(index))
                            {
                                row(ui, &label, value, default);
                            }
                        }
                    });

                let problems = crate::shortcuts::shortcut_problems(&shortcuts);
                if !problems.is_empty() {
                    ui.add_space(4.0);
                    for problem in problems {
                        ui.label(RichText::new(problem).size(10.5).color(palette.warning));
                    }
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Editor-local keys: Ctrl+Enter saves a task editor; Esc closes dialogs and search.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
            },
        );

        if changed {
            self.config.shortcuts = shortcuts;
            self.mark_config_dirty();
        }
    }
}

fn settings_about(ui: &mut Ui, palette: &Palette) {
    settings_card(
        ui,
        palette,
        "◆",
        "About",
        "Personal Command Center is a local-first personal environment built with native Rust, egui, SQLite and TOML.",
        |ui| {
            ui.label(
                RichText::new(format!(
                    "Version {} · configuration schema {} · SQLite schema {}",
                    env!("CARGO_PKG_VERSION"),
                    pcc_core::CONFIG_SCHEMA_VERSION,
                    pcc_storage::latest_version()
                ))
                .size(11.5)
                .color(palette.muted),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new(
                    "No account, cloud backend or telemetry is required. Explicit AI chat, \
                     read-only local Git inspection, AI read tools and confirmation-gated app writes \
                     are available. GitHub remote integration is not implemented. The update feed \
                     uses GitHub Releases.",
                )
                .size(11.5)
                .color(palette.muted),
            );
        },
    );
}
