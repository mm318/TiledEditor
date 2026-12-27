---
title: Install CodeCraft - Linux, macOS, Windows
description: Build and install CodeCraft from source on Linux, macOS, or Windows.
---

# Installing CodeCraft

CodeCraft has no published builds or packages yet, so you build it from source. It can be installed and run next to Zed: it has its own binary, settings, and data.

- [Building CodeCraft for Linux](./development/linux.md)
- [Building CodeCraft for macOS](./development/macos.md)
- [Building CodeCraft for Windows](./development/windows.md)
- [Building CodeCraft for FreeBSD](./development/freebsd.md)

On Linux, this builds CodeCraft and installs it into `~/.local`:

```sh
script/linux
script/install-linux
```

`codecraft --uninstall` removes it again. See [Uninstall](./uninstall.md) for details.

CodeCraft is developed and tested on Linux. The macOS and Windows code is inherited from Zed and untested.

## System Requirements

### macOS

CodeCraft requires macOS 12.0 (Monterey) or later.

| Version    | Codename    | Apple Status   | CodeCraft Status |
| ---------- | ----------- | -------------- | ---------------- |
| macOS 27.x | Golden Gate | Supported      | Supported        |
| macOS 26.x | Tahoe       | Supported      | Supported        |
| macOS 15.x | Sequoia     | Supported      | Supported        |
| macOS 14.x | Sonoma      | EOL 2026-09-14 | Supported        |
| macOS 13.x | Ventura     | EOL 2025-09-15 | Supported        |
| macOS 12.x | Monterey    | EOL 2024-09-16 | Supported        |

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

See [Building CodeCraft for FreeBSD](./development/freebsd.md).

### Web

Not supported.
