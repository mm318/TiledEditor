> [!IMPORTANT]
> Remove this line to confirm you've reviewed this PR before submitting.

# CodeCraft

CodeCraft is a code editor that lays files out on a zoomable canvas instead of in tabs.

It is a fork of [Zed](https://github.com/zed-industries/zed) and isn't affiliated with or endorsed by Zed Industries. The two can be installed and run side by side: CodeCraft has its own binary, settings, data, keychain entries and URL scheme.

### Building CodeCraft

- [Building CodeCraft for macOS](./docs/src/development/macos.md)
- [Building CodeCraft for Linux](./docs/src/development/linux.md)
- [Building CodeCraft for Windows](./docs/src/development/windows.md)

CodeCraft is developed and tested on Linux. The macOS and Windows code is inherited from Zed and untested.

### GPUI

CodeCraft carries its own copy of [GPUI](https://github.com/zed-industries/gpui) in [`vendor/gpui`](./vendor/gpui), which adds drawing parts of a window at their own scale and, on Linux, touchpad swipes and window icons on Wayland.

It is a Cargo workspace of its own. `./script/clippy` and the [tests on GitHub](./.github/workflows/run_tests.yml) check both workspaces. To test GPUI on your computer, run `cargo test --workspace` in `vendor/gpui`.

### Licensing

The source code is licensed primarily under GPL-3.0-or-later, with Apache-2.0 components where marked, as is Zed, whose authors hold the copyright of most of it.

License information for third party dependencies must be correctly provided. We use [`cargo-about`](https://github.com/EmbarkStudios/cargo-about) to comply with open source licenses. If it fails, check the following:

- Is it showing a `no license specified` error for a crate you've created? If so, add `publish = false` under `[package]` in your crate's Cargo.toml.
- Is the error `failed to satisfy license requirements` for a dependency? If so, first determine what license the project has and whether this system is sufficient to comply with this license's requirements. If you're unsure, ask a lawyer. Once you've verified that this system is acceptable add the license's SPDX identifier to the `accepted` array in `script/licenses/codecraft-licenses.toml`.
- Is `cargo-about` unable to find the license for a dependency? If so, add a clarification field at the end of `script/licenses/codecraft-licenses.toml`, as specified in the [cargo-about book](https://embarkstudios.github.io/cargo-about/cli/generate/config.html#crate-configuration).
