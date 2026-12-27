---
title: Code Completions - CodeCraft
description: CodeCraft's code completions from language servers. Configure autocomplete behavior, snippets, and documentation display.
---

# Completions

CodeCraft gets its completions from Language Servers (LSPs), which are automatically installed by CodeCraft or via [CodeCraft Language Extensions](languages.md).

## Language Server Code Completions {#code-completions}

When there is an appropriate language server available, CodeCraft will provide completions of variable names, functions, and other symbols in the current file. You can disable these by adding the following to your CodeCraft `settings.json` file:

```json [settings]
"show_completions_on_input": false
```

You can manually trigger completions with `ctrl-space` or by triggering the `editor::ShowCompletions` action from the command palette.

> Note: Using `ctrl-space` in CodeCraft requires disabling the macOS global shortcut.
> Open **System Settings** > **Keyboard** > **Keyboard Shortcut**s >
> **Input Sources** and uncheck **Select the previous input source**.

For more information, see:

- [Configuring Supported Languages](./configuring-languages.md)
- [List of CodeCraft Supported Languages](./languages.md)
