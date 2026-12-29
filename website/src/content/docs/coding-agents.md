---
title: Teach your coding agents
label: Coding agents
description: A skill that teaches your agents to use wtctl on their own.
summary: Teach your agents to use wtctl
group: Guides
order: 8
---

With this guide, your coding agents set up their own worktrees. You start several of them on one repo, and each works
with its own ports and databases, without a word from you about wtctl.

## Install the skill

A skill is a text that an agent reads when it needs it. Install the one of wtctl once on your machine. It then works in
every project:

```console
$ wtctl skill install
```

This shows a list in which you tick your agents. You can also name them:

```console
$ wtctl skill install --agents claude,codex
```

The names, by the folder in which these agents look for skills:

- **`~/.claude/skills`**: `claude`
- **`~/.agents/skills`**: `codex`, `copilot`, `gemini`, `antigravity`, `opencode`, `amp`, `goose`, `zed`, `warp`,
  `devin`
- **`~/.cline/skills`**: `cline`
- **`~/.kiro/skills`**: `kiro`

Agents that share a folder also share the skill. If yours is not in the list and reads `~/.agents/skills`, use the name
`other`.

## What your agent then does

In a project with a `wtctl.yaml`, an agent with the skill:

- gives its worktree an environment with `wtctl attach`, and starts the server if it is not running;
- runs the app, the tests and the migrations with `wtctl exec`;
- uses `wtctl lease` when you ask for work beside the current one;
- leaves the environment in place until you say that the task is finished;
- asks you to run `wtctl vault set` when a secret is missing, and never asks for the value itself.

You only have to [set up the repo](/docs/get-started/#set-up-your-repo) once, and commit the config. With
[hooks](/docs/hooks/), new databases are migrated and seeded without the agent.

## An agent without skills

Any agent that can run a command can use wtctl. Write this into the file with your instructions, such as `AGENTS.md`:

```text title="AGENTS.md"
Run `wtctl attach` before you start.
Run the app, its tests and its migrations
with `wtctl exec`, as in `wtctl exec npm test`.
```

## Know the limits

> **An agent can read the secrets of its worktree**
>
> It can also change the hooks, which run outside its own limits. Give it keys that are only for testing. [More about
> safety](/docs/safety/)

## Update or remove the skill

After an upgrade of wtctl, `wtctl server restart` also brings the skill up to date. This replaces the file, with changes
that you made to it. To keep a version of your own, remove the line `generated-by` from it.

To remove the skill:

```console
$ wtctl skill remove --agents codex
$ wtctl skill remove --all
```
