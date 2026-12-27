---
title: Release Notes
description: "Guide to release notes for CodeCraft development."
---

# Release Notes

Whenever you open a pull request, the body is automatically populated based on this pull request template in `.github/pull_request_template.md`.

```md
...

Release Notes:

- N/A _or_ Added/Fixed/Improved ...
```

The `Release Notes` lines are the source of the release notes. Everything below the line is meant to be included, except in pull requests that use `N/A`.

## Guidelines for crafting your `Release Notes` line(s)

- A `Release Notes` line should only be written if the user can see or feel the difference in CodeCraft.
- A `Release Notes` line should be written such that a CodeCraft user can understand what the change is.
  Don't assume a user knows technical editor developer lingo; phrase your change in language they understand as a user of a text editor.
- If you want to include technical details about your pull request for other team members to see, do so above the `Release Notes` line.
- Changes to docs should be labeled as `N/A`.
- If your pull request adds/changes a setting or a keybinding, always mention that setting or keybinding.
  Don't make the user dig into docs or the pull request to find this information (although it should be included in docs as well).
- For pull requests that are reverts:
  - If the item being reverted **has already been shipped**, include a `Release Notes` line explaining why we reverted, as this is a breaking change.
- If the item being reverted **hasn't been shipped**, edit the original PR's `Release Notes` line to `N/A`; otherwise, it would still end up in the release notes.
