---
title: AI in CodeCraft
description: Understand CodeCraft's AI features, agent paths, model providers, and setup routes.
---

# AI

CodeCraft's AI docs are organized around three areas:

| Area         | Use it to choose                          | Examples                                                                |
| ------------ | ----------------------------------------- | ----------------------------------------------------------------------- |
| Agents       | How agentic work runs in CodeCraft        | CodeCraft Agent, External Agents, Terminal Threads                      |
| Model access | How CodeCraft connects to language models | API access, subscriptions, [gateways](./use-a-gateway.md), local models |
| Features     | Which AI workflow you want to use         | Agentic editing, inline edits                                           |

Start with [AI Quick Start](./quick-start.md) if you know what you want to do.

## Agent Paths {#agent-paths}

Agent paths decide how agentic work runs in CodeCraft.

- [CodeCraft Agent](./codecraft-agent.md): CodeCraft's native agent. It can use models configured through [LLM Providers](./llm-providers.md), including provider API keys, supported subscriptions, gateways, and [local models](./use-a-local-model.md). It also uses built-in tools, profiles, skills, instructions, and MCP servers.
- [External Agents](./external-agents.md): ACP-integrated agents that run through their own process and configuration.
- [Terminal Threads](./terminal-threads.md): terminal-backed threads for running an agent CLI or TUI directly in CodeCraft.

The [Threads Sidebar](./parallel-agents.md#threads-sidebar) is where you organize agent work. You can run multiple agent threads and Terminal Threads at once, each using a different agent and working against different projects.

See [Agents](./agents.md) for a comparison.

## Model Access {#model-access}

Model access controls which models power the CodeCraft Agent and other model-backed CodeCraft AI features. CodeCraft can use [provider API access](./use-api-access.md), subscription sign-in, gateways, and local models.

See [LLM Providers](./llm-providers.md) to choose a model access path.

## AI Features {#ai-features}

CodeCraft has several AI-powered workflows:

- [Agent Panel](./agent-panel.md): prompt agents, add context, review changes, and manage active threads.
- [Parallel Agents](./parallel-agents.md): run multiple threads across projects and worktrees.

## Configure AI {#configure-ai}

Use [AI Quick Start](./quick-start.md) to choose the right setup path, configure model access, add agents or MCP servers, control tools, and turn AI off.

For privacy and provider data boundaries, see [AI Privacy](./privacy-and-security.md).
