use std::path::Path;

use gpui::{App, Context, Entity};
use settings::{InvalidSettingsError, SettingsLocation};

use crate::Inventory;

pub struct TaskStore {
    task_inventory: Entity<Inventory>,
}

#[derive(Debug)]
pub enum TaskSettingsLocation<'a> {
    Global(&'a Path),
    Worktree(SettingsLocation<'a>),
}

impl TaskStore {
    pub fn new(cx: &mut App) -> Self {
        Self {
            task_inventory: Inventory::new(cx),
        }
    }

    pub fn task_inventory(&self) -> &Entity<Inventory> {
        &self.task_inventory
    }

    pub(super) fn update_user_tasks(
        &self,
        location: TaskSettingsLocation<'_>,
        raw_tasks_json: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<(), InvalidSettingsError> {
        let raw_tasks_json = raw_tasks_json
            .map(|json| json.trim())
            .filter(|json| !json.is_empty());

        self.task_inventory.update(cx, |inventory, _| {
            inventory.update_file_based_tasks(location, raw_tasks_json)
        })
    }
}
