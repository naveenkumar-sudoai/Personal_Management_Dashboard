//! Explicit confirmation for destructive task operations.

use std::path::PathBuf;

use eframe::egui::{self, Align, Context, Id, Layout, RichText};
use pcc_life::{
    CalendarEvent, CalendarEventId, Goal, GoalId, Ingredient, IngredientId, InventoryItem,
    InventoryItemId, InventoryMaintenance, JournalEntry, JournalEntryId, MaintenanceRecordId,
    MealSlot, MealSlotId, Milestone, MilestoneId, Project, ProjectId, ProjectMilestone,
    ProjectMilestoneId, Recipe, RecipeId, RecipePlan, Reminder, ReminderId, Routine, RoutineId,
    ShoppingItem, ShoppingItemId, Supplement, SupplementId,
};
use pcc_tasks::{SavedTaskView, SavedTaskViewId, TaskId};

use crate::state::BackupFileInfo;
use crate::theme::Palette;
use crate::ui;

/// Operations that require explicit confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    /// Permanently delete a task.
    DeleteTask(TaskId),
    /// Delete several selected tasks.
    DeleteTasks(Vec<TaskId>),
    /// Install an already downloaded and verified application update.
    InstallUpdate,
    /// Delete a goal and its milestones. Linked tasks remain.
    DeleteGoal(GoalId),
    /// Delete a milestone.
    DeleteMilestone(MilestoneId),
    /// Delete a calendar event or its whole recurring series.
    DeleteCalendarEvent(CalendarEventId),
    /// Delete a journal entry.
    DeleteJournalEntry(JournalEntryId),
    /// Delete a project with its milestones, sessions and task links.
    DeleteProject(ProjectId),
    /// Delete one project milestone.
    DeleteProjectMilestone(ProjectMilestoneId),
    /// Delete a wellness routine and its completion history.
    DeleteRoutine(RoutineId),
    /// Delete a pantry ingredient.
    DeleteIngredient(IngredientId),
    /// Delete a recipe.
    DeleteRecipe(RecipeId),
    /// Delete a supplement.
    DeleteSupplement(SupplementId),
    /// Delete a meal-plan slot.
    DeleteMealSlot(MealSlotId),
    /// Delete a shopping-list item.
    DeleteShoppingItem(ShoppingItemId),
    /// Delete an inventory item and its maintenance history.
    DeleteInventoryItem(InventoryItemId),
    /// Delete one inventory maintenance record.
    DeleteInventoryMaintenance(MaintenanceRecordId),
    /// Delete a saved task view.
    DeleteSavedTaskView(SavedTaskViewId),
    /// Delete a reminder and its completion history.
    DeleteReminder(ReminderId),
    /// Deduct stock by cooking a scaled recipe.
    CookRecipe {
        /// Recipe to cook.
        recipe_id: RecipeId,
        /// Scaled servings.
        servings: u32,
    },
    /// Switch back to the retained previous application version.
    RollbackUpdate,
    /// Replace the live database with a verified backup.
    RestoreBackup(PathBuf),
}

/// State for the confirmation modal.
pub(crate) struct ConfirmDialog {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) confirm_label: String,
    pub(crate) action: ConfirmAction,
    pub(crate) error: Option<String>,
    pub(crate) destructive: bool,
}

impl ConfirmDialog {
    /// Build a delete-task confirmation.
    pub(crate) fn delete_task(task: &pcc_tasks::Task) -> Self {
        let detail = match task.subtasks.len() {
            0 => "It will be deleted from this device.".to_owned(),
            1 => "It and its 1 subtask will be deleted from this device.".to_owned(),
            count => format!("It and its {count} subtasks will be deleted from this device."),
        };
        Self {
            title: "Delete task?".to_owned(),
            message: format!("“{}”. {detail} This cannot be undone.", task.title),
            confirm_label: "Delete task".to_owned(),
            action: ConfirmAction::DeleteTask(task.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a confirmation for deleting a selected group of tasks.
    pub(crate) fn delete_tasks(tasks: &[pcc_tasks::Task]) -> Self {
        let count = tasks.len();
        let subtitle = tasks
            .iter()
            .take(3)
            .map(|task| format!("“{}”", task.title))
            .collect::<Vec<_>>()
            .join(", ");
        let more = if count > 3 {
            format!(" and {} more", count - 3)
        } else {
            String::new()
        };
        Self {
            title: format!("Delete {count} tasks?"),
            message: format!(
                "{subtitle}{more}. Their subtasks will also be deleted from this device. This cannot be undone."
            ),
            confirm_label: format!("Delete {count} tasks"),
            action: ConfirmAction::DeleteTasks(tasks.iter().map(|task| task.id).collect()),
            error: None,
            destructive: true,
        }
    }

    /// Build a goal-deletion confirmation.
    pub(crate) fn delete_goal(goal: &Goal) -> Self {
        Self {
            title: "Delete goal?".to_owned(),
            message: format!(
                "“{}”. Its milestones and task links will be removed. Linked tasks will remain. \
                 This cannot be undone.",
                goal.title
            ),
            confirm_label: "Delete goal".to_owned(),
            action: ConfirmAction::DeleteGoal(goal.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a milestone-deletion confirmation.
    pub(crate) fn delete_milestone(milestone: &Milestone) -> Self {
        Self {
            title: "Delete milestone?".to_owned(),
            message: format!("“{}”. This cannot be undone.", milestone.title),
            confirm_label: "Delete milestone".to_owned(),
            action: ConfirmAction::DeleteMilestone(milestone.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a calendar-event deletion confirmation.
    pub(crate) fn delete_calendar_event(event: &CalendarEvent) -> Self {
        let scope = if event.recurrence.is_recurring() {
            "This deletes the event and its whole recurring series."
        } else {
            "This cannot be undone."
        };
        Self {
            title: "Delete event?".to_owned(),
            message: format!("“{}”. {scope}", event.title),
            confirm_label: "Delete event".to_owned(),
            action: ConfirmAction::DeleteCalendarEvent(event.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a journal-entry deletion confirmation.
    pub(crate) fn delete_journal_entry(entry: &JournalEntry) -> Self {
        let label = if entry.title.trim().is_empty() {
            entry.entry_date.to_string()
        } else {
            format!("{} ({})", entry.title, entry.entry_date)
        };
        Self {
            title: "Delete journal entry?".to_owned(),
            message: format!("“{label}”. This cannot be undone."),
            confirm_label: "Delete journal entry".to_owned(),
            action: ConfirmAction::DeleteJournalEntry(entry.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a project deletion confirmation.
    pub(crate) fn delete_project(project: &Project) -> Self {
        Self {
            title: "Delete project?".to_owned(),
            message: format!(
                "“{}” and its milestones, sessions and task links. This cannot be undone.",
                project.name
            ),
            confirm_label: "Delete project".to_owned(),
            action: ConfirmAction::DeleteProject(project.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a project-milestone deletion confirmation.
    pub(crate) fn delete_project_milestone(milestone: &ProjectMilestone) -> Self {
        Self {
            title: "Delete project milestone?".to_owned(),
            message: format!("“{}”. This cannot be undone.", milestone.title),
            confirm_label: "Delete milestone".to_owned(),
            action: ConfirmAction::DeleteProjectMilestone(milestone.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a routine deletion confirmation.
    pub(crate) fn delete_routine(routine: &Routine) -> Self {
        Self {
            title: "Delete routine?".to_owned(),
            message: format!(
                "“{}” and its completion history. This cannot be undone.",
                routine.name
            ),
            confirm_label: "Delete routine".to_owned(),
            action: ConfirmAction::DeleteRoutine(routine.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a saved-task-view deletion confirmation.
    pub(crate) fn delete_saved_view(view: &SavedTaskView) -> Self {
        Self {
            title: "Delete saved view?".to_owned(),
            message: format!(
                "“{}”. This only removes the saved view, not tasks.",
                view.name
            ),
            confirm_label: "Delete saved view".to_owned(),
            action: ConfirmAction::DeleteSavedTaskView(view.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a reminder-deletion confirmation.
    pub(crate) fn delete_reminder(reminder: &Reminder) -> Self {
        Self {
            title: "Delete reminder?".to_owned(),
            message: format!(
                "“{}”. Its completion history will also be deleted. This cannot be undone.",
                reminder.title
            ),
            confirm_label: "Delete reminder".to_owned(),
            action: ConfirmAction::DeleteReminder(reminder.id),
            error: None,
            destructive: true,
        }
    }

    /// Build an inventory-item deletion confirmation.
    pub(crate) fn delete_inventory_item(item: &InventoryItem) -> Self {
        Self {
            title: "Delete inventory item?".to_owned(),
            message: format!(
                "“{}” and its maintenance history. This cannot be undone.",
                item.name
            ),
            confirm_label: "Delete item".to_owned(),
            action: ConfirmAction::DeleteInventoryItem(item.id),
            error: None,
            destructive: true,
        }
    }

    /// Build an inventory-maintenance deletion confirmation.
    pub(crate) fn delete_inventory_maintenance(record: &InventoryMaintenance) -> Self {
        Self {
            title: "Delete maintenance record?".to_owned(),
            message: format!(
                "“{}” from {}. This cannot be undone.",
                record.description, record.performed_on
            ),
            confirm_label: "Delete record".to_owned(),
            action: ConfirmAction::DeleteInventoryMaintenance(record.id),
            error: None,
            destructive: true,
        }
    }

    /// Build an ingredient deletion confirmation.
    pub(crate) fn delete_ingredient(ingredient: &Ingredient) -> Self {
        Self {
            title: "Delete ingredient?".to_owned(),
            message: format!(
                "“{}”. Recipes that still use it will block this deletion.",
                ingredient.name
            ),
            confirm_label: "Delete ingredient".to_owned(),
            action: ConfirmAction::DeleteIngredient(ingredient.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a recipe deletion confirmation.
    pub(crate) fn delete_recipe(recipe: &Recipe) -> Self {
        Self {
            title: "Delete recipe?".to_owned(),
            message: format!(
                "“{}” and its planned appearances. This cannot be undone.",
                recipe.name
            ),
            confirm_label: "Delete recipe".to_owned(),
            action: ConfirmAction::DeleteRecipe(recipe.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a supplement deletion confirmation.
    pub(crate) fn delete_supplement(supplement: &Supplement) -> Self {
        Self {
            title: "Delete supplement?".to_owned(),
            message: format!("“{}”. This cannot be undone.", supplement.name),
            confirm_label: "Delete supplement".to_owned(),
            action: ConfirmAction::DeleteSupplement(supplement.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a meal-slot deletion confirmation.
    pub(crate) fn delete_meal_slot(slot: &MealSlot) -> Self {
        Self {
            title: "Delete meal slot?".to_owned(),
            message: format!(
                "“{}” and any meals planned in it. This cannot be undone.",
                slot.name
            ),
            confirm_label: "Delete slot".to_owned(),
            action: ConfirmAction::DeleteMealSlot(slot.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a shopping-item deletion confirmation.
    pub(crate) fn delete_shopping_item(item: &ShoppingItem) -> Self {
        Self {
            title: "Delete shopping item?".to_owned(),
            message: format!("“{}”. This cannot be undone.", item.name),
            confirm_label: "Delete item".to_owned(),
            action: ConfirmAction::DeleteShoppingItem(item.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a stock-deduction confirmation for cooking a recipe.
    pub(crate) fn cook_recipe(recipe: &Recipe, servings: u32, plan: &RecipePlan) -> Self {
        let mut message = format!(
            "Cook “{}” for {} servings? This will deduct from pantry stock:",
            recipe.name, servings
        );
        for line in &plan.requirements {
            message.push_str(&format!(
                "\n• {} {} {} (was {})",
                format_quantity(line.required),
                line.unit,
                line.ingredient_name,
                format_quantity(line.in_stock)
            ));
        }
        message.push_str(
            "\n\nStock is only changed after you confirm. Shopping-list items are not changed.",
        );
        Self {
            title: "Cook recipe and deduct stock?".to_owned(),
            message,
            confirm_label: "Cook and deduct".to_owned(),
            action: ConfirmAction::CookRecipe {
                recipe_id: recipe.id,
                servings,
            },
            error: None,
            destructive: true,
        }
    }

    /// Build a confirmation for restoring the retained previous version.
    pub(crate) fn rollback_update(current: &semver::Version, previous: &semver::Version) -> Self {
        Self {
            title: "Restore previous version?".to_owned(),
            message: format!(
                "PCC {current} will switch back to {previous}. The current version will be \
                 retained as the new recovery copy. PCC will restart, and your databases, \
                 settings and attachments are not touched."
            ),
            confirm_label: format!("Restore {previous}"),
            action: ConfirmAction::RollbackUpdate,
            error: None,
            destructive: false,
        }
    }

    /// Build a confirmation for replacing the live database from a backup.
    pub(crate) fn restore_backup(backup: &BackupFileInfo) -> Self {
        let name = backup
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "selected backup".to_owned());
        Self {
            title: "Restore database backup?".to_owned(),
            message: format!(
                "The live database will be replaced from “{name}”. A safety copy of the current \
                 database is created first. Configuration, backups and attachments are unchanged. \
                 The app reloads its views with the restored data."
            ),
            confirm_label: "Restore database".to_owned(),
            action: ConfirmAction::RestoreBackup(backup.path.clone()),
            error: None,
            destructive: true,
        }
    }

    /// Build an install-update confirmation after the package has been
    /// downloaded and its SHA-256 digest verified.
    pub(crate) fn install_update(version: &semver::Version) -> Self {
        Self {
            title: format!("Install version {version}?"),
            message: format!(
                "Personal Command Center {version} has been downloaded and its SHA-256 \
                 checksum verified. The currently installed version will be retained for \
                 recovery. PCC will restart after installation. Your databases, settings \
                 and attachments are not touched."
            ),
            confirm_label: "Install and restart".to_owned(),
            action: ConfirmAction::InstallUpdate,
            error: None,
            destructive: false,
        }
    }
}

/// Result of rendering the confirmation.
pub(crate) enum ConfirmResult {
    None,
    Cancel,
    Confirm(ConfirmAction),
}

/// Render the confirm modal.
pub(crate) fn show(ctx: &Context, state: &mut ConfirmDialog, palette: &Palette) -> ConfirmResult {
    let mut result = ConfirmResult::None;
    let modal = egui::Modal::new(Id::unique("confirm_destructive_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(460.0);
            if ui::modal_header(ui, palette, &state.title, None).clicked() {
                result = ConfirmResult::Cancel;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(&state.message).size(13.0).color(palette.text));
            if let Some(error) = &state.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clicked = if state.destructive {
                    ui::danger_button(ui, palette, &state.confirm_label).clicked()
                } else {
                    ui::primary_button(ui, palette, &state.confirm_label).clicked()
                };
                if clicked {
                    result = ConfirmResult::Confirm(state.action.clone());
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    result = ConfirmResult::Cancel;
                }
            });
        });

    if matches!(result, ConfirmResult::None) && modal.should_close() {
        result = ConfirmResult::Cancel;
    }
    result
}

fn format_quantity(value: f64) -> String {
    if (value - value.round()).abs() < 0.0005 {
        format!("{value:.0}")
    } else {
        let formatted = format!("{value:.3}");
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}
