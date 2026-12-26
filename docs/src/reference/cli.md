---
title: CLI Reference
description: "Reference for CodeCraft's command-line interface (CLI), including opening files and directories, integrating with tools, and controlling CodeCraft from scripts."
---

# CLI Reference

Use CodeCraft's command-line interface (CLI) to open files and directories, integrate with other tools, and control CodeCraft from scripts.

## Installation

**macOS:** Run the {#action cli::InstallCliBinary} command from the command palette ({#kb command_palette::Toggle}) to install the `codecraft` CLI to `/usr/local/bin/codecraft`.

**Linux:** The CLI is included with CodeCraft packages. The binary name may vary by distribution (commonly `codecraft` or `zeditor`).

**Windows:** The CLI is included with CodeCraft. Add CodeCraft's installation directory to your PATH, or use the full path to `codecraft.exe`.

## Usage

```sh
codecraft [OPTIONS] [PATHS]...
```

## Opening Files and Directories

Open a file:

```sh
codecraft myfile.txt
```

Open a directory as a workspace:

```sh
codecraft ~/projects/myproject
```

Open multiple files or directories:

```sh
codecraft file1.txt file2.txt ~/projects/myproject
```

Open a file at a specific line and column:

```sh
codecraft myfile.txt:42        # Open at line 42
codecraft myfile.txt:42:10     # Open at line 42, column 10
```

## Options

### `-w`, `--wait`

Wait for all opened files to be closed before the CLI exits. When opening a directory, waits until the window is closed.

This is useful for integrating CodeCraft with tools that expect an editor to block until editing is complete (e.g., `git commit`):

```sh
export EDITOR="codecraft --wait"
git commit  # Opens CodeCraft and waits for you to close the commit message file
```

### `-n`, `--new`

Open paths in a new workspace window, even if the paths are already open in an existing window:

```sh
codecraft -n ~/projects/myproject
```

### `-a`, `--add`

Add paths to an existing project, preferring a matching project and then the
focused window's active local project. Open a new window if no local project is
open:

```sh
codecraft -a newfile.txt
```

### `-r`, `--reuse`

Reuse an existing window, replacing its current workspace with the new paths:

```sh
codecraft -r ~/projects/different-project
```

### `-e`, `--existing`

Open paths in an existing CodeCraft window instead of creating a new one:

```sh
codecraft -e myfile.txt
```

By default (without `-n`, `-a`, `-r`, or `-e`), directories open in the current window's sidebar. You can change this default with the `cli_default_open_behavior` setting. See [Windows & Projects](../windows-and-projects.md) for more details.

### `--diff <OLD_PATH> <NEW_PATH>`

Open a diff view comparing two files. Can be specified multiple times:

```sh
codecraft --diff file1.txt file2.txt
codecraft --diff old.rs new.rs --diff old2.rs new2.rs
```

### `--foreground`

Run CodeCraft in the foreground, keeping the terminal attached. Useful for debugging:

```sh
codecraft --foreground
```

### `--user-data-dir <DIR>`

Use a custom directory for all user data (database, extensions, logs) instead of the default location:

```sh
codecraft --user-data-dir ~/.codecraft-custom
```

Default locations:

- **macOS:** `~/Library/Application Support/CodeCraft`
- **Linux:** `$XDG_DATA_HOME/codecraft` (typically `~/.local/share/codecraft`)
- **Windows:** `%LOCALAPPDATA%\CodeCraft`

### `-v`, `--version`

Print CodeCraft's version and exit:

```sh
codecraft --version
```

### `--completions <SHELL>`

Generate shell completions for the `codecraft` CLI:

#### Bash

Add to `~/.bashrc`:

```bash
eval "$(codecraft --completions bash)"
```

#### Elvish

Add to `~/.config/elvish/rc.elv`:

```elvish
set edit:completion:arg-completer[codecraft] = { |@args|
    eval (codecraft --completions elvish | slurp)
    $edit:completion:arg-completer[codecraft] $@args
}
```

#### Fish

Add to `~/.config/fish/config.fish`:

```fish
codecraft --completions fish | source
```

#### Nushell

Add to `~/.config/nushell/config.nu`:

```nu
mkdir ($nu.data-dir | path join "vendor/autoload")
^codecraft --completions nushell | save --force ($nu.data-dir | path join "vendor/autoload/codecraft.nu")
```

#### Powershell

Add to `$PROFILE`:

```powershell
(&codecraft --completions powershell) | Out-String | Invoke-Expression
```

#### Zsh

Add to `~/.zshrc`:

```zsh
eval "$(codecraft --completions zsh)"
```

### `--uninstall`

Uninstall CodeCraft and remove all related files (macOS and Linux only):

```sh
codecraft --uninstall
```

### `--codecraft <PATH>`

Specify a custom path to the CodeCraft application or binary:

```sh
codecraft --codecraft /path/to/CodeCraft.app myfile.txt
```

## Reading from Standard Input

Read content from stdin by passing `-` as the path:

```sh
echo "Hello, World!" | codecraft -
cat myfile.txt | codecraft -
ps aux | codecraft -
```

This creates a temporary file with the stdin content and opens it in CodeCraft.

## URL Handling

The CLI can open `codecraft://`, `file://`, and `ssh://` URLs:

```sh
codecraft codecraft://settings
codecraft file:///Users/whatever/.zshrc
codecraft ssh://me@example.com/abs/path
codecraft ssh://me@example.com:/abs/path
codecraft ssh://me@example.com/~/project
codecraft ssh://me@example.com:~/project
```

## Using CodeCraft as Your Default Editor

Set CodeCraft as your default editor for Git and other tools:

```sh
export EDITOR="codecraft --wait"
export VISUAL="codecraft --wait"
```

Add these lines to your shell configuration file (e.g., `~/.bashrc`, `~/.zshrc`).

## macOS: Switching Release Channels

On macOS, you can launch a specific release channel by passing the channel name as the first argument:

```sh
codecraft --stable myfile.txt
codecraft --preview myfile.txt
codecraft --nightly myfile.txt
```

## WSL Integration (Windows)

On Windows, the CLI supports opening paths from WSL distributions. This is handled automatically when launching CodeCraft from within WSL.

## Exit Codes

| Code | Meaning                           |
| ---- | --------------------------------- |
| `0`  | Success                           |
| `1`  | Error (details printed to stderr) |

When using `--wait`, the exit code reflects whether the files were saved before closing.
