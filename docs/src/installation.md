---
title: Install CodeCraft - macOS, Linux, Windows
description: Download and install CodeCraft on macOS, Linux, or Windows. Includes Homebrew, direct download, and package manager options.
---

# Installing CodeCraft

## Download CodeCraft

### macOS

Get the latest stable builds via [the download page](https://zed.dev/download). If you want to download our preview build, you can find it on its [releases page](https://zed.dev/releases/preview). After the first manual installation, CodeCraft will periodically check for install updates.

You can also install CodeCraft stable via Homebrew:

```sh
brew install --cask codecraft
```

As well as CodeCraft preview:

```sh
brew install --cask codecraft@preview
```

### Windows

Get the latest stable builds via [the download page](https://zed.dev/download). If you want to download our preview build, you can find it on its [releases page](https://zed.dev/releases/preview). After the first manual installation, CodeCraft will periodically check for install updates.

Additionally, you can install CodeCraft using winget:

```sh
winget install -e --id CodeCraft.CodeCraft
```

### Linux

For most Linux users, the easiest way to install CodeCraft is through our installation script:

```sh
curl -f https://zed.dev/install.sh | sh
```

You can now optionally specify a **version** of CodeCraft to install using the `CODECRAFT_VERSION` environment variable:

```sh
# Install the latest stable version (default)
curl -f https://zed.dev/install.sh | sh

# Install a specific version
curl -f https://zed.dev/install.sh | CODECRAFT_VERSION=0.216.0 sh
```

To install the preview build, which receives updates about a week ahead of stable:

```sh
curl -f https://zed.dev/install.sh | CODECRAFT_CHANNEL=preview sh
```

This script supports `x86_64` and `AArch64`, as well as common Linux distributions: Ubuntu, Arch, Debian, RedHat, CentOS, Fedora, and more.

If CodeCraft is installed using this installation script, it can be uninstalled at any time by running the shell command `codecraft --uninstall`. The shell will then prompt you whether you'd like to keep your preferences or delete them. After making a choice, you should see a message that CodeCraft was successfully uninstalled.

If this script is insufficient for your use case, you run into problems running CodeCraft, or there are errors in uninstalling CodeCraft, please see our [Linux-specific documentation](./linux.md).

## System Requirements

### macOS

CodeCraft requires macOS 12.0 (Monterey) or later.

| Version            | Codename    | Apple Status   | CodeCraft Status          |
| ------------------ | ----------- | -------------- | ------------------- |
| macOS 27.x         | Golden Gate | Supported      | Supported           |
| macOS 26.x         | Tahoe       | Supported      | Supported           |
| macOS 15.x         | Sequoia     | Supported      | Supported           |
| macOS 14.x         | Sonoma      | EOL 2026-09-14 | Supported           |
| macOS 13.x         | Ventura     | EOL 2025-09-15 | Supported           |
| macOS 12.x (12.3+) | Monterey    | EOL 2024-09-16 | Supported           |
| macOS 12.0–12.2    | Monterey    | EOL 2024-09-16 | Partially Supported |

The macOS releases labelled "Partially Supported" (Monterey 12.0–12.2) do not support screen sharing via CodeCraft Collaboration.
Screen sharing uses [ScreenCaptureKit.framework](https://developer.apple.com/documentation/screencapturekit/), which is available on macOS 12.3 and newer.

Apple support status and EOL dates are from [endoflife.date](https://endoflife.date/macos).

#### Mac Hardware

CodeCraft supports machines with Intel (x86_64) or Apple (aarch64) processors that meet the above macOS requirements:

- MacBook Pro (Early 2015 and newer)
- MacBook Air (Early 2015 and newer)
- MacBook (Early 2016 and newer)
- Mac Mini (Late 2014 and newer)
- Mac Pro (Late 2013 or newer)
- iMac (Late 2015 and newer)
- iMac Pro (all models)
- Mac Studio (all models)

### Linux

CodeCraft supports 64-bit Intel/AMD (x86_64) and 64-bit Arm (aarch64) processors.

CodeCraft requires a Vulkan 1.3 driver and the following desktop portals:

- `org.freedesktop.portal.FileChooser`
- `org.freedesktop.portal.OpenURI`
- `org.freedesktop.portal.Secret` or `org.freedesktop.Secrets`

### Windows

CodeCraft supports the following Windows releases:
| Version | CodeCraft Status |
| ------------------------- | ------------------- |
| Windows 11, version 22H2 and later | Supported |
| Windows 10, version 1903 and later | Supported |

A 64-bit operating system is required to run CodeCraft.

#### Windows Hardware

CodeCraft supports machines with x64 (Intel, AMD) or Arm64 (Qualcomm) processors that meet the following requirements:

- Graphics: A GPU that supports DirectX 11 (most PCs from 2012+).
- Driver: Current NVIDIA/AMD/Intel/Qualcomm driver (not the Microsoft Basic Display Adapter).

### FreeBSD

Not yet available as an official download. Can be built [from source](./development/freebsd.md).

### Web

Not supported at this time. See our [Platform Support issue](https://github.com/zed-industries/zed/issues/5391).
