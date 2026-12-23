//! Inventory item loading, filters, edits and maintenance history.

use pcc_life::{
    InventoryFilter, InventoryItem, InventoryItemDraft, InventoryItemId, InventoryMaintenance,
    InventoryMaintenanceDraft, MaintenanceRecordId,
};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::inventory_editors::{InventoryItemEditorState, InventoryMaintenanceEditorState};
use crate::state::{ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_inventory(&mut self) {
        if self.inventory.loaded_version != Some(self.data_version) {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace.inventory.items(&InventoryFilter::default())
            };
            match result {
                Ok(items) => {
                    self.inventory.items = items;
                    self.inventory.loaded_version = Some(self.data_version);
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load inventory: {error}"),
                ),
            }
        }
        if let Some(selected) = self.inventory.selected_id
            && !self.inventory.items.iter().any(|item| item.id == selected)
        {
            self.inventory.selected_id = None;
            self.inventory.detail_key = None;
        }
        if self.inventory.selected_id.is_none() {
            self.inventory.selected_id = self.inventory.items.first().map(|item| item.id);
            self.inventory.detail_key = None;
        }
        let Some(selected) = self.inventory.selected_id else {
            self.inventory.maintenance.clear();
            self.inventory.detail_key = None;
            return;
        };
        if self.inventory.detail_key == Some((selected, self.data_version)) {
            return;
        }
        let result = if let Ok(workspace) = &self.workspace {
            workspace.inventory.maintenance(selected)
        } else {
            return;
        };
        match result {
            Ok(records) => {
                self.inventory.maintenance = records;
                self.inventory.detail_key = Some((selected, self.data_version));
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not load maintenance history: {error}"),
            ),
        }
    }

    pub(crate) fn select_inventory_item(&mut self, item_id: InventoryItemId) {
        if self.inventory.selected_id != Some(item_id) {
            self.inventory.selected_id = Some(item_id);
            self.inventory.detail_key = None;
        }
    }

    pub(crate) fn open_new_inventory_item(&mut self) {
        self.close_other_modals();
        self.inventory_editor = Some(InventoryItemEditorState::new());
    }

    pub(crate) fn open_inventory_editor(&mut self, item: &InventoryItem) {
        self.close_other_modals();
        self.inventory_editor = Some(InventoryItemEditorState::from_item(item));
    }

    pub(crate) fn save_inventory_item(&mut self, draft: InventoryItemDraft) {
        let id = self
            .inventory_editor
            .as_ref()
            .and_then(|editor| editor.item_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.inventory_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match id {
                Some(id) => workspace
                    .inventory
                    .update_item(id, draft, now_utc())
                    .map(|item| (item.id, "Inventory item updated.")),
                None => workspace
                    .inventory
                    .create_item(draft, now_utc())
                    .map(|item| (item.id, "Inventory item added.")),
            }
        };
        match result {
            Ok((id, message)) => {
                self.inventory_editor = None;
                self.inventory.selected_id = Some(id);
                self.inventory.detail_key = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.inventory_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn save_inventory_label(&mut self, item: &InventoryItem) {
        let directory = self.paths.inventory_label_export_dir();
        match crate::inventory_label::export_label(item, &directory) {
            Ok(path) => self.toast(
                ToastKind::Success,
                format!("Inventory label saved: {}", path.display()),
            ),
            Err(error) => self.toast(ToastKind::Error, error),
        }
    }

    pub(crate) fn ask_delete_inventory_item(&mut self, item: &InventoryItem) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_inventory_item(item));
    }

    pub(crate) fn delete_inventory_item(&mut self, id: InventoryItemId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.inventory.delete_item(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                if self.inventory.selected_id == Some(id) {
                    self.inventory.selected_id = None;
                }
                self.invalidate_data();
                self.toast(ToastKind::Success, "Inventory item deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn open_new_maintenance(&mut self, item_id: InventoryItemId) {
        self.close_other_modals();
        self.maintenance_editor = Some(InventoryMaintenanceEditorState::new(
            item_id,
            self.current_date,
        ));
    }

    pub(crate) fn open_maintenance_editor(&mut self, record: &InventoryMaintenance) {
        self.close_other_modals();
        self.maintenance_editor = Some(InventoryMaintenanceEditorState::from_record(record));
    }

    pub(crate) fn save_inventory_maintenance(&mut self, draft: InventoryMaintenanceDraft) {
        let state = self
            .maintenance_editor
            .as_ref()
            .map(|editor| (editor.item_id, editor.record_id));
        let Some((item_id, record_id)) = state else {
            return;
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.maintenance_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match record_id {
                Some(id) => workspace
                    .inventory
                    .update_maintenance(id, draft, now_utc())
                    .map(|_| "Maintenance record updated."),
                None => workspace
                    .inventory
                    .add_maintenance(item_id, draft, now_utc())
                    .map(|_| "Maintenance record added."),
            }
        };
        match result {
            Ok(message) => {
                self.maintenance_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.maintenance_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_maintenance(&mut self, record: &InventoryMaintenance) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_inventory_maintenance(record));
    }

    pub(crate) fn delete_maintenance(&mut self, id: MaintenanceRecordId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.inventory.delete_maintenance(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Maintenance record deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }
}
