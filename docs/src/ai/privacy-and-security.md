---
title: AI Privacy - CodeCraft
description: Understand where CodeCraft sends AI prompts and code context, and which controls you have.
---

# AI Privacy

This page explains the privacy and trust boundaries for AI features in CodeCraft.

CodeCraft has no servers of its own that your prompts pass through. AI requests go straight from your machine to the model provider or agent you configured, and CodeCraft collects no telemetry, ratings, or training data. Your threads are stored on your machine only.

## AI Request Paths {#ai-request-paths}

| Path                                                         | Who handles model requests                              | What to know                                                                                                                                                                                                    |
| ------------------------------------------------------------ | ------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Provider API keys](./use-api-access.md)                     | The configured provider                                 | The provider handles requests under its own terms. Provider keys saved through CodeCraft are stored in the system keychain, not in `settings.json`.                                                             |
| [Existing subscriptions](./use-an-existing-subscription.md)  | The subscription provider                               | The provider handles requests under the subscription terms.                                                                                                                                                     |
| [Gateways](./use-a-gateway.md)                               | The configured gateway and upstream providers           | The gateway and upstream providers handle requests under their own terms.                                                                                                                                       |
| [Local models](./use-a-local-model.md)                       | The local server or self-hosted endpoint                | The local server handles requests according to how you configured that server.                                                                                                                                  |
| [External Agents](./external-agents.md)                      | The External Agent and its configured providers         | The External Agent handles model requests under its own terms. Tool and MCP behavior depends on agent and ACP configuration.                                                                                    |
| [Terminal Threads](./terminal-threads.md)                    | The CLI or TUI running in the terminal                  | The CLI or TUI owns its auth, model routing, tools, instructions, MCP configuration, and data handling.                                                                                                         |
| [Agent tools](./tools.md), [MCP](./mcp.md), and integrations | CodeCraft, configured MCP servers, and external systems | Tools can read, edit, search, run commands, fetch URLs, or call external systems depending on [profile](./agent-profiles.md), MCP server, and [tool permission](./tool-permissions.md) settings.                |
| Project trust and instructions                               | CodeCraft and the trusted worktree                      | Project-local [instructions](./instructions.md) and [skills](./skills.md) are loaded from [trusted worktrees](../worktree-trust.md). External Agents and Terminal Threads may read their own instruction files. |

Check your provider's terms to learn how long it retains prompts and whether it trains on them.

## Turn AI Off {#turn-ai-off}

See [AI Quick Start](./quick-start.md#turn-ai-off).
