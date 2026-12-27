use std::process::ExitStatus;

use anyhow::{Context as _, Result};
use collections::HashSet;
use gpui::{Context, Task, TaskExt};
use project::{WorktreeId, trusted_worktrees::TrustedWorktrees};
use task::{SpawnInTerminal, TaskContext, TaskHook, TaskTemplate, TaskVariables, VariableName};
use ui::Window;

use crate::Workspace;

impl Workspace {
    /// Runs a task to completion in the background. A failure is shown with the end of the
    /// task's output, since there is no terminal to look at.
    fn run_task(&mut self, task: SpawnInTerminal, cx: &mut Context<Self>) -> Task<Result<()>> {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(runner) = self.test_task_runner.as_ref() {
            return Task::ready(check_task_status(&task.label, runner(&task), String::new()));
        }

        let label = task.label.clone();
        let terminal = self
            .project
            .update(cx, |project, cx| project.spawn_task(&task, cx));
        cx.spawn(async move |_, cx| {
            let terminal = terminal.await?;
            let status = terminal
                .read_with(cx, |terminal, cx| terminal.wait_for_completed_task(cx))
                .await
                .context("the command was stopped");
            let output = terminal.read_with(cx, |terminal, _| terminal.get_content());
            check_task_status(&label, status, output)
        })
    }

    pub fn run_create_worktree_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.project().clone();
        let hooks = HashSet::from_iter([TaskHook::CreateWorktree]);
        let worktree_store = project.read(cx).worktree_store();
        let mut worktrees: Vec<_> = project.read(cx).worktrees(cx).collect();
        if let Some(trusted_worktrees) = TrustedWorktrees::try_get_global(cx) {
            worktrees.retain(|worktree| {
                let worktree_id = worktree.read(cx).id();
                trusted_worktrees.update(cx, |trusted_worktrees, cx| {
                    trusted_worktrees.can_trust(&worktree_store, worktree_id, cx)
                })
            });
        }

        let worktree_tasks: Vec<(WorktreeId, TaskContext, Vec<TaskTemplate>)> = {
            let project = project.read(cx);
            let inventory = project.task_store().read(cx).task_inventory().clone();

            let git_store = project.git_store().read(cx);

            let mut worktree_tasks = Vec::new();
            for worktree in worktrees {
                let worktree = worktree.read(cx);
                let worktree_id = worktree.id();
                let worktree_abs_path = worktree.abs_path();

                let templates = inventory.read(cx).templates_with_hooks(&hooks, worktree_id);

                if templates.is_empty() {
                    continue;
                }

                let mut task_variables = TaskVariables::default();
                task_variables.insert(
                    VariableName::WorktreeRoot,
                    worktree_abs_path.to_string_lossy().into_owned(),
                );

                if let Some(path) = git_store.original_repo_path_for_worktree(worktree_id, cx) {
                    task_variables.insert(
                        VariableName::MainGitWorktree,
                        path.to_string_lossy().into_owned(),
                    );
                }

                let task_context = TaskContext {
                    cwd: Some(worktree_abs_path.to_path_buf()),
                    task_variables,
                    project_env: Default::default(),
                };

                worktree_tasks.push((worktree_id, task_context, templates));
            }
            worktree_tasks
        };

        if worktree_tasks.is_empty() {
            return;
        }

        let task = cx.spawn_in(window, async move |workspace, cx| {
            let mut tasks = Vec::new();
            for (worktree_id, task_context, templates) in worktree_tasks {
                let id_base = format!("worktree_setup_{worktree_id}");

                tasks.push(cx.spawn({
                    let workspace = workspace.clone();
                    async move |cx| {
                        for task_template in templates {
                            let Some(resolved) =
                                task_template.resolve_task(&id_base, &task_context)
                            else {
                                continue;
                            };

                            let result = workspace
                                .update(cx, |workspace, cx| {
                                    workspace.run_task(resolved.resolved, cx)
                                })?
                                .await;
                            if let Err(error) = result {
                                log::error!("Git worktree setup task failed: {error:#}");
                                workspace
                                    .update(cx, |workspace, cx| workspace.show_error(error, cx))?;
                                break;
                            }
                        }
                        anyhow::Ok(())
                    }
                }));
            }

            futures::future::join_all(tasks).await;
            anyhow::Ok(())
        });
        task.detach_and_log_err(cx);
    }
}

const TASK_ERROR_OUTPUT_LINES: usize = 10;

fn check_task_status(label: &str, status: Result<ExitStatus>, output: String) -> Result<()> {
    let status = status.with_context(|| format!("Failed to run {label:?}"))?;
    if status.success() {
        return Ok(());
    }
    let lines = output.trim_end().lines().collect::<Vec<_>>();
    let last_lines = &lines[lines.len().saturating_sub(TASK_ERROR_OUTPUT_LINES)..];
    anyhow::bail!("{label:?} failed with {status}\n{}", last_lines.join("\n"))
}
