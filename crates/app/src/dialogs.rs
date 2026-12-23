//! Modal dialog orchestration.

use eframe::egui::Context;

use crate::app::PccApp;
use crate::calendar_editor::{self, EventEditorAction};
use crate::confirm::{self, ConfirmResult};
use crate::goal_editor::{self, GoalEditorAction, MilestoneEditorAction};
use crate::inventory_editors::{self, InventoryItemEditorAction, InventoryMaintenanceEditorAction};
use crate::kitchen_editors::{
    self, IngredientEditorAction, MealSlotEditorAction, RecipeEditorAction, SupplementEditorAction,
};
use crate::organizer;
use crate::project_editor::{
    self, MilestoneEditorAction as ProjectMilestoneAction, ProjectEditorAction,
};
use crate::project_wrapup::{self, ProjectWrapUpAction};
use crate::reminder_editor::{self, ReminderEditorAction};
use crate::routine_editor::{self, RoutineEditorAction};
use crate::saved_view_editor::{self, SavedViewEditorAction};
use crate::search::{self, SearchAction};
use crate::session_editor::{self, SessionEditorAction};
use crate::task_editor::{self, TaskEditorAction};

impl PccApp {
    pub(crate) fn show_modals(&mut self, ctx: &Context) {
        let palette = self.palette();

        if self.task_editor.is_some() {
            let lists = self.summary.lists.clone();
            let categories = self.summary.categories.clone();
            let goals = self.goal_state.goals.clone();
            let projects = self.projects.projects.clone();
            let action = {
                let editor = self
                    .task_editor
                    .as_mut()
                    .expect("task editor presence was checked");
                task_editor::show(
                    ctx,
                    editor,
                    &lists,
                    &categories,
                    &goals,
                    &projects,
                    &palette,
                    self.current_date,
                )
            };
            match action {
                TaskEditorAction::None => {}
                TaskEditorAction::Cancel => self.task_editor = None,
                TaskEditorAction::Save(draft) => {
                    let goal_id = self.task_editor.as_ref().and_then(|editor| editor.goal_id);
                    let project_id = self
                        .task_editor
                        .as_ref()
                        .and_then(|editor| editor.project_id);
                    self.save_task_from_editor(draft, goal_id, project_id);
                }
            }
        }

        if self.organizer.is_some() {
            let lists = self.summary.lists.clone();
            let categories = self.summary.categories.clone();
            let tags = self.summary.all_tags.clone();
            let action = {
                let organizer = self
                    .organizer
                    .as_mut()
                    .expect("organizer presence was checked");
                organizer::show(ctx, organizer, &lists, &categories, &tags, &palette)
            };
            self.handle_organizer_action(action);
        }

        if self.goal_editor.is_some() {
            let action = {
                let editor = self
                    .goal_editor
                    .as_mut()
                    .expect("goal editor presence was checked");
                goal_editor::show_goal(ctx, editor, &palette)
            };
            match action {
                GoalEditorAction::None => {}
                GoalEditorAction::Cancel => self.goal_editor = None,
                GoalEditorAction::Save(draft) => self.save_goal_from_editor(draft),
            }
        }

        if self.milestone_editor.is_some() {
            let action = {
                let editor = self
                    .milestone_editor
                    .as_mut()
                    .expect("milestone editor presence was checked");
                goal_editor::show_milestone(ctx, editor, &palette)
            };
            match action {
                MilestoneEditorAction::None => {}
                MilestoneEditorAction::Cancel => self.milestone_editor = None,
                MilestoneEditorAction::Save(draft) => self.save_milestone_from_editor(draft),
            }
        }

        if self.event_editor.is_some() {
            let action = {
                let editor = self
                    .event_editor
                    .as_mut()
                    .expect("event editor presence was checked");
                calendar_editor::show(ctx, editor, &palette)
            };
            match action {
                EventEditorAction::None => {}
                EventEditorAction::Cancel => self.event_editor = None,
                EventEditorAction::Save(draft) => self.save_event_from_editor(draft),
                EventEditorAction::Delete => {
                    let event_id = self
                        .event_editor
                        .as_ref()
                        .and_then(|editor| editor.event_id);
                    if let Some(event_id) = event_id
                        && let Ok(workspace) = &self.workspace
                    {
                        match workspace.calendar.event(event_id) {
                            Ok(Some(event)) => self.ask_delete_event(&event),
                            _ => self.event_editor = None,
                        }
                    }
                }
            }
        }

        if self.session_editor.is_some() {
            let action = {
                let editor = self
                    .session_editor
                    .as_mut()
                    .expect("session editor presence was checked");
                session_editor::show(ctx, editor, &palette)
            };
            match action {
                SessionEditorAction::None => {}
                SessionEditorAction::Cancel => self.session_editor = None,
                SessionEditorAction::Save {
                    project_id,
                    session_id,
                    started_at,
                    ended_at,
                    note,
                } => self.save_project_session(project_id, session_id, started_at, ended_at, note),
            }
        }

        if self.project_editor.is_some() {
            let action = {
                let editor = self
                    .project_editor
                    .as_mut()
                    .expect("project editor presence was checked");
                project_editor::show(ctx, editor, &palette)
            };
            match action {
                ProjectEditorAction::None => {}
                ProjectEditorAction::Cancel => self.project_editor = None,
                ProjectEditorAction::Save(draft) => self.save_project_from_editor(draft),
            }
        }

        if self.project_milestone_editor.is_some() {
            let action = {
                let editor = self
                    .project_milestone_editor
                    .as_mut()
                    .expect("project milestone editor presence was checked");
                project_editor::show_milestone(ctx, editor, &palette)
            };
            match action {
                ProjectMilestoneAction::None => {}
                ProjectMilestoneAction::Cancel => self.project_milestone_editor = None,
                ProjectMilestoneAction::Save(draft) => self.save_project_milestone(draft),
            }
        }

        if self.routine_editor.is_some() {
            let action = {
                let editor = self
                    .routine_editor
                    .as_mut()
                    .expect("routine editor presence was checked");
                routine_editor::show(ctx, editor, &palette)
            };
            match action {
                RoutineEditorAction::None => {}
                RoutineEditorAction::Cancel => self.routine_editor = None,
                RoutineEditorAction::Save(draft) => self.save_routine_from_editor(draft),
            }
        }

        if self.ingredient_editor.is_some() {
            let action = {
                let editor = self
                    .ingredient_editor
                    .as_mut()
                    .expect("ingredient editor presence was checked");
                kitchen_editors::show_ingredient(ctx, editor, &palette)
            };
            match action {
                IngredientEditorAction::None => {}
                IngredientEditorAction::Cancel => self.ingredient_editor = None,
                IngredientEditorAction::Save(draft) => self.save_ingredient_from_editor(draft),
            }
        }

        if self.recipe_editor.is_some() {
            let ingredients = self.kitchen.ingredients.clone();
            let action = {
                let editor = self
                    .recipe_editor
                    .as_mut()
                    .expect("recipe editor presence was checked");
                kitchen_editors::show_recipe(ctx, editor, &ingredients, &palette)
            };
            match action {
                RecipeEditorAction::None => {}
                RecipeEditorAction::Cancel => self.recipe_editor = None,
                RecipeEditorAction::Save(draft) => self.save_recipe_from_editor(draft),
            }
        }

        if self.supplement_editor.is_some() {
            let action = {
                let editor = self
                    .supplement_editor
                    .as_mut()
                    .expect("supplement editor presence was checked");
                kitchen_editors::show_supplement(ctx, editor, &palette)
            };
            match action {
                SupplementEditorAction::None => {}
                SupplementEditorAction::Cancel => self.supplement_editor = None,
                SupplementEditorAction::Save(draft) => self.save_supplement_from_editor(draft),
            }
        }

        if self.meal_slot_editor.is_some() {
            let action = {
                let editor = self
                    .meal_slot_editor
                    .as_mut()
                    .expect("meal slot editor presence was checked");
                kitchen_editors::show_slot(ctx, editor, &palette)
            };
            match action {
                MealSlotEditorAction::None => {}
                MealSlotEditorAction::Cancel => self.meal_slot_editor = None,
                MealSlotEditorAction::Save(id, name) => self.save_meal_slot_from_editor(id, name),
            }
        }

        if self.inventory_editor.is_some() {
            let action = {
                let editor = self
                    .inventory_editor
                    .as_mut()
                    .expect("inventory editor presence was checked");
                inventory_editors::show_item(ctx, editor, &palette)
            };
            match action {
                InventoryItemEditorAction::None => {}
                InventoryItemEditorAction::Cancel => self.inventory_editor = None,
                InventoryItemEditorAction::Save(draft) => self.save_inventory_item(*draft),
            }
        }

        if self.maintenance_editor.is_some() {
            let action = {
                let editor = self
                    .maintenance_editor
                    .as_mut()
                    .expect("maintenance editor presence was checked");
                inventory_editors::show_maintenance(ctx, editor, &palette)
            };
            match action {
                InventoryMaintenanceEditorAction::None => {}
                InventoryMaintenanceEditorAction::Cancel => self.maintenance_editor = None,
                InventoryMaintenanceEditorAction::Save(draft) => {
                    self.save_inventory_maintenance(draft)
                }
            }
        }

        if self.saved_view_editor.is_some() {
            let action = {
                let editor = self
                    .saved_view_editor
                    .as_mut()
                    .expect("saved view editor presence was checked");
                saved_view_editor::show(ctx, editor, &palette)
            };
            match action {
                SavedViewEditorAction::None => {}
                SavedViewEditorAction::Cancel => self.saved_view_editor = None,
                SavedViewEditorAction::Save(name) => self.save_saved_view_from_editor(name),
            }
        }

        if self.reminder_editor.is_some() {
            let action = {
                let editor = self
                    .reminder_editor
                    .as_mut()
                    .expect("reminder editor presence was checked");
                reminder_editor::show(ctx, editor, &palette, self.current_date)
            };
            match action {
                ReminderEditorAction::None => {}
                ReminderEditorAction::Cancel => self.reminder_editor = None,
                ReminderEditorAction::Save(draft) => self.save_reminder_from_editor(draft),
            }
        }

        if self.project_wrapup.is_some() {
            let action = {
                let wrapup = self
                    .project_wrapup
                    .as_mut()
                    .expect("project wrap-up presence was checked");
                project_wrapup::show(ctx, wrapup, &palette)
            };
            match action {
                ProjectWrapUpAction::None => {}
                ProjectWrapUpAction::Close => self.project_wrapup = None,
                ProjectWrapUpAction::SaveNote(note) => self.save_project_wrapup_note(note),
            }
        }

        if self.confirm.is_some() {
            let result = {
                let confirm = self
                    .confirm
                    .as_mut()
                    .expect("confirmation presence was checked");
                confirm::show(ctx, confirm, &palette)
            };
            match result {
                ConfirmResult::None => {}
                ConfirmResult::Cancel => self.confirm = None,
                ConfirmResult::Confirm(action) => {
                    self.confirm = None;
                    match action {
                        confirm::ConfirmAction::DeleteTask(task_id) => self.delete_task(task_id),
                        confirm::ConfirmAction::DeleteTasks(task_ids) => {
                            self.delete_tasks(task_ids);
                        }
                        confirm::ConfirmAction::InstallUpdate => {
                            self.start_update_install(ctx);
                        }
                        confirm::ConfirmAction::RollbackUpdate => {
                            self.start_update_rollback(ctx);
                        }
                        confirm::ConfirmAction::RestoreBackup(path) => {
                            self.start_restore_backup(ctx, path);
                        }
                        confirm::ConfirmAction::DeleteGoal(goal_id) => {
                            self.delete_goal(goal_id);
                        }
                        confirm::ConfirmAction::DeleteMilestone(milestone_id) => {
                            self.delete_milestone(milestone_id);
                        }
                        confirm::ConfirmAction::DeleteCalendarEvent(event_id) => {
                            self.delete_event(event_id);
                        }
                        confirm::ConfirmAction::DeleteJournalEntry(entry_id) => {
                            self.delete_journal_entry(entry_id);
                        }
                        confirm::ConfirmAction::DeleteProject(project_id) => {
                            self.delete_project(project_id);
                        }
                        confirm::ConfirmAction::DeleteProjectMilestone(milestone_id) => {
                            self.delete_project_milestone(milestone_id);
                        }
                        confirm::ConfirmAction::DeleteRoutine(routine_id) => {
                            self.delete_routine(routine_id);
                        }
                        confirm::ConfirmAction::DeleteIngredient(ingredient_id) => {
                            self.delete_ingredient(ingredient_id);
                        }
                        confirm::ConfirmAction::DeleteRecipe(recipe_id) => {
                            self.delete_recipe(recipe_id);
                        }
                        confirm::ConfirmAction::DeleteSupplement(supplement_id) => {
                            self.delete_supplement(supplement_id);
                        }
                        confirm::ConfirmAction::DeleteMealSlot(slot_id) => {
                            self.delete_meal_slot(slot_id);
                        }
                        confirm::ConfirmAction::DeleteShoppingItem(item_id) => {
                            self.delete_shopping_item(item_id);
                        }
                        confirm::ConfirmAction::CookRecipe {
                            recipe_id,
                            servings,
                        } => {
                            self.cook_recipe(recipe_id, servings);
                        }
                        confirm::ConfirmAction::DeleteInventoryItem(item_id) => {
                            self.delete_inventory_item(item_id);
                        }
                        confirm::ConfirmAction::DeleteInventoryMaintenance(record_id) => {
                            self.delete_maintenance(record_id);
                        }
                        confirm::ConfirmAction::DeleteSavedTaskView(view_id) => {
                            self.delete_saved_view(view_id);
                        }
                        confirm::ConfirmAction::DeleteReminder(reminder_id) => {
                            self.delete_reminder(reminder_id);
                        }
                    }
                }
            }
        }

        if self.search.open {
            let modules = self.visible_modules();
            let action = search::show(ctx, &mut self.search, &modules, self.current_date, &palette);
            match action {
                SearchAction::None => {}
                SearchAction::Close => self.search.close(),
                SearchAction::Navigate(module_id) => {
                    self.search.close();
                    self.navigate_to(&module_id);
                }
                SearchAction::OpenTask(task_id) => {
                    self.search.close();
                    self.open_task(task_id);
                }
            }
        }
    }
}
