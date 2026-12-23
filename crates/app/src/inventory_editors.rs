//! Inventory item and maintenance modals.

use chrono::NaiveDate;
use eframe::egui::{self, Align, Context, DragValue, Id, Layout, RichText, TextEdit};
use pcc_life::{
    InventoryItem, InventoryItemDraft, InventoryItemId, InventoryKind, InventoryMaintenance,
    InventoryMaintenanceDraft, MaintenanceRecordId,
};

use crate::theme::Palette;
use crate::ui;

pub(crate) enum InventoryItemEditorAction {
    None,
    Cancel,
    Save(Box<InventoryItemDraft>),
}

pub(crate) struct InventoryItemEditorState {
    pub(crate) item_id: Option<InventoryItemId>,
    pub(crate) draft: InventoryItemDraft,
    pub(crate) purchase_date_text: String,
    pub(crate) purchase_price_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl InventoryItemEditorState {
    pub(crate) fn new() -> Self {
        Self {
            item_id: None,
            draft: InventoryItemDraft::new(),
            purchase_date_text: String::new(),
            purchase_price_text: String::new(),
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_item(item: &InventoryItem) -> Self {
        Self {
            item_id: Some(item.id),
            draft: InventoryItemDraft {
                name: item.name.clone(),
                kind: item.kind,
                category: item.category.clone(),
                description: item.description.clone(),
                quantity: item.quantity,
                unit: item.unit.clone(),
                location: item.location.clone(),
                min_quantity: item.min_quantity,
                notes: item.notes.clone(),
                manufacturer: item.manufacturer.clone(),
                model: item.model.clone(),
                part_number: item.part_number.clone(),
                package: item.package.clone(),
                purchase_date: item.purchase_date,
                purchase_price: item.purchase_price,
                purchase_source: item.purchase_source.clone(),
                datasheet_url: item.datasheet_url.clone(),
            },
            purchase_date_text: item
                .purchase_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            purchase_price_text: item.purchase_price.map(format_quantity).unwrap_or_default(),
            error: None,
            focus_name: false,
        }
    }

    fn build_draft(&self) -> Result<InventoryItemDraft, String> {
        let purchase_price = if self.purchase_price_text.trim().is_empty() {
            None
        } else {
            Some(
                self.purchase_price_text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "Purchase price must be a number, or left empty.".to_owned())?,
            )
        };
        let mut draft = self.draft.clone();
        draft.purchase_date = parse_date(&self.purchase_date_text)?;
        draft.purchase_price = purchase_price;
        Ok(draft)
    }
}

pub(crate) fn show_item(
    ctx: &Context,
    state: &mut InventoryItemEditorState,
    palette: &Palette,
) -> InventoryItemEditorAction {
    let mut action = InventoryItemEditorAction::None;
    let modal = egui::Modal::new(Id::unique("inventory_item_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(680.0);
            let title = if state.item_id.is_some() {
                "Edit inventory item"
            } else {
                "New inventory item"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("Tools, equipment and components. Kind, category and location are yours to define."),
            )
            .clicked()
            {
                action = InventoryItemEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(280.0);
            egui::ScrollArea::vertical()
                .id_salt("inventory_item_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Name");
                    let name = ui.add(
                        TextEdit::singleline(&mut state.draft.name)
                            .hint_text("Multimeter, soldering iron, 10k resistor…")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_name {
                        name.request_focus();
                        state.focus_name = false;
                    }
                    ui.add_space(8.0);
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Kind");
                            egui::ComboBox::from_id_salt("inventory_item_kind")
                                .selected_text(state.draft.kind.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for kind in InventoryKind::ALL {
                                        ui.selectable_value(&mut state.draft.kind, kind, kind.label());
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Category");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.category)
                                    .hint_text("Electronics, hand tools…")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Location");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.location)
                                    .hint_text("Workbench drawer")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Description");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.description)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Part details")
                            .size(12.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Manufacturer / brand");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.manufacturer)
                                    .hint_text("Fluke, Weller, TI…")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Model");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.model)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Part number");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.part_number)
                                    .hint_text("Distributor / manufacturer part #")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui::field_label(ui, palette, "Package / format");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.package)
                            .hint_text("0603, 8-pin DIP, 1 kg bag…")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Purchase and reference")
                            .size(12.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Purchase date");
                            ui.add(
                                TextEdit::singleline(&mut state.purchase_date_text)
                                    .hint_text("YYYY-MM-DD")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Unit price");
                            ui.add(
                                TextEdit::singleline(&mut state.purchase_price_text)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Purchase source");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.purchase_source)
                                    .hint_text("Vendor, shop, link…")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui::field_label(ui, palette, "Datasheet URL");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.datasheet_url)
                            .hint_text("https://…")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Quantity");
                            ui.add(
                                DragValue::new(&mut state.draft.quantity)
                                    .speed(0.1)
                                    .range(0.0..=1_000_000_000.0),
                            );
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Unit");
                            ui.add(
                                TextEdit::singleline(&mut state.draft.unit)
                                    .hint_text("pcs, set, roll…")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Low-stock threshold");
                            ui.add(
                                DragValue::new(&mut state.draft.min_quantity)
                                    .speed(0.1)
                                    .range(0.0..=1_000_000_000.0),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Notes");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(error) = &state.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                    }
                });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save item").clicked() {
                    match state.build_draft() {
                        Ok(draft) => {
                            state.error = None;
                            action = InventoryItemEditorAction::Save(Box::new(draft));
                        }
                        Err(message) => state.error = Some(message),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = InventoryItemEditorAction::Cancel;
                }
            });
        });
    if matches!(action, InventoryItemEditorAction::None) && modal.should_close() {
        action = InventoryItemEditorAction::Cancel;
    }
    action
}

pub(crate) enum InventoryMaintenanceEditorAction {
    None,
    Cancel,
    Save(InventoryMaintenanceDraft),
}

pub(crate) struct InventoryMaintenanceEditorState {
    pub(crate) item_id: InventoryItemId,
    pub(crate) record_id: Option<MaintenanceRecordId>,
    pub(crate) performed_text: String,
    pub(crate) description: String,
    pub(crate) cost_text: String,
    pub(crate) next_due_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_description: bool,
}

impl InventoryMaintenanceEditorState {
    pub(crate) fn new(item_id: InventoryItemId, today: NaiveDate) -> Self {
        Self {
            item_id,
            record_id: None,
            performed_text: today.format("%Y-%m-%d").to_string(),
            description: String::new(),
            cost_text: String::new(),
            next_due_text: String::new(),
            error: None,
            focus_description: true,
        }
    }

    pub(crate) fn from_record(record: &InventoryMaintenance) -> Self {
        Self {
            item_id: record.item_id,
            record_id: Some(record.id),
            performed_text: record.performed_on.format("%Y-%m-%d").to_string(),
            description: record.description.clone(),
            cost_text: record.cost.map(format_quantity).unwrap_or_default(),
            next_due_text: record
                .next_due_on
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_description: false,
        }
    }

    fn build_draft(&self) -> Result<InventoryMaintenanceDraft, String> {
        let performed_on =
            parse_date(&self.performed_text)?.ok_or("Maintenance needs a performed date.")?;
        let next_due_on = parse_date(&self.next_due_text)?;
        let cost = if self.cost_text.trim().is_empty() {
            None
        } else {
            Some(
                self.cost_text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "Cost must be a number, or left empty.".to_owned())?,
            )
        };
        Ok(InventoryMaintenanceDraft {
            performed_on,
            description: self.description.clone(),
            cost,
            next_due_on,
        })
    }
}

fn parse_date(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a date in YYYY-MM-DD format, or clear the field.".to_owned())
}

pub(crate) fn show_maintenance(
    ctx: &Context,
    state: &mut InventoryMaintenanceEditorState,
    palette: &Palette,
) -> InventoryMaintenanceEditorAction {
    let mut action = InventoryMaintenanceEditorAction::None;
    let modal = egui::Modal::new(Id::unique("inventory_maintenance_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            let title = if state.record_id.is_some() {
                "Edit maintenance record"
            } else {
                "New maintenance record"
            };
            if ui::modal_header(ui, palette, title, None).clicked() {
                action = InventoryMaintenanceEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Performed on (YYYY-MM-DD)");
            ui.add(TextEdit::singleline(&mut state.performed_text).desired_width(170.0));
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Work description");
            let description = ui.add(
                TextEdit::multiline(&mut state.description)
                    .hint_text("Cleaned, replaced battery, calibrated…")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            if state.focus_description {
                description.request_focus();
                state.focus_description = false;
            }
            ui.add_space(8.0);
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| {
                    ui::field_label(ui, palette, "Cost (optional)");
                    ui.add(
                        TextEdit::singleline(&mut state.cost_text)
                            .hint_text("0.00")
                            .desired_width(f32::INFINITY),
                    );
                });
                columns[1].vertical(|ui| {
                    ui::field_label(ui, palette, "Next due (optional)");
                    ui.add(
                        TextEdit::singleline(&mut state.next_due_text)
                            .hint_text("YYYY-MM-DD")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save maintenance").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = InventoryMaintenanceEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = InventoryMaintenanceEditorAction::Cancel;
                }
            });
        });
    if matches!(action, InventoryMaintenanceEditorAction::None) && modal.should_close() {
        action = InventoryMaintenanceEditorAction::Cancel;
    }
    action
}

fn format_quantity(value: f64) -> String {
    if (value - value.round()).abs() < 0.0005 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}
