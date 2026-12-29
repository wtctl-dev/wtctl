# Design

## Context

- `add-app-tests` brings the scenario, the `/notes` that every app offers, and the suites that wait for each other. So far it looks for
  what is left only on the Postgres server of the shell.
- `tests/compose.rs` already finds and removes what a project has on the Docker engine.
- An experiment with Express 5, Prisma 7.10, Node 24 and Postgres 17 in Compose went through the scenario by hand and passed.

## Goals / Non-Goals

**Goals:**

- One app uses everything together that a project with Compose has: services, databases on them, hooks, copied dependencies and an env
  file.

**Non-Goals:**

- A second scenario for Compose.

## Decisions

### 1. Databases on the server of the Compose file

The config has the resource `stack` for the Compose file, and `dev` and `test` of the kind `postgres`, whose `server` has the port of
`stack`. This is how the README does it, and it needs wtctl to create the services first and remove the databases with them.

The Compose file publishes the fixed port 5432, as most do. Two worktrees would clash over it if wtctl did not replace it.

### 2. Prisma 7

Prisma 8 was released on 22 December 2026, and has other commands for migrations. Of the downloads of one week in December, 49 % were
Prisma 7, 33 % Prisma 6 and 3 % Prisma 8. The app uses 7.10, which is what users have. Moving it to 8 later concerns only the app.

### 3. `prisma migrate dev` is not part of the scenario

Prisma creates a database for a moment when a developer writes a migration. That was one reason to choose it. The experiment showed that
it works, with the role that wtctl creates. It is not in the test: each worktree has a server of its own, so two such databases never
meet, and `tests/postgres.rs` already checks that an app can create a database.

### 4. The hook also migrates the database of the tests

Neither Prisma nor the test runner of Node does it by itself. The step generates the client, migrates the database of the app, and then
that of the tests with `wtctl exec --variant test`, as the README shows.

### 5. The env file is all that the app has

`wtctl exec` gives the app its variables, and then nobody would notice a wrong `.env`. The scenario starts this app without `PORT` and
`DATABASE_URL`, so that it has to read them from the file. Its tests get theirs from `wtctl exec --variant test`, which count more.

### 6. Each app says where its services are

The scenario has to check at the end that nothing is left, and to clean up after a run that failed. Where to look differs: on the
Postgres server of the shell, or on the Docker engine. That is a trait with two implementations, and an app names the one it uses. The
one for Docker takes the helpers of `tests/compose.rs`, which move to a module that both files use.

### 7. npm

The app uses npm, which comes with Node. The links that it puts into `node_modules/.bin` are relative, so a copied folder works. `npm`
starts Node through a shell, so stopping the app has to end the whole process group, as `add-app-tests` already does.

Mix compiles by itself what is missing, so the scenario looks for that in its output. Here, nothing in a worktree installs anything, and
the hook fails when `node_modules/` was not copied.

### 8. Platforms

The test needs Docker on Linux and macOS. The runners of GitHub for macOS may not have it. There, the tests with Django and Phoenix can
run by their names, and this one is part of the test on a real Mac.

## Risks / Trade-offs

- [`node_modules` has 330 MB, and is there three times on ext4] → The run needs about 1 GB in `/tmp`, and frees it at the end. With `cargo test`, `TMPDIR` can
  name another folder.
- [A test that is interrupted does not clean up] → `scripts/test-apps.sh` removes its folder, and the Compose projects that ran in it.
  With `cargo test` alone, both stay.
- [The first run gets an image and the packages] → Later ones do not. `tests/compose.rs` uses the same image, `postgres:17-alpine`.
