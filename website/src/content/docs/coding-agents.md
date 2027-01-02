---
title: Teach your coding agents
label: Coding agents
description: A skill and an instruction that teach your agents to use wtctl on their own.
summary: Teach your agents to use wtctl
group: Guides
order: 8
search:
  title: Run coding agents in parallel git worktrees
  description: Teach Claude Code, Codex, Gemini CLI, GitHub Copilot and others to give each git worktree its own ports and databases, with one skill.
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
- asks you to run `wtctl vault set` when a secret is missing, and never asks for the value itself;
- mentions a [newer wtctl](/docs/upgrade/#let-your-agent-do-it), and upgrades it only when you say yes.

You only have to [set up the repo](/docs/get-started/#set-up-your-repo) once, and commit the config. With
[hooks](/docs/hooks/), new databases are migrated and seeded without the agent.

## Tell every agent in the project

The skill is on your machine only. For everybody else who works on the repo, `wtctl init` adds a short instruction to
`AGENTS.md`, which most agents read in every session:

```text title="AGENTS.md"
<!-- wtctl:start -->
This project uses wtctl. In every worktree,
run `wtctl attach` before you run, test or
migrate the app, and run those commands
through `wtctl exec`. Use the wtctl skill if
you have it.
<!-- wtctl:end -->
```

Commit the file with your config. If you set up the repo with an older wtctl, run `wtctl init` once more to get the
instruction. Your config stays as it is.

You can edit the text between the two marks, and wtctl does not change it again. If you do not want it at all, use
`wtctl init --no-agent-instructions`.

Some agents need more:

- **Claude Code** reads `AGENTS.md` only when there is no `CLAUDE.md`. If your project has one, `wtctl init` adds the
  instruction there too, unless it imports `@AGENTS.md` or git ignores it. If you have a `CLAUDE.local.md`, write
  `@AGENTS.md` into it yourself.
- **Gemini CLI** reads `GEMINI.md`. The setting below makes it read `AGENTS.md` too.
- **Codex, Warp and Zed** skip `AGENTS.md` when there is a file that comes first for them: `AGENTS.override.md` for
  Codex, `WARP.md` for Warp, and older ones such as `.rules` and `.cursorrules` for Zed. Copy the instruction into that
  file.

```json title=".gemini/settings.json"
{
  "context": {
    "fileName": [
      "AGENTS.md",
      "GEMINI.md"
    ]
  }
}
```

If `AGENTS.md` is a link to a file such as `docs/AGENTS.md`, wtctl does not follow it. Copy the instruction into that
file.

## Attach before the agent starts

An agent can overlook an instruction. Claude Code, Codex, Cursor, OpenCode and Zed can run `wtctl attach` themselves, so
that the environment is there first. [Set up automatic attach](/docs/attach-automatically/)

## Know the limits

> **An agent can read the secrets of its worktree**
>
> It can also change the hooks, which run outside its own limits. Give it keys that are only for testing. [More about
> safety](/docs/safety/)

## Update or remove the skill

The server brings the skill up to date when it starts, and so after every [upgrade](/docs/upgrade/#upgrade). This
replaces the file, with changes that you made to it. To keep a version of your own, remove the line `generated-by` from it.

To remove the skill:

```console
$ wtctl skill remove --agents codex
$ wtctl skill remove --all
```
