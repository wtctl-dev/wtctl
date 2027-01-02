---
title: Commands
description: Every command of wtctl, and when to use it.
group: Reference
order: 1
search:
  title: Every command of the wtctl CLI
  description: What each wtctl command does and when to use it, from attach, exec and detach to lease, suspend, vault and server, with examples.
---

This page says what each command is for. `--help` has every option of the version that you have installed, as in `wtctl
attach --help`. With `--json`, a command prints its result as one JSON document, for scripts and agents.

## Every day

### `wtctl attach`

Gives the current worktree an environment. Run it again after a change to the config, or when containers have stopped.

- `--config <file>` makes this worktree use another config, such as one with changes to try out. `--default-config` goes
  back.
- `--no-hooks` runs no hooks this time.
- `--override` gives a copy of an attached worktree an environment of its own.

### `wtctl exec`

Runs a program with the variables of the environment:

```console
$ wtctl exec npm test
$ wtctl exec --variant test npm test
$ wtctl exec --namespace web npm test
$ wtctl exec sh -c 'psql "$DATABASE_URL"'
```

`--variant` uses other values, such as those for tests. `--namespace` names the app in a repo with
[several](/docs/namespaces/). Without it, wtctl uses the app at the root, and stops when you are in the folder of
another one. The program runs in the current folder.

### `wtctl shell`

Opens your shell with the variables. It takes `--variant` and `--namespace` too.

### `wtctl env`

Prints the variables with their values, also those that are secret. It takes `--variant` and `--namespace` too.

### `wtctl status`

Shows the environment of the current worktree. `wtctl status --all` shows every worktree of the project, and the
environments that are left over from deleted ones. Without `--all`, it also says when there is a [newer
version](/docs/upgrade/#see-whether-there-is-a-newer-version) of wtctl.

### `wtctl detach`

Removes the environment of the current worktree. **This deletes its databases, its containers and their data.** It lists
what goes, and asks first. `--yes` skips the question, and `--no-hooks` skips the hooks.

A worktree from `wtctl lease` is then free for the next task. Any other worktree stays as it is.

## Now and then

### `wtctl lease`

Gets you another worktree, on the branch that you name and with an environment. It uses one that you have given back, or
creates one when none is free.

```console
$ wtctl lease login-page
$ wtctl lease login-page --from release-2
```

[More about reusing worktrees](/docs/reuse-worktrees/)

### `wtctl suspend`

Stops the containers of an environment to save memory, and keeps their data. The next `wtctl attach` or `wtctl exec`
starts them again. You can name the branch of another worktree, or use `--others` for all but the current one. [More
about suspending](/docs/docker-compose/#stop-what-you-do-not-need-right-now)

### `wtctl rotate`

Replaces generated values, such as ports and passwords, with new ones. Name a variable to replace only that one. Restart
your app afterwards.

### `wtctl cleanup`

Removes environments by their IDs, such as those of worktrees that you deleted. `wtctl status --all` shows the IDs. It
asks first, and runs no hooks.

## Set up a project

### `wtctl init`

Creates `wtctl.yaml` and the folders for hooks at the root of the worktree. `--base-branch <name>` names the base branch
when wtctl cannot tell.

It also adds an [instruction for coding agents](/docs/coding-agents/#tell-every-agent-in-the-project) to `AGENTS.md`,
and to a `CLAUDE.md` that does not import it. `--no-agent-instructions` leaves these files alone. If there is a config
already, wtctl keeps it and only adds the instruction where it is missing.

### `wtctl validate`

Checks the config and the hooks in the current worktree, and prints every problem with its line. Run it before you
commit a change.

### `wtctl schema`

Prints the JSON Schema of the config, which describes every setting of the installed version.

### `wtctl vault`

Keeps secrets that must not be in the config, such as API keys. The config refers to one as `${vault.STRIPE_KEY}`.

```console
$ wtctl vault set STRIPE_KEY
$ wtctl vault list
$ wtctl vault remove STRIPE_KEY
```

`wtctl vault set` without a name asks for every value that is missing. With `--environment`, a value belongs only to the
current worktree. `list` prints names, and never values.

## Set up your machine

### `wtctl server`

`wtctl server start` starts the server in the background. Without `start`, it runs in your terminal until you stop it.

- `wtctl server status` says whether it is running, and where its files are. It also says when there is a [newer
  version](/docs/upgrade/#see-whether-there-is-a-newer-version).
- `wtctl server stop` stops it. Your databases and containers go on.
- `wtctl server restart` replaces it with one of the version that you have. The [install script](/docs/upgrade/) does that
  by itself.
- `wtctl server environments` lists the environments of every project on the machine.
- `wtctl server auto-start on` starts it whenever you log in, and `off` ends that.

### `wtctl skill`

Teaches your coding agents to use wtctl. `wtctl skill install` shows a list of agents to choose from. `wtctl skill
remove --all` takes the skill away again, and `--agents codex` in place of `--all` only for that one.

### `wtctl version`

Prints the version that you have.

### `wtctl help`

Lists the commands, or explains one, as in `wtctl help attach`.
