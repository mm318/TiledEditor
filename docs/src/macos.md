---
title: CodeCraft on macOS
description: "CodeCraft is developed primarily on macOS, making it a first-class platform with full feature support."
---

# CodeCraft on macOS

CodeCraft is developed primarily on macOS, making it a first-class platform with full feature support.

## Installing CodeCraft

Download CodeCraft from the [download page](https://zed.dev/download). The download is a `.dmg` file—open it and drag CodeCraft to your Applications folder.

For the preview build, which receives updates about a week ahead of stable, visit the [preview releases page](https://zed.dev/releases/preview).

After installation, CodeCraft checks for updates automatically and prompts you when a new version is available.

### Homebrew

You can also install CodeCraft using Homebrew:

```sh
brew install --cask codecraft
```

For the preview version:

```sh
brew install --cask codecraft@preview
```

### Building from Source

To build CodeCraft from source, see the [macOS development documentation](./development/macos.md).

## System Requirements

- macOS 12.0 (Monterey) or later
- Apple Silicon (M1/M2/M3/M4) or Intel processor

CodeCraft uses Metal for GPU-accelerated rendering, which is available on all supported macOS versions.

## Installing the CLI

CodeCraft includes a command-line tool for opening files and projects from Terminal. To install it:

1. Open CodeCraft
2. Open the command palette with `Cmd+Shift+P`
3. Run {#action cli::InstallCliBinary}

This creates a `codecraft` command in `/usr/local/bin`. You can then open files and folders:

```sh
codecraft .                    # Open current folder
codecraft file.txt             # Open a file
codecraft project/ file.txt    # Open a folder and a file
```

See the [CLI Reference](./reference/cli.md) for all available options.

## Uninstall

1. Quit CodeCraft if it's running
2. Drag CodeCraft from Applications to the Trash
3. Optionally, remove your settings and extensions:

```sh
rm -rf ~/.config/codecraft
rm -rf ~/Library/Application\ Support/CodeCraft
rm -rf ~/Library/Caches/CodeCraft
rm -rf ~/Library/Logs/CodeCraft
rm -rf ~/Library/Saved\ Application\ State/dev.codecraft.CodeCraft.savedState
```

If you installed the CLI, remove it with:

```sh
rm /usr/local/bin/codecraft
```

## Troubleshooting

### CodeCraft won't open or shows "damaged" warning

If macOS reports that CodeCraft is damaged or can't be opened, it's likely a Gatekeeper issue. Try:

1. Right-click (or Control-click) on CodeCraft in Applications
2. Select "Open" from the context menu
3. Click "Open" in the dialog that appears

This tells macOS to trust the application.

If that doesn't work, remove the quarantine attribute:

```sh
xattr -cr /Applications/CodeCraft.app
```

### CLI command not found

If the `codecraft` command isn't available after installation:

1. Check that `/usr/local/bin` is in your PATH
2. Try reinstalling the CLI via {#action cli::InstallCliBinary} in the command palette
3. Open a new terminal window to reload your PATH

### Can't install CLI {#cant-install-cli}

{#action cli::InstallCliBinary} writes a `codecraft` symlink to `/usr/local/bin`, which requires administrator privileges. If your macOS account isn't in the `admin` group, CodeCraft can't create that symlink and will report that it can't install the CLI automatically.

Instead, you can add an alias pointing to the `cli` binary bundled inside the app. The path depends on where CodeCraft is installed:

```sh
# Default install (CodeCraft in /Applications)
alias codecraft="/Applications/CodeCraft.app/Contents/MacOS/cli"

# User install (CodeCraft in ~/Applications)
alias codecraft="$HOME/Applications/CodeCraft.app/Contents/MacOS/cli"

# Preview build (CodeCraft Preview in ~/Applications)
alias codecraft="$HOME/Applications/CodeCraft Preview.app/Contents/MacOS/cli"
```

Add the line that matches your install to your shell configuration file. Use `~/.zshrc` for Zsh (the default on modern macOS) or `~/.bashrc` for Bash.

After you restart your shell, you will be able to use `codecraft` from your terminal:

```sh
codecraft .              # Open current folder
codecraft file.txt       # Open a file
```

### GPU or rendering issues

CodeCraft uses Metal for rendering. If you experience graphical glitches:

1. Ensure macOS is up to date
2. Restart your Mac to reset the GPU state
3. Check Activity Monitor for GPU pressure from other apps

### High memory or CPU usage

If CodeCraft uses more resources than expected:

1. Check for runaway language servers in the terminal output ({#action codecraft::OpenLog})
2. Try disabling extensions one by one to identify conflicts
3. For large projects, consider using [project settings](./reference/all-settings.md#file-scan-exclusions) to exclude unnecessary folders from indexing

For additional help, see the [Troubleshooting guide](./troubleshooting.md) or visit the [CodeCraft Discord](https://discord.gg/codecraft-community).
