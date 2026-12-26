pub mod askpass_modal;
pub mod created_worktrees;
pub mod notifications;
pub mod worktree_labels;
pub mod worktree_names;
pub mod worktree_picker;
pub mod worktree_service;

use gpui::{App, Context, Window};
use workspace::Workspace;

pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace.register_action(
            |workspace, action: &codecraft_actions::CreateWorktree, window, cx| {
                worktree_service::handle_create_worktree(workspace, action, window, None, cx);
            },
        );
        workspace.register_action(
            |workspace, action: &codecraft_actions::SwitchWorktree, window, cx| {
                worktree_service::handle_switch_worktree(workspace, action, window, None, cx);
            },
        );
        workspace.register_action(
            |workspace, action: &codecraft_actions::OpenWorktreeInNewWindow, window, cx| {
                worktree_picker::open_worktree_paths_in_new_window(
                    workspace,
                    vec![action.path.clone()],
                    window,
                    cx,
                );
            },
        );
        workspace.register_action(toggle_worktree_picker);
    })
    .detach();
}

fn toggle_worktree_picker(
    workspace: &mut Workspace,
    _: &codecraft_actions::git::Worktree,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let focused_dock = workspace.focused_dock_position(window, cx);
    let project = workspace.project().clone();
    let workspace_handle = workspace.weak_handle();
    workspace.toggle_modal(window, cx, |window, cx| {
        worktree_picker::WorktreePicker::new_modal(
            project,
            workspace_handle,
            focused_dock,
            window,
            cx,
        )
    });
}
