---
title: Git - CodeCraft
description: See what changed since your last commit, restore or stage changes, work with Git worktrees, and link to your Git hosting service.
---

# Git

CodeCraft shows what changed in your repository while you edit. To commit, switch branches, or look at the history, use Git on the command line or ask an [agent](./ai/agent-panel.md) to do it. CodeCraft notices changes made elsewhere immediately.

## Repository Activation

When a project is rooted at a git repository, or at a subdirectory of one, all repositories in it are active immediately.

When a project is not rooted at a repository (a home directory, a folder of projects), repositories directly inside the project root are also active immediately, and deeper ones activate when a file inside them is opened, in local and remote projects alike.

Inactive repositories are fully indexed and searchable; only git features wait for activation.

Setting [`file_scan_depth`](./reference/all-settings.md#file-scan-depth) to `0` turns deferred activation off: every discovered repository activates immediately.

## Status in the Project Panel

The [Project Panel](./project-panel.md) shows the names of new, modified, conflicting, and ignored files in different colors.

## Changes in the Editor

Colored bars in the gutter show added, modified, and deleted lines. Click one to see what the lines were before, and to stage or restore the change. To hide the bars, open the Settings Editor ({#kb codecraft::OpenSettings}), go to **Version Control > Git Gutter**, and set **Visibility** to "Hide".

| Action                                    | Keybinding                            |
| ----------------------------------------- | ------------------------------------- |
| {#action editor::GoToHunk}                | {#kb editor::GoToHunk}                |
| {#action editor::GoToPreviousHunk}        | {#kb editor::GoToPreviousHunk}        |
| {#action editor::ExpandAllDiffHunks}      | {#kb editor::ExpandAllDiffHunks}      |
| {#action editor::ToggleSelectedDiffHunks} | {#kb editor::ToggleSelectedDiffHunks} |
| {#action git::ToggleStaged}               | {#kb git::ToggleStaged}               |
| {#action git::StageAndNext}               | {#kb git::StageAndNext}               |
| {#action git::UnstageAndNext}             | {#kb git::UnstageAndNext}             |
| {#action git::Restore}                    | {#kb git::Restore}                    |
| {#action git::RestoreFile}                | {#kb git::RestoreFile}                |

Press `Escape` to collapse all expanded changes.

### Word Diff Highlighting

By default, CodeCraft highlights changed words within modified lines. To disable this, open the Settings Editor and go to **Languages & Tools > Miscellaneous**, then turn off **Word Diff Enabled**.

To disable word diff for specific languages only, add this to your settings.json:

```json [settings]
{
  "languages": {
    "Markdown": {
      "word_diff_enabled": false
    }
  }
}
```

## Git Worktrees

Git worktrees let you keep multiple checkouts of the same repository on disk at the same time.
This is useful when you want to work on more than one branch or task without stashing, rebuilding, or disturbing the files in your main checkout.

Open the worktree picker with the arrow beside the name of the project folder in the [Project Panel](./project-panel.md), or by running {#action git::Worktree}.
Search by worktree name or checked-out branch name to find an existing worktree.

From the picker, you can:

- Create a new linked worktree either from the current branch or default branch
- Type a name to create a named worktree or let CodeCraft automatically pick one for you
- Switch the current workspace to an existing worktree
- Open an existing worktree in a new window
- Delete linked worktrees that are not currently open in the project

New worktrees are created in detached HEAD state. This keeps CodeCraft from accidentally checking out the same branch in multiple worktrees.

The directory used for new worktrees is controlled by the `git.worktree_directory` setting.
By default, CodeCraft creates worktrees under `../worktrees` relative to the repository's working directory.
See [All Settings](./reference/all-settings.md#git-worktree-directory) for examples.

If your project contains multiple Git repositories, CodeCraft creates a linked worktree for each of them. Non-Git folders in the same project are included in the new workspace as-is.

### Setup Steps {#worktree-setup}

To run commands whenever CodeCraft creates a linked worktree, add a task with the `create_worktree` hook to `.codecraft/tasks.json` in the project, or to `tasks.json` in the directory of your settings:

```json [tasks]
[
  {
    "label": "Install dependencies",
    "command": "npm install",
    "cwd": "$CODECRAFT_WORKTREE_ROOT",
    "hooks": ["create_worktree"]
  }
]
```

The command runs in the background. `CODECRAFT_WORKTREE_ROOT` points at the new worktree and `CODECRAFT_MAIN_GIT_WORKTREE` at the original repository. CodeCraft shows an error if the command fails.

For agent-specific workflows, see [Worktree Isolation](./ai/parallel-agents.md#worktree-isolation).

## Git Integrations

CodeCraft integrates with popular Git hosting services to ensure that Git commit hashes and references to Issues, Pull Requests, and Merge Requests become clickable links.

CodeCraft currently supports links to the hosted versions of
[GitHub](https://github.com),
[GitLab](https://gitlab.com),
[Bitbucket](https://bitbucket.org),
[SourceHut](https://sr.ht),
[Tangled](https://tangled.org) and
[Codeberg](https://codeberg.org).

### Self-Hosted Instances

CodeCraft automatically identifies Git hosting providers by checking for keywords in your Git remote URL. For example, if your self-hosted URL contains `gitlab`, `gitea`, or other recognized provider names, CodeCraft will automatically register that hosting provider without any configuration needed.

However, if your self-hosted Git instance URL doesn't contain identifying keywords, you can manually configure CodeCraft to create clickable links to your instance by adding a `git_hosting_providers` setting so commit hashes and permalinks resolve to your domain:

```json [settings]
{
  "git_hosting_providers": [
    {
      "provider": "gitlab",
      "name": "Corp GitLab",
      "base_url": "https://git.example.corp"
    }
  ]
}
```

The `provider` field specifies which type of hosting service you're using. Supported `provider` values are `github`, `gitlab`, `bitbucket`, `gitea`, `forgejo`, `sourcehut`, `tangled`, and `gitiles`. The `name` is optional and used as a display name for your instance, and `base_url` is the root URL of your self-hosted server. For the `gitiles` provider, set `base_url` to the Gitiles browse root (e.g. `https://android.googlesource.com` or `https://git.example.com/plugins/gitiles`).

You can configure multiple custom providers if you work with several self-hosted instances.

### Permalinks

CodeCraft can open or copy a permanent link to a file or code selection on your Git hosting service.
These links are useful for sharing a specific line or range of lines in a file at a specific commit.

For the current selection in the editor, use {#action editor::CopyPermalinkToLine} or
{#action editor::OpenPermalinkToLine} from the [Command Palette](./command-palette.md)
(search for `permalink`), via [custom key bindings](./key-bindings.md#keymap-editor),
or by right-clicking and selecting **Copy Permalink to Line**.

From a file tab or the Project Panel, you can also **Open File Permalink** or **Copy File Permalink**
for the whole file (without a line selection).

## Git CLI Configuration

If you would like to also use CodeCraft for your [git commit message editor](https://git-scm.com/book/en/v2/Customizing-Git-Git-Configuration#_core_editor) when committing from the command line you can use `codecraft --wait`:

```sh
git config --global core.editor "codecraft --wait"
```

Or add the following to your shell environment (in `~/.zshrc`, `~/.bashrc`, etc):

```sh
export GIT_EDITOR="codecraft --wait"
```
