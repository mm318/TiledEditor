use super::SerializedWindowBounds;
use crate::{
    Pane, SerializableItemRegistry, Workspace, WorkspaceId, canvas::Camera,
    canvas_layout::GridBounds, item::ItemHandle, multi_workspace::SerializedProjectGroupState,
    path_list::PathList,
};
use anyhow::Result;
use collections::{HashSet, IndexSet};
use db::sqlez::{
    bindable::{Bind, Column, StaticColumnCount},
    statement::Statement,
};
use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window, WindowId};

use language::{Toolchain, ToolchainScope};
use project::{Project, ProjectGroupKey, bookmark_store::SerializedBookmark};
use remote::RemoteConnectionOptions;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    iter,
    path::{Path, PathBuf},
    sync::Arc,
};
use util::{ResultExt, path_list::SerializedPathList, paths::PathStyle};
use uuid::Uuid;

#[derive(
    Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Copy, serde::Serialize, serde::Deserialize,
)]
pub(crate) struct RemoteConnectionId(pub u64);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum RemoteConnectionKind {
    Ssh,
    Wsl,
    Docker,
}

#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub enum SerializedWorkspaceLocation {
    Local,
    Remote(RemoteConnectionOptions),
}

/// A workspace entry from a previous session, containing all the info needed
/// to restore it including which window it belonged to (for MultiWorkspace grouping).
#[derive(Debug, PartialEq, Clone)]
pub struct SessionWorkspace {
    pub workspace_id: WorkspaceId,
    pub location: SerializedWorkspaceLocation,
    pub paths: PathList,
    pub window_id: Option<WindowId>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SerializedProjectGroup {
    pub path_list: SerializedPathList,
    pub(crate) location: SerializedWorkspaceLocation,
    #[serde(default = "default_expanded")]
    pub expanded: bool,
}

fn default_expanded() -> bool {
    true
}

impl SerializedProjectGroup {
    pub fn from_group(key: &ProjectGroupKey, expanded: bool) -> Self {
        Self {
            path_list: key.path_list().serialize(),
            location: match key.host().cloned() {
                Some(host) => SerializedWorkspaceLocation::Remote(host),
                None => SerializedWorkspaceLocation::Local,
            },
            expanded,
        }
    }

    pub fn into_restored_state(self) -> SerializedProjectGroupState {
        let path_list = PathList::deserialize(&self.path_list);
        let host = match self.location {
            SerializedWorkspaceLocation::Local => None,
            SerializedWorkspaceLocation::Remote(opts) => Some(opts),
        };
        SerializedProjectGroupState {
            key: ProjectGroupKey::new(host, path_list),
            expanded: self.expanded,
        }
    }
}

impl From<SerializedProjectGroup> for ProjectGroupKey {
    fn from(value: SerializedProjectGroup) -> Self {
        value.into_restored_state().key
    }
}

/// Per-window state for a MultiWorkspace, persisted to KVP.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MultiWorkspaceState {
    pub active_workspace_id: Option<WorkspaceId>,
    pub sidebar_open: bool,
    #[serde(alias = "project_group_keys")]
    pub project_groups: Vec<SerializedProjectGroup>,
    #[serde(default)]
    pub sidebar_state: Option<String>,
}

/// The serialized state of a single MultiWorkspace window from a previous session:
/// the active workspace to restore plus window-level state (project group keys,
/// sidebar).
#[derive(Debug, Clone)]
pub struct SerializedMultiWorkspace {
    pub active_workspace: SessionWorkspace,
    pub state: MultiWorkspaceState,
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct SerializedWorkspace {
    pub(crate) id: WorkspaceId,
    pub(crate) location: SerializedWorkspaceLocation,
    pub(crate) paths: PathList,
    /// The workspace's main worktree paths at the time this workspace was saved.
    ///
    /// These paths are used for grouping, deduping, and display in recent-workspace
    /// UIs. They are not authoritative for reopening the workspace, because they may
    /// become stale if the repository layout changes after the save. Use `paths` when
    /// reopening the workspace.
    pub(crate) identity_paths: Option<PathList>,
    pub(crate) center: SerializedCenter,
    pub(crate) window_bounds: Option<SerializedWindowBounds>,
    pub(crate) display: Option<Uuid>,
    pub(crate) docks: DockStructure,
    pub(crate) session_id: Option<String>,
    pub(crate) bookmarks: BTreeMap<Arc<Path>, Vec<SerializedBookmark>>,
    pub(crate) user_toolchains: BTreeMap<ToolchainScope, IndexSet<Toolchain>>,
    pub(crate) recent_navigation_history: Vec<PathBuf>,
    pub(crate) window_id: Option<u64>,
    pub(crate) path_style: PathStyle,
}

#[derive(Debug, PartialEq, Clone, Default, Serialize, Deserialize)]
pub struct DockStructure {
    pub left: DockData,
    pub right: DockData,
}

impl RemoteConnectionKind {
    pub(crate) fn serialize(&self) -> &'static str {
        match self {
            RemoteConnectionKind::Ssh => "ssh",
            RemoteConnectionKind::Wsl => "wsl",
            RemoteConnectionKind::Docker => "docker",
        }
    }

    pub(crate) fn deserialize(text: &str) -> Option<Self> {
        match text {
            "ssh" => Some(Self::Ssh),
            "wsl" => Some(Self::Wsl),
            "docker" => Some(Self::Docker),
            _ => None,
        }
    }
}

impl Column for DockStructure {
    fn column(statement: &mut Statement, start_index: i32) -> Result<(Self, i32)> {
        let (left, next_index) = DockData::column(statement, start_index)?;
        let (right, next_index) = DockData::column(statement, next_index)?;
        Ok((DockStructure { left, right }, next_index))
    }
}

impl Bind for DockStructure {
    fn bind(&self, statement: &Statement, start_index: i32) -> Result<i32> {
        let next_index = statement.bind(&self.left, start_index)?;
        statement.bind(&self.right, next_index)
    }
}

#[derive(Debug, PartialEq, Clone, Default, Serialize, Deserialize)]
pub struct DockData {
    pub visible: bool,
    pub active_panel: Option<String>,
    pub zoom: bool,
}

impl Column for DockData {
    fn column(statement: &mut Statement, start_index: i32) -> Result<(Self, i32)> {
        let (visible, next_index) = Option::<bool>::column(statement, start_index)?;
        let (active_panel, next_index) = Option::<String>::column(statement, next_index)?;
        let (zoom, next_index) = Option::<bool>::column(statement, next_index)?;
        Ok((
            DockData {
                visible: visible.unwrap_or(false),
                active_panel,
                zoom: zoom.unwrap_or(false),
            },
            next_index,
        ))
    }
}

impl Bind for DockData {
    fn bind(&self, statement: &Statement, start_index: i32) -> Result<i32> {
        let next_index = statement.bind(&self.visible, start_index)?;
        let next_index = statement.bind(&self.active_panel, next_index)?;
        statement.bind(&self.zoom, next_index)
    }
}

/// What was open in the center of a workspace.
#[derive(Debug, Default, PartialEq, Clone)]
pub(crate) struct SerializedCenter {
    pub(crate) tabs: SerializedPane,
    /// The windows on the canvas by when they were last active, most recent last.
    pub(crate) windows: Vec<SerializedCanvasWindow>,
    pub(crate) camera: Camera,
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct SerializedCanvasWindow {
    pub(crate) bounds: GridBounds,
    pub(crate) pane: SerializedPane,
}

impl SerializedCenter {
    pub(crate) fn with_items_opened_while_restoring(mut self, opened: Self) -> Self {
        let opened_panes = || {
            let window_panes = opened.windows.iter().map(|window| &window.pane);
            iter::once(&opened.tabs).chain(window_panes)
        };
        let opened_item_ids = opened_panes()
            .flat_map(|pane| &pane.children)
            .map(|item| item.item_id)
            .collect::<HashSet<_>>();
        if opened_item_ids.is_empty() {
            return self;
        }
        let opened_pane_is_active = opened_panes().any(|pane| pane.active);

        let window_panes = self.windows.iter_mut().map(|window| &mut window.pane);
        for pane in iter::once(&mut self.tabs).chain(window_panes) {
            let replaced_pinned_items = pane
                .children
                .iter()
                .take(pane.pinned_count)
                .filter(|item| opened_item_ids.contains(&item.item_id))
                .count();
            pane.children
                .retain(|item| !opened_item_ids.contains(&item.item_id));
            pane.pinned_count -= replaced_pinned_items;
            pane.active &= !opened_pane_is_active;
        }
        self.windows
            .retain(|window| !window.pane.children.is_empty());

        // Either one of the newly opened tabs is active, or the canvas is.
        for item in &mut self.tabs.children {
            item.active = false;
        }
        self.tabs.children.extend(opened.tabs.children);
        self.tabs.active |= opened.tabs.active;
        self.windows.extend(opened.windows);
        self
    }

    /// Loads the items of the tabs, followed by those of each window.
    pub(crate) async fn deserialize_items(
        &self,
        project: &Entity<Project>,
        workspace_id: WorkspaceId,
        workspace: WeakEntity<Workspace>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Vec<Vec<Option<Box<dyn ItemHandle>>>>> {
        let window_panes = self.windows.iter().map(|window| &window.pane);
        let mut item_tasks = Vec::new();
        for pane in iter::once(&self.tabs).chain(window_panes) {
            item_tasks.push(pane.deserialize_items(
                project,
                workspace_id,
                workspace.clone(),
                cx,
            )?);
        }
        Ok(futures::future::join_all(item_tasks).await)
    }
}

pub(crate) fn add_saved_rows<T>(
    rows: &mut BTreeMap<Arc<Path>, Vec<T>>,
    saved_rows: BTreeMap<Arc<Path>, Vec<T>>,
    row: impl Fn(&T) -> u32,
) {
    for (path, saved_rows) in saved_rows {
        let rows = rows.entry(path).or_default();
        for saved_row in saved_rows {
            if !rows.iter().any(|existing| row(existing) == row(&saved_row)) {
                rows.push(saved_row);
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Default, Clone)]
pub struct SerializedPane {
    pub(crate) active: bool,
    pub(crate) children: Vec<SerializedItem>,
    pub(crate) pinned_count: usize,
}

impl SerializedPane {
    pub fn new(children: Vec<SerializedItem>, active: bool, pinned_count: usize) -> Self {
        SerializedPane {
            children,
            active,
            pinned_count,
        }
    }

    /// Starts loading the items. Those that can't be loaded become `None`.
    pub(crate) fn deserialize_items(
        &self,
        project: &Entity<Project>,
        workspace_id: WorkspaceId,
        workspace: WeakEntity<Workspace>,
        cx: &mut AsyncWindowContext,
    ) -> Result<impl Future<Output = Vec<Option<Box<dyn ItemHandle>>>> + use<>> {
        let item_tasks = cx.update(|window, cx| {
            self.children
                .iter()
                .map(|item| {
                    SerializableItemRegistry::deserialize(
                        &item.kind,
                        project.clone(),
                        workspace.clone(),
                        workspace_id,
                        item.item_id,
                        window,
                        cx,
                    )
                })
                .collect::<Vec<_>>()
        })?;
        Ok(async move {
            futures::future::join_all(item_tasks)
                .await
                .into_iter()
                .map(|item| item.log_err())
                .collect()
        })
    }

    /// Adds the loaded items to a pane, before those that were opened in it in the meantime.
    pub(crate) fn restore(
        &self,
        items: &[Option<Box<dyn ItemHandle>>],
        pane: &mut Pane,
        window: &mut Window,
        cx: &mut Context<Pane>,
    ) {
        let item_in_use = pane.active_item();

        // `items` keeps a `None` for every item that failed to deserialize, and those
        // are never added to the pane. Counting them would leave the pinned count
        // pointing past the pinned tabs and pin unpinned ones in their place. It's set
        // before adding the items so that `max_tabs` can't close the pinned ones.
        let pinned_count = items
            .iter()
            .take(self.pinned_count)
            .filter(|item| item.is_some())
            .count();
        pane.set_pinned_count(pane.pinned_count() + pinned_count);

        for (index, item) in items.iter().flatten().enumerate() {
            pane.restore_item(item.boxed_clone(), index, window, cx);
        }

        let item_at = |index: Option<usize>| items.get(index?)?.clone();
        let active_item = item_at(self.children.iter().position(|item| item.active));
        if let Some(active_item) = item_in_use.or(active_item)
            && let Some(index) = pane.index_for_item(active_item.as_ref())
        {
            pane.activate_item(index, false, false, window, cx);
        }

        if let Some(preview_item) = item_at(self.children.iter().position(|item| item.preview)) {
            pane.set_preview_item_id(Some(preview_item.item_id()), cx);
        }
    }
}

pub type PaneId = i64;
pub type ItemId = u64;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct SerializedItem {
    pub kind: Arc<str>,
    pub item_id: ItemId,
    pub active: bool,
    pub preview: bool,
}

impl SerializedItem {
    pub fn new(kind: impl AsRef<str>, item_id: ItemId, active: bool, preview: bool) -> Self {
        Self {
            kind: Arc::from(kind.as_ref()),
            item_id,
            active,
            preview,
        }
    }
}

#[cfg(test)]
impl Default for SerializedItem {
    fn default() -> Self {
        SerializedItem {
            kind: Arc::from("Terminal"),
            item_id: 100000,
            active: false,
            preview: false,
        }
    }
}

impl StaticColumnCount for SerializedItem {
    fn column_count() -> usize {
        4
    }
}
impl Bind for &SerializedItem {
    fn bind(&self, statement: &Statement, start_index: i32) -> Result<i32> {
        let next_index = statement.bind(&self.kind, start_index)?;
        let next_index = statement.bind(&self.item_id, next_index)?;
        let next_index = statement.bind(&self.active, next_index)?;
        statement.bind(&self.preview, next_index)
    }
}

impl Column for SerializedItem {
    fn column(statement: &mut Statement, start_index: i32) -> Result<(Self, i32)> {
        let (kind, next_index) = Arc::<str>::column(statement, start_index)?;
        let (item_id, next_index) = ItemId::column(statement, next_index)?;
        let (active, next_index) = bool::column(statement, next_index)?;
        let (preview, next_index) = bool::column(statement, next_index)?;
        Ok((
            SerializedItem {
                kind,
                item_id,
                active,
                preview,
            },
            next_index,
        ))
    }
}
