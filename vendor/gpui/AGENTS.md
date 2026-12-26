# Working on GPUI

These are traps that past changes fell into. For how GPUI works, read the code
and `docs/`. For what we merge, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Public API and backends

- Implement a platform capability on every backend, or say in the PR which
  backends are left out and why. Say which platforms you did not test.
- When a bug lives in a dependency (wgpu, Swash, cosmic-text, ...), fix or
  report it upstream rather than working around it in GPUI. If GPUI needs a
  workaround until the upstream fix ships, link the upstream issue next to it.
- When renaming or removing public API, keep a deprecated alias for one
  release so applications can migrate. Every deprecation must specify
  `#[deprecated(since = "X.Y.Z", note = "use … instead")]`. Use the first
  release that ships the deprecation, not the removal version. For unreleased
  changes, use the planned next version and verify it at release time.
- Put platform-specific helpers in the platform crate, not in `gpui`.
- Add a [release note fragment](release_notes/README.md) for changes that
  applications using GPUI could notice: public API, behavior, observable bug
  fixes, platform support. Include nontrivial migration steps in the same
  fragment. Run `./script/release-notes check`.

## Platform backends

- When changing platform behavior, build or test on the affected target. A
  macOS workspace build can compile an empty Linux or Windows backend without
  checking the code you changed. Check `x11` and `wayland` independently when
  touching Linux feature gates.
- Never update `App` or a window synchronously from an OS callback. Win32 and
  AppKit re-enter window procedures and delegates while GPUI is already
  updating, which panics with a double borrow or deadlocks. Defer the work to
  the foreground executor.
- Don't make blocking OS calls on the foreground thread: XPC and notification
  services, modal dialogs, the credential store, and system font refreshes.
- Run work on GPUI's executors, not on threads from `std::thread`. Work that
  needs a thread of its own, such as blocking calls into a COM apartment, goes
  on `BackgroundExecutor::dedicated().name(..).spawn(..)`,
  which the test scheduler can drive.
- When code must pick an implementation for every target, write one
  `cfg_select!` with a `_` arm for the rest, not a run of `#[cfg]` blocks
  closed by a hand-written `not(any(...))`. `cfg_select!` takes the first
  matching arm, so adding a platform can't leave a target matching two blocks
  or none.
- Backends differ in which callbacks fire and when (for example, Wayland does
  not send a resize callback for every configure). Check each backend instead
  of assuming another backend's ordering.

## Unsafe code and FFI

- Don't trust OS nullability annotations. AppKit and Win32 APIs documented as
  non-null do return null; check before use.
- Memory passed to the OS by pointer must outlive every use the OS can make of
  it, not only the call.
- Structs shared with shaders must match the shader's layout on Metal, HLSL and
  WGSL, with no implicit padding.
- Write a `SAFETY` comment for each `unsafe` block. Don't mark a function
  `unsafe fn` only because its body contains `unsafe`.

## Rendering and caching

- Anything that changes what a cached view paints, such as inherited opacity,
  must be part of its reuse key and must be available in prepaint, where reuse
  is decided.
- Frame buffers that cached views index by recorded ranges are append-only.
  Removing or reordering entries makes reused ranges point at the wrong data.
- Atlas and texture lookups can miss after eviction or device loss. Handle the
  `None` instead of unwrapping.
- Callbacks and tasks stored on an entity capture `WeakEntity`, not `Entity`,
  so they don't keep it alive.

## Types and matching

- Match every variant of enums GPUI owns, especially ones each backend
  handles (events, cursor styles, window states). A `_` arm hides a new
  variant from the backends that need to handle it. Wildcards are fine on
  integers, strings, OS constants and other crates' enums.
- In `PartialEq`, `Hash`, and cache or reuse keys written by hand,
  destructure the struct (`let Foo { a, b, c } = self;`) so that adding a
  field fails to compile instead of leaving a stale cache.
- Don't pass identifiers or keys as bare `String`/`SharedString`; give them a
  newtype. Prefer an enum to a `bool` parameter when call sites would read
  as `foo(true, false)`.
- Parse platform and FFI input into precise types at the boundary rather
  than checking it and passing the raw value on.

## Tests and benchmarks

- Put `#[cfg(test)]` modules at the end of the file, after all non-test code,
  not between the items they test.
- When fixing a bug, write the regression test first and confirm it fails, then
  make the fix and confirm the test passes. Drive the real event sequence rather
  than calling the fixed function directly.
- A new test that passes has not yet shown that it checks anything. Break the
  code it covers by hand (invert a condition, drop a call, return early), watch
  the test fail, then revert. If it still passes, it is not exercising the
  branch you meant it to.
- In GPUI tests that drive `run_until_parked()`, use
  `cx.background_executor().timer(duration)` rather than `async_io::Timer::after` or `smol::Timer::after`.
  The test dispatcher needs to see the timer to advance the task.
- Use `cx.is_test()` for behavior that must differ under tests, not
  `cfg(feature = "test-support")`: applications may compile `test-support` into
  production builds. Gate test-only helpers with
  `cfg(any(test, feature = "test-support"))`.
- Never assert wall-clock durations in tests, and never sleep in a test to wait
  for, order or make time pass for other work. Wait on a channel, barrier or
  task, and advance the test scheduler's clock. Sleep only when real elapsed
  time is the behavior under test, such as a timeout or a profiler measuring a
  slow poll, and then assert only lower bounds, which a sleep always meets.
- Keep performance benchmarks on `bench-support`, not `test-support`. The
  deterministic test scheduler is not representative of the platform executor.
- The `gpui-test` and `gpui-bench` skills serve both work in this repository
  and applications built on GPUI, so keep details that only apply here out of
  them. Benchmark specifics for this repository go in
  `gpui-bench-contributing`, which agents load alongside `gpui-bench` here.
- `SCHEDULER_NONINTERACTIVE=1` suppresses the seed progress output of
  `gpui_scheduler::TestScheduler::many` in the `gpui_scheduler` crate's own
  tests. It does not affect `#[gpui::test]`.
- The browser gallery in `crates/gpui_platform_web/examples/hello_web` has its own Cargo
  workspace and toolchain. Test it from that directory; root workspace tests
  do not build or run the gallery.
- The gallery and `website/demos/counter` don't commit a `Cargo.lock`.
  `script/sync-lockfile <dir>` derives one from the root lockfile, so update
  only the root `Cargo.lock` when dependencies change.
