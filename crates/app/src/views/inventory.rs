//! Inventory: tools, equipment and components with maintenance history.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui};
use pcc_life::{InventoryItem, InventoryItemId, InventoryKind, InventoryMaintenance};

use crate::app::PccApp;
use crate::theme::Palette;
use crate::ui;
use crate::views::journal::markdown_preview;

#[derive(Default)]
struct InventoryActions {
    select: Option<InventoryItemId>,
    new_item: bool,
    edit_item: Option<InventoryItem>,
    delete_item: Option<InventoryItem>,
    new_maintenance: bool,
    edit_maintenance: Option<InventoryMaintenance>,
    delete_maintenance: Option<InventoryMaintenance>,
    save_label: Option<InventoryItem>,
}

impl PccApp {
    pub(crate) fn inventory_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let mut actions = InventoryActions::default();
        let search = self.inventory.search.trim().to_lowercase();
        let listed: Vec<InventoryItem> = self
            .inventory
            .items
            .iter()
            .filter(|item| {
                self.inventory
                    .kind_filter
                    .is_none_or(|kind| item.kind == kind)
                    && (!self.inventory.low_stock_only || item.is_low_stock())
                    && (search.is_empty()
                        || item.name.to_lowercase().contains(&search)
                        || item.description.to_lowercase().contains(&search)
                        || item.category.to_lowercase().contains(&search)
                        || item.location.to_lowercase().contains(&search)
                        || item.notes.to_lowercase().contains(&search)
                        || item.manufacturer.to_lowercase().contains(&search)
                        || item.model.to_lowercase().contains(&search)
                        || item.part_number.to_lowercase().contains(&search)
                        || item.package.to_lowercase().contains(&search)
                        || item.purchase_source.to_lowercase().contains(&search))
            })
            .cloned()
            .collect();
        let selected = self
            .inventory
            .selected_id
            .and_then(|id| self.inventory.items.iter().find(|item| item.id == id))
            .cloned();
        let selected_for_view = selected.clone();
        let maintenance = self.inventory.maintenance.clone();
        let today = self.current_date;

        egui::Panel::left("inventory_list_panel")
            .resizable(false)
            .exact_size(285.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Inventory")
                            .size(19.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New").clicked() {
                            actions.new_item = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.inventory.search)
                        .hint_text("Search items, categories, locations…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                egui::ComboBox::from_id_salt("inventory_kind_filter")
                    .selected_text(
                        self.inventory
                            .kind_filter
                            .map(InventoryKind::label)
                            .unwrap_or("All kinds"),
                    )
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.inventory.kind_filter, None, "All kinds");
                        for kind in InventoryKind::ALL {
                            ui.selectable_value(
                                &mut self.inventory.kind_filter,
                                Some(kind),
                                kind.label(),
                            );
                        }
                    });
                ui.add_space(4.0);
                ui.checkbox(&mut self.inventory.low_stock_only, "Low stock only");
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("inventory_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if listed.is_empty() {
                            ui.label(
                                RichText::new(if self.inventory.items.is_empty() {
                                    "No inventory items yet. Add a tool, machine or component."
                                } else {
                                    "No items match this view."
                                })
                                .size(11.0)
                                .color(palette.muted),
                            );
                        }
                        for item in &listed {
                            let selected_row = self.inventory.selected_id == Some(item.id);
                            let label = format!(
                                "{} · {} {}",
                                item.name,
                                format_quantity(item.quantity),
                                item.unit
                            );
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(label).size(11.5).color(
                                        if selected_row {
                                            palette.accent
                                        } else {
                                            palette.text
                                        },
                                    ))
                                    .frame(selected_row)
                                    .fill(if selected_row {
                                        palette.accent_soft
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .min_size(egui::vec2(ui.available_width(), 30.0)),
                                )
                                .clicked()
                            {
                                actions.select = Some(item.id);
                            }
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)))
            .show(ui, |ui| {
                let Some(item) = selected_for_view else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.label(
                            RichText::new("Inventory")
                                .size(24.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Track tools, equipment and components with quantities, locations and maintenance history.",
                            )
                            .size(12.5)
                            .color(palette.muted),
                        );
                        ui.add_space(14.0);
                        if ui::primary_button(ui, &palette, "+ New item").clicked() {
                            actions.new_item = true;
                        }
                    });
                    return;
                };
                header(ui, &palette, &item, &mut actions);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui::pill(ui, item.kind.label(), palette.accent, palette.elevated);
                    if item.is_low_stock() {
                        ui::pill(ui, "Low stock", palette.warning, palette.elevated);
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            format_quantity(item.quantity),
                            item.unit
                        ))
                        .size(13.0)
                        .color(palette.text)
                        .strong(),
                    );
                    if !item.location.trim().is_empty() {
                        ui.label(
                            RichText::new(format!("· {}", item.location))
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                });
                if !item.category.trim().is_empty() {
                    ui.label(
                        RichText::new(format!("Category: {}", item.category))
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                if !item.description.trim().is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(&item.description)
                            .size(12.5)
                            .color(palette.text),
                    );
                }
                let mut part_meta = Vec::new();
                if !item.manufacturer.trim().is_empty() {
                    part_meta.push(format!("Brand: {}", item.manufacturer));
                }
                if !item.model.trim().is_empty() {
                    part_meta.push(format!("Model: {}", item.model));
                }
                if !item.part_number.trim().is_empty() {
                    part_meta.push(format!("Part number: {}", item.part_number));
                }
                if !item.package.trim().is_empty() {
                    part_meta.push(format!("Package: {}", item.package));
                }
                if let Some(date) = item.purchase_date {
                    part_meta.push(format!("Purchased: {}", date.format("%d %b %Y")));
                }
                if let Some(price) = item.purchase_price {
                    part_meta.push(format!("Unit price: {}", format_quantity(price)));
                }
                if !item.purchase_source.trim().is_empty() {
                    part_meta.push(format!("Source: {}", item.purchase_source));
                }
                if !part_meta.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for (index, meta) in part_meta.iter().enumerate() {
                            if index > 0 {
                                ui.label(RichText::new("·").size(11.0).color(palette.muted));
                            }
                            ui.label(
                                RichText::new(meta)
                                    .size(11.0)
                                    .color(palette.muted),
                            );
                        }
                    });
                }
                if !item.datasheet_url.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Datasheet")
                                .size(11.0)
                                .color(palette.muted),
                        );
                        if ui.link("Open").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                item.datasheet_url.clone(),
                            ));
                        }
                        if ui.small_button("Copy URL").clicked() {
                            ui.ctx().copy_text(item.datasheet_url.clone());
                        }
                    });
                }
                ui.add_space(10.0);
                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        ui::card(&palette).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("Notes")
                                    .size(12.0)
                                    .color(palette.text)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            if item.notes.trim().is_empty() {
                                ui.label(
                                    RichText::new("No notes yet. Edit the item to add details.")
                                        .size(11.0)
                                        .color(palette.muted),
                                );
                            } else {
                                markdown_preview(ui, &item.notes, &palette);
                            }
                        });
                    });
                    columns[1].vertical(|ui| {
                        maintenance_card(
                            ui,
                            &palette,
                            &item,
                            &maintenance,
                            today,
                            &mut actions,
                        );
                    });
                });
                ui.add_space(12.0);
                label_card(ui, &palette, &item, &mut actions);
                ui.add_space(16.0);
            });

        if actions.new_item {
            self.open_new_inventory_item();
        }
        if let Some(item_id) = actions.select {
            self.select_inventory_item(item_id);
        }
        if let Some(item) = actions.edit_item {
            self.open_inventory_editor(&item);
        }
        if let Some(item) = actions.delete_item {
            self.ask_delete_inventory_item(&item);
        }
        if actions.new_maintenance
            && let Some(item) = selected.as_ref()
        {
            self.open_new_maintenance(item.id);
        }
        if let Some(record) = actions.edit_maintenance {
            self.open_maintenance_editor(&record);
        }
        if let Some(record) = actions.delete_maintenance {
            self.ask_delete_maintenance(&record);
        }
        if let Some(item) = actions.save_label {
            self.save_inventory_label(&item);
        }
    }
}

fn header(ui: &mut Ui, palette: &Palette, item: &InventoryItem, actions: &mut InventoryActions) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&item.name)
                .size(21.0)
                .color(palette.text)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Delete").clicked() {
                actions.delete_item = Some(item.clone());
            }
            if ui.small_button("Edit").clicked() {
                actions.edit_item = Some(item.clone());
            }
        });
    });
}

fn label_card(
    ui: &mut Ui,
    palette: &Palette,
    item: &InventoryItem,
    actions: &mut InventoryActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::CollapsingHeader::new("QR label")
            .default_open(false)
            .show(ui, |ui| {
                let payload = item.qr_payload();
                ui.horizontal(|ui| {
                    crate::inventory_label::qr_preview(ui, &payload, 170.0);
                    ui.vertical(|ui| {
                        for line in item.label_text().lines() {
                            ui.label(
                                RichText::new(line)
                                    .size(12.0)
                                    .color(palette.text),
                            );
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.small_button("Copy QR payload").clicked() {
                                ui.ctx().copy_text(payload.clone());
                            }
                            if ui.small_button("Save label SVG").clicked() {
                                actions.save_label = Some(item.clone());
                            }
                        });
                        ui.label(
                            RichText::new(
                                "SVG labels are written under the data directory's exports/inventory-labels folder.",
                            )
                            .size(10.0)
                            .color(palette.muted),
                        );
                    });
                });
            });
    });
}

fn maintenance_card(
    ui: &mut Ui,
    palette: &Palette,
    item: &InventoryItem,
    records: &[InventoryMaintenance],
    today: chrono::NaiveDate,
    actions: &mut InventoryActions,
) {
    ui::card(palette).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Maintenance")
                    .size(12.0)
                    .color(palette.text)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("+ Record").clicked() {
                    actions.new_maintenance = true;
                }
            });
        });
        if records.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("No maintenance history yet.")
                    .size(11.0)
                    .color(palette.muted),
            );
            return;
        }
        for record in records {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(record.performed_on.format("%d %b %Y").to_string())
                                .size(11.5)
                                .color(palette.text)
                                .strong(),
                        );
                        if record.is_due(today) {
                            ui::pill(ui, "Due", palette.warning, palette.elevated);
                        }
                    });
                    ui.label(
                        RichText::new(&record.description)
                            .size(11.0)
                            .color(palette.text),
                    );
                    let mut meta = Vec::new();
                    if let Some(cost) = record.cost {
                        meta.push(format!("cost {}", format_quantity(cost)));
                    }
                    if let Some(next) = record.next_due_on {
                        meta.push(format!("next due {}", next.format("%d %b %Y")));
                    }
                    if !meta.is_empty() {
                        ui.label(
                            RichText::new(meta.join(" · "))
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Delete").clicked() {
                        actions.delete_maintenance = Some(record.clone());
                    }
                    if ui.small_button("Edit").clicked() {
                        actions.edit_maintenance = Some(record.clone());
                    }
                });
            });
        }
        let _ = item;
    });
}

fn format_quantity(value: f64) -> String {
    if (value - value.round()).abs() < 0.0005 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}
