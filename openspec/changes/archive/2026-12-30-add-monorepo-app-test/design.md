# Design

## Context

- `tests/apps.rs` runs one scenario with one app in two worktrees. An app is a folder in `tests/apps`, and the scenario takes the name of
  a worktree as the name of its suite.
- An experiment with the two apps in one repository, by hand and outside this one, went through all of what follows and passed.

## Goals / Non-Goals

**Goals:**

- One scenario for a repository with one app and for one with several.

**Non-Goals:**

- A second copy of the apps.

## Decisions

### 1. The repository is put together from the apps that are there

`tests/apps/monorepo` holds only what differs: the config and the Compose file at the root, the config of each app, and the migrate
step of `web`. The scenario first copies the app in Django to `apps/api` and the one in Express to `apps/web`, and then these files over
them.

The migrate step differs in one word. In a repository with several apps, `wtctl exec` in a step has to name the app, as the guide
"Hooks" says, so it is `wtctl exec --namespace web --variant test`.

*Instead:* a full copy of both apps. That would be a second lock file of 2,700 lines, and two places for every change.

### 2. One Postgres server at the root

The root namespace has the Compose file, and no variables. `api` and `web` have resources of the kind `postgres`, whose `server` has
the port `${root.resource.stack.ports.db}`. Many monorepos have one Compose file at the root, and this needs the most of wtctl: the
services of one namespace have to be there before the databases of two others.

*Instead:* the server of the shell for `api` and a Compose file for `web`, as the two apps have it now. Nothing would then connect the
namespaces but a port.

### 3. The scenario knows a repository and its apps

What belongs to the repository, such as how it is prepared and what each worktree gets, is separate from what belongs to an app: its
namespace, its folder, and how it is started and tested. The steps of the scenario go through all apps of both worktrees. For Django,
Phoenix and Express that is one app, without a namespace, at the root.

`wtctl exec --namespace` chooses the variables and not the folder, so the scenario starts each app in its own.

### 4. A suite is told its name

The suites name their notes and their files at the meeting after their folder. That is `api` in both worktrees, and a clash between
them would go unnoticed. So the scenario gives each suite its name in the variable `SUITE`, such as `one-api`, and the number of
suites that meet in `SUITES`. All three suites change in this way. Without the variables they run alone, as now.

### 5. The website asks its API

The scenario adds a note with its own name to each of the four apps. Then it runs a line of Node with the variables of `web`, which
fetches `API_URL`, in both worktrees, and each time it has to get the note of the `api` in the same worktree. This shows where the variable leads, and the app in Express needs no route that only this test would use.

### 6. After Ctrl-C

`scripts/test-apps.sh` could leave its folder in `/tmp` when it was interrupted while `npm ci` was at work, because npm goes on writing for
a moment. The test with Express had this before. The script now waits two seconds after a failure or an interruption before it deletes
the folder.

### 7. Platforms

Nothing differs from the test with Express: it needs Docker on Linux and macOS, about 1 GB in `/tmp`, and ends process groups, which
only Unix has.

## Risks / Trade-offs

- [A change to the app in Django or Express breaks the monorepo] → Both tests run with the same script, and the message names the app.
- [Four apps, four suites and two servers at once are slow on a small machine] → The waits allow a minute, and the experiment took a few
  seconds.
- [The scenario gets harder to read with loops over apps] → It stays one function that reads from top to bottom. The review is asked to
  look at that.
