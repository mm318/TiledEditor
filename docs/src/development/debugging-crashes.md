---
title: Debugging Crashes
description: "Guide to debugging crashes for CodeCraft development."
---

# Debugging Crashes

CodeCraft doesn't collect or upload crash reports. When it panics, the panic message and a backtrace are written to its [log](../troubleshooting.md#codecraft-log). When it crashes without a panic, start it from a shell or under a debugger to see what happened.

## Using a Debugger

If you can reproduce the crash consistently, use a debugger to inspect program state at the crash point.

For setup details, see [Using a debugger](./debuggers.md#debugging-panics-and-crashes).
