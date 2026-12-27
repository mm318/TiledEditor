---
title: Rules (Replaced by Skills)
description: Rules have been replaced by Skills and Instructions in CodeCraft.
---

# Rules {#rules}

Rules have been replaced by [Skills](./skills.md) and [Instructions](./instructions.md).

Use [Skills](./skills.md) for reusable task instructions that can be invoked by name or selected by the model. Use [Instructions](./instructions.md) for always-on personal and project context.

## `.rules` Files {#rules-files}

Project `.rules` files remain supported as compatibility project instruction files. See [Instructions](./instructions.md#project-instructions).

Other instruction filenames are also supported for compatibility with other agents. The first matching file is used:

- `.rules`
- `.cursorrules`
- `.windsurfrules`
- `.clinerules`
- `.github/copilot-instructions.md`
- `AGENT.md`
- `AGENTS.md`
- `CLAUDE.md`
- `GEMINI.md`
