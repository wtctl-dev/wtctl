# Git workflow and releases

## Trunk-based development

- `main` is the trunk and the only long-lived branch. It is always kept in a
  state that can be released.
- Every change reaches `main` through a short-lived branch and a pull request.
  A branch lives for hours to a couple of days, is named after its OpenSpec
  change where it has one, and is deleted once merged.
- A large change lands as several small pull requests. Unfinished parts are
  merged dark: present in the code, but not yet reachable from the CLI.
- A longer-lived branch is an exception and needs a stated reason.

## Pull requests

- The maintainer reviews every pull request and merges it.
- Pull requests are squash-merged. History on `main` is linear, with one
  commit per pull request.
- A pull request title follows
  [Conventional Commits](https://www.conventionalcommits.org/), for example
  `feat: add port allocation`. The title becomes the commit message on `main`.
- Checks must pass before a pull request is merged.

## OpenSpec changes

- A change to what wtctl does goes up as one pull request. It holds the
  OpenSpec change, its implementation and its archive, so `main` never holds
  a change that is not built, and the specs and the code on `main` never
  disagree.
- The change is written first: proposal, spec changes, design and tasks. The
  maintainer approves it before any code is written.
- The change is committed only once it is approved, so the commit records the
  approval. That commit holds the change and nothing else, and comes before
  any code on the branch.
- If the work shows that the change must differ from what was approved, its
  artifacts are corrected in a later commit. The pull request then shows the
  difference.
- An OpenSpec change is kept small: one piece of behaviour that can be built
  and checked on its own. Work that needs more is split into several changes,
  and each names the changes it depends on.
- A pull request may hold one change or several. Changes designed together
  may be approved together, and are implemented and archived in dependency
  order.
- A change that does not alter behaviour, such as documentation, CI, a
  dependency bump or a refactor, is a single pull request with no OpenSpec
  change.

## Direct pushes to `main`

Pushing straight to `main` is a narrow exception.

- Only the maintainer may do it, by hand. Coding agents never push to `main`.
- It is only for changes that cannot affect behaviour: documentation, this
  constitution and typo fixes.
- It is never for source code, `Cargo.toml`, `Cargo.lock`, CI workflows, or
  anything under `openspec/`.
- The repository's initial commit is the one other direct push.

## Protecting `main`

- `main` requires a pull request and passing checks. Force pushes and deletion
  are blocked.
- The only way around the pull request rule is the direct push described
  above.

## Versions and releases

- wtctl follows [Semantic Versioning](https://semver.org/). It stays on `0.x`
  until the JSON output and error codes of the agent-facing commands are
  declared stable. That declaration is 1.0.
- Releases are made from `main`. A pull request bumps the version, and the
  merged commit is tagged `v` followed by the version in `Cargo.toml`, for
  example `v0.1.0`. There are no release branches.
- There is one release line. Only the latest release is supported, and
  nothing is backported to an older version.
- A bad release is fixed by a new release. Tags are never moved or deleted.
- A hotfix follows the same path as any other change.
