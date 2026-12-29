# Design

## Context

- The tests in `tests/` run the compiled `wtctl` in a sandbox with a registry, a home folder and a `PATH` of its own. That `PATH`
  holds only `git` and what a test adds.
- `tests/postgres.rs` already finds and removes what a project has on the server, and `scripts/test-postgres.sh` already starts a
  server in Docker.
- `docs/constitution/rust.md` already reserves the feature `test-apps`.
- Experiments outside this repository, with Django 6.1, Phoenix 1.8 and Express with Prisma 7.10, went through the whole scenario by
  hand. They gave the facts that the decisions name.

## Goals / Non-Goals

**Goals:**

- A clash between two worktrees fails the test every time, and not only when the timing is bad.
- Another app is a folder and a few lines, not another scenario.

**Non-Goals:**

- Testing Django. The app has only what the scenario needs.
- Repeating what the tests of a single command check, such as wrong settings.

## Decisions

### 1. One scenario, and a folder for each app

`tests/apps/<name>/` holds the app with its `wtctl.yaml` and its hooks, as a user would commit them. `tests/apps.rs` holds the
scenario, and a test for each app that says how to start it and how to run its tests. `cargo test` can then run a single app by its
name.

Every app offers the same over HTTP, so that the scenario does not know the framework: `GET /notes` returns the notes, one on each
line, and `POST /notes` adds one.

The scenario copies the app to a new repository with a random project ID, so that two runs do not meet on the server, and what a
failed run leaves can be found and removed.

*Instead:* polished example apps for users. They would need care as documentation, and the guides already do that job. Real projects
from GitHub would be large, slow, and break without our doing.

### 2. The suites wait for each other

Two short suites that start together may still run one after the other, and then prove nothing. So each suite empties its table, adds a
note that names its own worktree, leaves a file in a folder that both know, and waits for the file of the other. Only then does it
check that its own note is there, and no other. If the other suite does not come within a minute, it fails.

Counting the notes is not enough. On a shared database, the second suite deletes the note of the first and adds its own, and both
count one. The experiment with Phoenix passed in this way although it shared a database. With a note for each worktree, at least one
of the two always fails.

The folder comes in the variable `MEETING`. Without it the suite does not wait, so that a person or an agent can run it alone. The
scenario checks that both files are there, because a suite that finds no tests, or does not wait, also succeeds.

The tasks check once with the finished app that a shared database makes the test fail. That is not kept as a test, because it tests the
scenario and not wtctl.

### 3. Django creates its test database itself

Django creates `test_<name of the app's database>` and deletes it after the run. The name of the app's database is unique, so that of
the test database is too. This needs nothing in the config.

Pointed at a database that wtctl made, as the guide advises, Django asks whether to delete it, and fails without a terminal. With
`--noinput` it deletes it at the end of the run, and the next `wtctl attach` does not bring it back. With `--keepdb` it works, but
every developer and agent would have to remember the flag.

So the app has no variant, and the guide is corrected. A second database from wtctl stays the advice for frameworks that use the one
they are given. `add-phoenix-app-test` covers that.

### 4. A hook installs the dependencies

The first step of `after-create` runs `uv sync --frozen`, which takes the lock file as it is, whatever index the person who runs the
test has set. A virtual environment holds absolute paths, so copying it from the main checkout is not a good habit to test. With a
warm cache, the step takes well under a second. The other apps test `copy`, which suits `node_modules` and compiled files.

### 5. The toolchain of the person who runs it

An app needs a shell and its toolchain. The scenario adds the `PATH` of the machine behind that of the sandbox, and gives the commands
the real home folder. Version managers such as asdf find their tools through it, and fail with another one. The caches of the package
managers are there too, so only the first run downloads. mise looks for its config where the sandbox has its own, so it is told the
real place. An app also names the variables that would lead its toolchain out of the worktree, such as `UV_PROJECT_ENVIRONMENT`. The
scenario removes them.

wtctl's own files stay in the sandbox, because the `XDG_` variables name their places. The server also keeps the home folder of the
sandbox, because it renews the installed copies of the skill in the home folder when it starts. The sandbox hides the programs of the
machine so that no test reaches the service manager. Only `wtctl server auto-start` does that, and the scenario does not use it.

### 6. Stopping an app

`uv` starts Python as a child, so ending the first process would leave the app running. The app gets a process group of its own, and
the whole group is ended. The shell around the app does this when its input ends, which also happens when the test fails or is
interrupted. Process groups are only on Unix, as are hooks with `#!/bin/sh`. On Windows, a job object would take their place.

### 7. How it is run

`test-apps` needs a Postgres server, `psql` and the toolchain of the app. Without one of them the test fails, and never skips.

`scripts/with-postgres.sh` starts the server and runs any command with it. `scripts/test-postgres.sh` and the new
`scripts/test-apps.sh` both call it, and the first is used as before.

On macOS and Linux alike, a server that runs natively also works, with `cargo test --features test-apps --test apps` and the `PG…`
variables of the shell. That matters for CI on macOS, where Docker may not be there.

The helpers of `tests/postgres.rs` that find and remove databases move to a module that both files use.

## Risks / Trade-offs

- [The first run needs the network] → Only behind the feature. The plain `cargo test` stays as it is.
- [The versions in the lock file age] → They are raised when there is a reason to. The test is about wtctl, not the newest Django.
- [The test runs on macOS for the first time only later] → It uses nothing of Linux alone, and is part of the macOS test before the
  release.
- [A slow machine makes the wait of the suites run out] → A minute is far more than the suites need, and the message says what
  happened.
