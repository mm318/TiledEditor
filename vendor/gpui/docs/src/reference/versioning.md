---
title: Versioning and Releases
description: Choose compatible GPUI crates and check for breaking changes.
---

# Versioning and Releases

Before you upgrade, check the [release notes](./release-notes.md) for changes
to APIs your app uses.
For changes that take more than a one-line fix, follow the
[Migration Guide](./migrations.md).
GPUI is pre-1.0, so releases can introduce breaking changes. When you look up
an API on [docs.rs](https://docs.rs/gpui), select the version in your
`Cargo.lock`. The link opens the latest release by default.

## Read a version number {#version-numbers}

Cargo versions have three parts: major, minor, and patch. Before 1.0, Cargo
treats different nonzero minor versions as incompatible. For example, `0.2`
in `Cargo.toml` allows `0.2.x` patches but not `0.3.0`.

## Upgrade a desktop app {#upgrade}

`gpui` defines types such as `App` and `Window`; `gpui_platform` returns an
application built for your OS. Upgrade these dependencies together using the
pair specified for the release. Mixing incompatible copies of `gpui` can give
you two distinct Rust types named `App` in the same build. Use `cargo tree -d`
to check for duplicate versions.

## Find a release {#releases}

Check [crates.io](https://crates.io/crates/gpui/versions) for published
versions. To see what the next release will contain, read the **Unreleased**
section of the [release notes](./release-notes.md).
After updating your lockfile, build and run your app on each platform you ship.
