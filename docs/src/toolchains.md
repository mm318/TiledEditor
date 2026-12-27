---
title: Toolchains
description: "CodeCraft projects offer a dedicated UI for toolchain selection, which lets you pick a set of tools for working with a given language in a current project."
---

# Toolchains

CodeCraft projects include a toolchain selector that lets you choose the tools used for a language in the current project.

For example, in Python projects, virtual environments define dependencies and interpreter paths. Language servers need that environment to analyze your code correctly.
With the toolchain selector, you can pick the right virtual environment from a dropdown instead of configuring language server paths manually.

You can even select different toolchains for different subprojects within your CodeCraft project. A definition of a subproject is language-specific.

In [remote projects](./remote-development.md), you can use the toolchain selector to control the active toolchain on the SSH host.

## Why do we need toolchains?

The active toolchain is used when launching language servers. Without the correct toolchain, language servers may fail to resolve dependencies, and features like "Go to Definition" or "Code Completions" may not work.

## Selecting toolchains

The active toolchain (if there is one) is shown on the right in the title bar of the file's window. Click it to open the toolchain selector, or run the command palette action ({#action toolchain::Select}).

CodeCraft will automatically infer a set of toolchains to choose from based on the project you're working with. A default will also be selected on your behalf on a best-effort basis when you open a project for the first time.

Toolchain selection applies to the current subproject, which may be your whole project or just one part of it. In a monorepo, for example, you might choose a different toolchain for each subproject.

## Adding toolchains manually

If automatic detection does not suffice for you, you can add toolchains manually. To do that, click on the "Add toolchain" button in the toolchain selector. From there you can provide a path to a toolchain and set a name of your liking for it.
