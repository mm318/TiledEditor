//! Project-wide storage of the tasks CodeCraft runs on its own, such as the hooks for a newly created worktree.

use std::{path::PathBuf, sync::Arc};

use collections::{HashMap, HashSet};
use gpui::{App, AppContext as _, Entity};
use paths::task_file_name;
use settings::{InvalidSettingsError, parse_json_with_comments};
use task::{TaskHook, TaskTemplate};
use util::{ResultExt as _, rel_path::RelPath};
use worktree::WorktreeId;

use crate::task_store::TaskSettingsLocation;

/// Inventory tracks available tasks for a given project.
#[derive(Debug, Default)]
pub struct Inventory {
    global: HashMap<PathBuf, Vec<TaskTemplate>>,
    worktree: HashMap<WorktreeId, HashMap<Arc<RelPath>, Vec<TaskTemplate>>>,
}

impl Inventory {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::default())
    }

    /// Returns all task templates (worktree and global) that have at least one
    /// hook in the provided set.
    pub fn templates_with_hooks(
        &self,
        hooks: &HashSet<TaskHook>,
        worktree: WorktreeId,
    ) -> Vec<TaskTemplate> {
        self.worktree
            .get(&worktree)
            .into_iter()
            .flat_map(|directories| directories.values().flatten())
            .chain(self.global.values().flatten())
            .filter(|template| !template.hooks.is_disjoint(hooks))
            .cloned()
            .collect()
    }

    /// Updates in-memory task metadata from the JSON string given.
    /// Will fail if the JSON is not a valid array of objects, but will continue if any object will not parse into a [`TaskTemplate`].
    ///
    /// Global tasks are updated for no worktree provided, otherwise the worktree metadata for a given path will be updated.
    pub fn update_file_based_tasks(
        &mut self,
        location: TaskSettingsLocation<'_>,
        raw_tasks_json: Option<&str>,
    ) -> Result<(), InvalidSettingsError> {
        let raw_tasks = match parse_json_with_comments::<Vec<serde_json::Value>>(
            raw_tasks_json.unwrap_or("[]"),
        ) {
            Ok(tasks) => tasks,
            Err(e) => {
                return Err(InvalidSettingsError::Tasks {
                    path: match location {
                        TaskSettingsLocation::Global(path) => path.to_owned(),
                        TaskSettingsLocation::Worktree(settings_location) => {
                            settings_location.path.as_std_path().join(task_file_name())
                        }
                    },
                    message: format!("Failed to parse tasks file content as a JSON array: {e}"),
                });
            }
        };

        let mut validation_errors = Vec::new();
        let new_templates = raw_tasks.into_iter().filter_map(|raw_template| {
            let template = serde_json::from_value::<TaskTemplate>(raw_template).log_err()?;

            // Validate the variable names used in the `TaskTemplate`.
            let unknown_variables = template.unknown_variables();
            if !unknown_variables.is_empty() {
                let variables_list = unknown_variables
                    .iter()
                    .map(|variable| format!("${variable}"))
                    .collect::<Vec<_>>()
                    .join(", ");

                validation_errors.push(format!(
                    "Task '{}' uses unknown variables: {}",
                    template.label, variables_list
                ));

                // Skip this template, since it uses unknown variable names, but
                // continue processing others.
                return None;
            }

            Some(template)
        });

        let new_templates = new_templates.collect::<Vec<_>>();
        match location {
            TaskSettingsLocation::Global(path) => {
                self.global.insert(path.to_owned(), new_templates);
            }
            TaskSettingsLocation::Worktree(location) => {
                if new_templates.is_empty() {
                    if let Some(worktree_tasks) = self.worktree.get_mut(&location.worktree_id) {
                        worktree_tasks.remove(location.path);
                    }
                } else {
                    self.worktree
                        .entry(location.worktree_id)
                        .or_default()
                        .insert(Arc::from(location.path), new_templates);
                }
            }
        }

        if !validation_errors.is_empty() {
            return Err(InvalidSettingsError::Tasks {
                path: match &location {
                    TaskSettingsLocation::Global(path) => path.to_path_buf(),
                    TaskSettingsLocation::Worktree(location) => {
                        location.path.as_std_path().join(task_file_name())
                    }
                },
                message: validation_errors.join("\n"),
            });
        }

        Ok(())
    }
}
