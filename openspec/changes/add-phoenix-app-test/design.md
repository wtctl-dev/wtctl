# Design

## Context

- `add-app-tests` brings the scenario, the `/notes` that every app offers, and the suites that wait for each other.
- An experiment with Phoenix 1.8, Ecto 3.13, Elixir 1.20 and Postgres 17 went through the scenario by hand and passed.

## Goals / Non-Goals

**Goals:**

- The app looks like one from `mix phx.new`, so that the test says something about real projects.

**Non-Goals:**

- Comparing the speed of a copy with that of an install.

## Decisions

### 1. The app comes from the generator

`mix phx.new` without HTML, assets, mailer and dashboard makes the app, and what the scenario does not need is removed. It keeps the
alias of Phoenix for `mix test`, which creates the database if it is missing, migrates it, and runs the tests. A database that is there
already is no problem for it.

One change is needed: `config/runtime.exs` uses `DATABASE_URL` in development and in tests too. The generator reads it only in
production.

### 2. The suite works outside the sandbox of Ecto

Ecto normally runs each test in a transaction that is rolled back. Two suites on one database would then not see each other, and the
scenario could not find a clash. The one test of the app uses `unboxed_run`, which commits.

### 3. The tests use the variant

The guide "Tests" shows a variant with a database of its own, and no app has tried it. So `mix test` runs with
`wtctl exec --variant test`.

The experiment also ran the suite without the flag, and it emptied the database of the app, because both read `DATABASE_URL`. That is
what the config says, and no fault of wtctl, but an agent will forget the flag one day. The guide gets a warning, and the safer way: a
variable `TEST_DATABASE_URL` that the test settings of the app read, and no variant for the database.

*Instead:* using the safer way in the app. Then nothing would test a variant with a real framework.

### 4. How the copy is checked

The scenario first gets the dependencies in the main checkout and compiles them, for development and for tests. In the experiment, a
worktree then attached in 0.9 seconds, against 17 seconds of compiling in the main checkout. Mix compiled the ten files of the app
again, because git had just written them, and none of the dependencies.

Mix prints a line that starts with `==>` for each dependency that it compiles. The test fails when the output of `wtctl attach` has
one. This is exact, where a time limit would depend on the machine.

The app says how it is prepared in the main checkout, which is new in the scenario. For Django, there is nothing to prepare. Mix has to
print such a line there, so that the test notices when a new version prints something else.

The scenario now takes only the files of an app that git tracks or does not ignore. Otherwise, what somebody has built in its folder
would be there already.

### 5. Platforms

The copy is a clone on macOS, XFS and Btrfs, and a full copy on ext4. The scenario passes with both, and Mix goes by the times and
contents of files, which wtctl keeps in both cases. The app has no native code, so it needs no compiler for C.

### 6. Temporary files

Mix leaves a lock file in the folder for temporary files for every folder that it builds in. The toolchains of the apps get the
sandbox as that folder. `scripts/test-apps.sh` puts the sandbox itself into a folder that it removes, because a test that is
interrupted does not remove its own, and with copied dependencies that is a lot. The folder is in `/tmp`: on macOS, the usual one has a
long path, and the socket of the server would not fit into the 104 bytes that a path may have there.

## Risks / Trade-offs

- [Hex and Rebar have to be installed for Mix] → The person who runs the test has them, as every Elixir developer does. The message of
  Mix says how to get them.
