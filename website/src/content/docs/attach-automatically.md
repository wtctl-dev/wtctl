---
title: Attach new worktrees automatically
label: Automatic attach
description: Let your coding tool run wtctl attach when it creates a worktree.
summary: Attach as soon as a worktree exists
group: Guides
order: 9
search:
  title: Set up new git worktrees automatically
  description: Have Claude Code, Codex, Cursor, OpenCode or Zed give each new git worktree its ports, databases and containers before the agent starts.
---

With this guide, the environment of a new worktree is there before your agent starts. Your coding tool runs `wtctl
attach` by itself, so nothing depends on the agent remembering it.

You need a repo that is [set up for wtctl](/docs/get-started/#set-up-your-repo), and one of the tools below. For any
other tool, the [instruction in `AGENTS.md`](/docs/coding-agents/#tell-every-agent-in-the-project) does the job.

## Keep the server running

`wtctl attach` needs the server, and not every tool shows you that the command failed. Let the server start each time
you log in:

```console
$ wtctl server auto-start on
```

## Set up your tool

If one of these files exists already, add the entry to what is in it.

### Claude Code

```json title=".claude/settings.json"
{
  "hooks": {
    "SessionStart": [
      {
        "matcher": "startup",
        "hooks": [
          {
            "type": "command",
            "command": "wtctl attach"
          }
        ]
      }
    ]
  }
}
```

This runs at the start of each new session. A subagent that gets a worktree of its own starts no session, and follows
the instruction in `AGENTS.md` instead.

> **It also runs in your main checkout**
>
> A session there attaches the main checkout too. If your config has `env_files`, this replaces the `.env` that you
> wrote. [Move your values into the config or the vault](/docs/env-files/) first.

Do not use the hook `WorktreeCreate` for this. It takes the place of `git worktree add`, and would have to create the
worktree itself.

### Codex

In the settings of the desktop app, add a local environment for the project, with `wtctl attach` as its setup script.
Choose that environment when you start a chat in a worktree. The app keeps it in `.codex`, which you can commit.

### Cursor

```json title=".cursor/worktrees.json"
{
  "setup-worktree": [
    "wtctl attach"
  ]
}
```

### OpenCode

OpenCode keeps the command on your machine, for each project. Look up the ID of yours, and put it in place of `ID`:

```console
$ opencode api get /api/project
$ opencode api patch /api/project/ID --data '{"commands":{"start":"wtctl attach"}}'
```

### Zed

```json title=".zed/tasks.json"
[
  {
    "label": "wtctl attach",
    "command": "wtctl",
    "args": ["attach"],
    "cwd": "$ZED_WORKTREE_ROOT",
    "hooks": ["create_worktree"]
  }
]
```

## Check that it works

Let your tool create a worktree, and run this in it:

```console
$ wtctl status
```

It names the environment of the worktree. If there is none, run `wtctl attach` yourself to see what is wrong.

## Detach before the worktree is deleted

None of these tools removes the environment. When one deletes a worktree, its databases and containers stay. To avoid
that, save what you need, and run this in the worktree first:

```console
$ wtctl detach
```

If the worktree is gone already, find the environment that is left, and remove it by its ID:

```console
$ wtctl status --all
$ wtctl cleanup ID
```

Both delete the databases and containers with their data, and ask you first.
