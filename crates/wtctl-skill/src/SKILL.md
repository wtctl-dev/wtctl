---
name: wtctl
description: Runs the app, its tests and its migrations in the environment that wtctl gives this git worktree, with its own databases, containers, ports and variables. Use it only in a project that has a `wtctl.yaml` or `wtctl.yml`, before you run, test, migrate or seed the app there, when a port or a database is taken, and to change that config. Not for projects without such a file.
metadata:
  generated-by: wtctl
---

<!-- wtctl writes this file and replaces it after an upgrade. Your changes would be lost. To keep a
version of your own, remove the line `generated-by`. -->

# wtctl

wtctl gives every git worktree an environment of its own: databases, containers, ports and variables. Other
worktrees have theirs, so you can work beside other agents without a clash.

## Start

1. Run `wtctl status`. If the worktree has no environment, run `wtctl attach`.
2. If `wtctl attach` created or rebuilt a database, it is empty. Run the project's migrations and
   seeds through wtctl, as in `wtctl exec npm run migrate`.

If a command says that no server is running, run `wtctl server start` and repeat the command. If it
says that the server has another version, run `wtctl server restart` and repeat it. Do both without
asking. Tell the user only if that fails.

## Work

- Run everything that needs the environment through wtctl, such as the app, its tests and its
  migrations: `wtctl exec npm test`. For a command line with `&&` or a variable in it, use
  `wtctl exec sh -c '...'`.
- `wtctl exec --variant test npm test` uses the values of the variant `test`, and
  `wtctl exec --namespace web npm test` those of the app `web`. The config says which there are.
- `wtctl env` prints the variables. They can hold secrets, so do not repeat them to the user.
- Take ports, names of databases and addresses from the variables. Never write one into the code, and
  never copy one or an env file from another worktree.
- When a command of wtctl fails, do what its message says. Pass its warnings on to the user.
- When a value of the vault is missing, ask the user to run `wtctl vault set NAME`. Never ask for the
  value itself.

## Containers

When the config has a resource of the kind `compose`, wtctl runs the services of that Compose file for
this worktree.

- Start them with `wtctl attach`, never with `docker compose up`, which would take the ports and names
  of another worktree. Run it again when a service does not answer, because its container may have
  stopped, and after a change to the Compose file. The data stays.
- Do not remove them with `docker compose down`. That can delete volumes of the user.
- When a service fails and the config sets `COMPOSE_PROJECT_NAME`, read its logs with
  `wtctl exec docker compose logs SERVICE`. Otherwise use the command that `wtctl attach` names.

## Work on something else beside this

- Stay in the worktree that you were started in, and use `wtctl attach` there.
- When the user asks for a further worktree, or for work that goes on beside this, run
  `wtctl lease BRANCH` for each piece of work, and not `git worktree add`. The command names the
  folder of a worktree that is on the branch and has an environment. Do the work in that folder, and
  run every command for it there.
- A new branch starts from the base branch, and `wtctl lease BRANCH --from OTHER` starts it from
  another one.

## Change the config

1. Read `wtctl schema`. It describes every setting.
2. Edit the config, and run `wtctl validate`.
3. The config on the base branch stays in force until yours is merged. To try yours in this worktree,
   run `wtctl attach --config wtctl.yaml`. `wtctl attach --default-config` goes back.

A resource whose settings changed is created from scratch, without its data.

## Finish

- Run `wtctl detach --yes` only when the user says that the task is finished. It deletes the databases
  and containers of this worktree, with their data. Commit your work first: a leased worktree goes back to be used again, and cannot
  be while it has uncommitted changes.
- Run `wtctl cleanup ID` only when the user asks for it.

The help of a command has its details, as in `wtctl exec --help`. If wtctl is not installed, say so,
and do not run the app without it.
