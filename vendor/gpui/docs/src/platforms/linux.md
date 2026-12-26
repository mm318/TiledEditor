---
title: Linux and FreeBSD
description: Build and run GPUI apps on Linux and FreeBSD with Wayland or X11.
---

# Linux and FreeBSD

Linux and FreeBSD share the same GPUI backends. Install the system packages
for your OS and enable Wayland, X11, or both.

## Supported versions {#supported-versions}

Use the [latest stable Rust](../installation.md#requirements) and a graphics
driver that provides a compatible Vulkan or OpenGL adapter.

If you distribute a binary, test it on the oldest systems you plan to support.
GPUI doesn't specify a minimum Linux distribution or FreeBSD release.

## System dependencies {#system-dependencies}

Install native build tools, Fontconfig, libraries for both backends, and the
Vulkan loader. Install your GPU's driver separately.

### Debian and Ubuntu (apt) {#apt}

```sh
sudo apt update
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1
```

### Fedora (dnf) {#dnf}

```sh
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader
```

### Arch Linux (pacman) {#pacman}

```sh
sudo pacman -Syu --needed gcc pkgconf fontconfig \
  wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

### FreeBSD (pkg) {#freebsd}

Use the compiler in the FreeBSD base system. Install `pkgconf`, `fontconfig`,
`wayland`, `libxkbcommon`, `libxcb`, and `vulkan-loader` with `pkg`.

## `gpui_platform` features {#gpui-platform-features}

Enable at least one of these `gpui_platform` features in `Cargo.toml` to open a
window. Neither is enabled by default.

- `wayland` connects to a Wayland compositor.
- `x11` connects to an X server, including XWayland when available.

Enable both to support either backend. Each brings in the renderer and text
system, so you don't need `font-kit` on Linux or FreeBSD.

## Platform notes {#platform-notes}

- Run your app from a graphical session. With both backends enabled, GPUI
  selects Wayland when `WAYLAND_DISPLAY` is set and nonempty. Otherwise, it
  selects X11 when `DISPLAY` is set and nonempty. If the selected display is
  unreachable, GPUI does not retry with the other backend.
- Use a Wayland compositor that supports `xdg-shell`. Features such as
  fractional scaling need additional protocols that not all compositors support.
- For native file dialogs, install `xdg-desktop-portal` and a portal backend with
  a file chooser for your desktop session. A basic GPUI window doesn't need a
  portal.

## Troubleshooting {#troubleshooting}

- [No window opens](../troubleshooting.md#no-linux-window)
- [The linker can't find a Linux library](../troubleshooting.md#linux-link-errors)
