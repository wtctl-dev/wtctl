---
name: wtctl
description: Runs the app, its tests and its migrations in the environment that wtctl gives this git worktree, with its own databases, containers, ports and variables. Use it only in a project that has a `wtctl.yaml` or `wtctl.yml`, before you run, test, migrate or seed the app there, when a port or a database is taken, and to change that config or the hooks that set up each new worktree. Not for projects without such a file.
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
2. `wtctl attach` names each step of the project's hooks that it runs, such as `10-migrate.sh`. What a
   step has done, do not do again. A database that it created or rebuilt and that no step has filled is
   empty: run the project's migrations and seeds through wtctl, as in `wtctl exec npm run migrate`.

If a command says that no server is running, run `wtctl server start` and repeat the command. If it
says that the server has another version, run `wtctl server restart` and repeat it. Do both without
asking. Tell the user only if that fails.

## Work

- Run everything that needs the environment through wtctl, such as the app, its tests and its
  migrations: `wtctl exec npm test`. For a command line with `&&` or a variable in it, use
  `wtctl exec sh -c '...'`.
- `wtctl exec --variant test npm test` uses the values of the variant `test`, and
  `wtctl exec --namespace web npm test` those of the app `web`. The config says which there are.
  In the folder of an app other than the root one, always name the app like this. wtctl never takes it
  from the folder. An app that only this branch has counts once its config is on the base branch, or
  after `wtctl attach --config wtctl.yaml` at the root. Before that, wtctl does not know its folder.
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
- An environment can be suspended: its containers have stopped, and their data stays. When a database
  does not answer, `wtctl status` says whether that is why. Any `wtctl exec PROGRAM` starts them again by
  itself. For an app that is started without wtctl, run `wtctl attach`.
- Run `wtctl suspend` only when the user asks for it. Suspend other worktrees, with
  `wtctl suspend BRANCH` or `wtctl suspend --others`, only when the user names them or asks for all:
  other agents can be at work there, and would lose their databases.

## Work on something else beside this

- Stay in the worktree that you were started in, and use `wtctl attach` there.
- When the user asks for a further worktree, or for work that goes on beside this, run
  `wtctl lease BRANCH` for each piece of work, and not `git worktree add`. The command names the
  folder of a worktree that is on the branch and has an environment. Do the work in that folder, and
  run every command for it there.
- A new branch starts from the base branch, and `wtctl lease BRANCH --from OTHER` starts it from
  another one.
- When `wtctl lease BRANCH` fails with `pool_full`, the user has set how many worktrees there may be.
  Stop, show the user what `wtctl status --all` lists, and ask which one can be given back. Do not create
  one in another way, such as with `git worktree add`. Do not run `wtctl detach` in the worktree of another
  session on your own, because it deletes the databases there. Do not change the settings of the user.

## Change the config

1. Read `wtctl schema`. It describes every setting.
2. Edit the config, and run `wtctl validate`.
3. The config on the base branch stays in force until yours is merged. To try yours in this worktree,
   run `wtctl attach --config wtctl.yaml`. `wtctl attach --default-config` goes back.

A resource whose settings changed is created from scratch, without its data. So is a database whose server
is a service of such a resource.

## Hooks

Hooks are scripts of the project that wtctl runs, so that every new worktree is set up without you. When
the user wants that, such as each new database migrated and seeded, write a step.

- A step is a file in `.wtctl/hooks/HOOK/`, in the folder of its app, such as
  `.wtctl/hooks/after-create/10-migrate.sh`. Its name starts with two digits and a hyphen, and the steps
  run in the order of their names. The first line names the interpreter, and the file has to be
  executable. Commit it: every worktree runs the steps of its own branch.
- It runs in the folder of the app, with the same variables as `wtctl exec PROGRAM`. For those of a
  variant, call `wtctl exec --variant test npm run migrate` in the step.
- For an app other than the root one, always add its namespace, also inside its steps, as in
  `wtctl exec --namespace api --variant test npm run migrate`. Without it, that command fails.
- A new worktree has no installed dependencies. If a step needs them, list their folder under `copy` in
  the config, or install them in an earlier step.
- Choose the hook by what the step does:
  - `before-create`: write what a container needs to start. There is no new database yet.
  - `after-create`: migrate, seed, or restore a dump.
  - `before-destroy`: clean up, such as deleting a bucket that a step of `after-create` has made.
  - `after-destroy`: only delete files that containers have left, now that they have stopped. It has no
    variables of the app.

**Every step has to be safe to run twice.** The second run succeeds, and does not destroy data that
somebody has worked with. After a failure, `wtctl attach` starts again from the first step, and when one
database is rebuilt, the steps for the others run too. So:

- Migrate with a tool that records what it has run, and never with a command that resets the database.
- Seed only what is missing, as with `ON CONFLICT (email) DO NOTHING`. Do not delete or overwrite rows.
  Run a seed that empties its tables first, or that has no unique column to go by, only while the tables
  are empty, and in one transaction.
- Restore a dump only into an empty database and in one transaction, in a step before the migrations.
- Look before you create something, and let deleting succeed when the thing is gone already.
- Start a shell script with `set -eu`, and call `psql -X -v ON_ERROR_STOP=1`. Otherwise a failure can
  pass for success.
- In a destroy hook, do not delete what other worktrees use, such as a dump that they all restore.

Before you commit a step, run `wtctl validate`, and then the step twice, as in
`wtctl exec .wtctl/hooks/after-create/20-seed.sh`, or for the app `api`, in its folder,
`wtctl exec --namespace api .wtctl/hooks/after-create/20-seed.sh`. Both runs have to succeed, and a row that you change
in between has to stay as it is. Where the hooks have succeeded before, `wtctl attach` does not run a
step that is new, and running it by hand is how that worktree gets it. Where they have not, `wtctl status`
says that they are due, and `wtctl attach` runs them all. A step of a destroy hook really deletes:
afterwards, run the step that creates the thing again.

When a step fails, read what it printed, correct the cause, and try the step alone in the same way. Then
run `wtctl attach` or `wtctl detach --yes` again. Do not pass over it: use `wtctl attach --no-hooks` or
`wtctl detach --yes --no-hooks` only when the user agrees, also when a message names the flag.

## Finish

- Run `wtctl detach --yes` only when the user says that the task is finished. It deletes the databases
  and containers of this worktree, with their data. Commit your work first: a leased worktree goes back to be used again, and cannot
  be while it has uncommitted changes.
- Run `wtctl cleanup ID` only when the user asks for it.
- When `wtctl status` says that a newer wtctl is available, finish your task first. Then run `wtctl status`
  again, because another agent may have upgraded it meanwhile. If it still says so, tell the user once, and
  offer to run the command that it names. Never run it without a yes: for a moment, no agent on this
  machine has a server.

The help of a command has its details, as in `wtctl exec --help`. If wtctl is not installed, say so,
and do not run the app without it.
