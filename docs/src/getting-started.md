---
title: Getting Started with CodeCraft
description: Get started with CodeCraft, the fast open-source code editor. Essential commands, environment setup, and navigation basics.
---

# Getting Started

CodeCraft is an open-source code editor with built-in AI tools that shows your files as windows on a [canvas](./canvas.md).

This guide covers the essential commands, environment setup, and navigation basics.

## Quick Start

### Welcome Page

When you open CodeCraft without a folder, you see the welcome page in place of the canvas. It offers quick actions to open a folder or view documentation, and goes away once you open a folder or file.

### 1. Open a Project

Open a folder from the command line:

```sh
codecraft ~/projects/my-app
```

Or use `Cmd+O` (macOS) / `Ctrl+O` (Linux/Windows) to open a folder from within CodeCraft.

By default, new projects open in your current window's threads sidebar. To open in a new window instead, use `codecraft -n ~/projects/my-app` or press `Cmd+Enter` when selecting from Open Recent. See [Windows & Projects](./windows-and-projects.md) for more details.

### 2. Learn the Essential Commands

| Action          | macOS         | Linux/Windows  |
| --------------- | ------------- | -------------- |
| Command palette | `Cmd+Shift+P` | `Ctrl+Shift+P` |
| Go to file      | `Cmd+P`       | `Ctrl+P`       |
| Go to symbol    | `Cmd+Shift+O` | `Ctrl+Shift+O` |
| Find in project | `Cmd+Shift+F` | `Ctrl+Shift+F` |
| Open settings   | `Cmd+,`       | `Ctrl+,`       |

The [command palette](./command-palette.md) (`Cmd+Shift+P`) is your gateway to every action in CodeCraft. If you forget a shortcut, search for it there.

### Panel Layout

The [Agent Panel](./ai/agent-panel.md) and Threads Sidebar are on the left, and the [Project Panel](./project-panel.md) is on the right with a minimap of the [canvas](./canvas.md) below it.

### 3. Configure Your Editor

Open the Settings Editor with `Cmd+,` (macOS) or `Ctrl+,` (Linux/Windows). Search for any setting and change it directly.

Common first changes:

- **Theme**: Press `Cmd+K Cmd+T` (macOS) or `Ctrl+K Ctrl+T` (Linux/Windows) to open the theme selector
- **Font**: Search for [`buffer_font_family`](./reference/all-settings.md#buffer-font-family) in Settings
- **Format on save**: Search for `format_on_save` and set to `on`

### 4. Set Up Your Language

CodeCraft includes built-in support for many languages. For others, install the extension:

1. Open Extensions with `Cmd+Shift+X` (macOS) or `Ctrl+Shift+X` (Linux/Windows)
2. Search for your language
3. Click Install

See [Languages](./languages.md) for language-specific setup instructions.

### 5. Try AI Features

CodeCraft includes built-in AI assistance. Open the Agent Panel with `Cmd+Shift+A` (macOS) or `Ctrl+Shift+A` (Linux/Windows) to start a conversation.

See [AI Overview](./ai/overview.md) to configure providers and learn what's possible.

## Coming from Another Editor?

You can enable familiar keybindings:

- **Vim**: Enable `vim_mode` in settings. See [Vim Mode](./vim.md).
- **Helix**: Enable `helix_mode` in settings. See [Helix Mode](./helix.md).

## Join the Community

CodeCraft is open source. Join us on GitHub or in Discord to contribute code, report bugs, or suggest features.

- [Discord](https://discord.com/invite/zedindustries)
- [GitHub Discussions](https://github.com/zed-industries/zed/discussions)
