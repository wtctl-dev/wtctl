# Maintaining wtctl

Practical notes for maintainers: how the principles in the
[constitution](constitution/README.md) are applied day to day. The
constitution says what the rules are. This file says how to carry them out,
and it changes whenever the tooling does.

## GitHub repository settings

The repository is [wtctl-dev/wtctl](https://github.com/wtctl-dev/wtctl). It
should be configured as follows.

| Setting | Value |
| --- | --- |
| Issues | On |
| Discussions | On |
| Private vulnerability reporting | On |
| Pull request creation | Collaborators only |
| Merge methods | Squash only |
| Delete branch on merge | On |
| Homepage | `https://wtctl.dev` |

Protection on `main`:

- Require a pull request, with zero required approvals. Pull requests are
  opened under the maintainer's own account, and GitHub does not let an author
  approve their own pull request.
- Require the CI checks to pass, once CI is switched on.
- Block force pushes and deletion.
- Put the maintainer on the bypass list. This exists only for the direct
  pushes the constitution allows.

GitHub cannot tell the maintainer from a coding agent working under the
maintainer's credentials, so the bypass also works for an agent. The rule in
`AGENTS.md` is what stops an agent from pushing to `main`.

## Labels

| Label | Meaning |
| --- | --- |
| `bug` | Something does not work as it should. Applied by the bug form. |
| `feature` | A request for new behaviour. Applied by the feature form. |
| `adapter` | A request to manage a new kind of resource. Applied by the adapter form. |
| `needs-info` | Waiting on the reporter. |
| `duplicate` | Closed because another issue covers it. |
| `wontfix` | Closed because it will not be done. |

## Triage

- Check that a new issue has its form's label, and fix it if the wrong form
  was used.
- If the report is missing something, ask for it and add `needs-info`. Remove
  the label when the answer arrives.
- When closing, say why. Use `duplicate` with a link to the other issue, or
  `wontfix` with the reason.
- Move a question filed as an issue to Discussions.

## CI

The workflow in `.github/workflows/ci.yml` is manual-only for now. Until it is
switched on, the local checks in `AGENTS.md` are the gate.

To switch it on, with the first implementation pull request:

1. Replace `workflow_dispatch` in the workflow with the commented `push` and
   `pull_request` triggers.
2. Add its jobs as required checks in the protection on `main`.

The website has its own workflow, `.github/workflows/website.yml`, which
builds the site in `website/`. It is manual-only too, and is switched on the
same way. Its commented triggers run it only when something under `website/`
changes.

## Publishing the website

Publish the site only once `https://wtctl.dev/install.sh` works. The home page is
written as if wtctl were released, and tells every visitor to run that script. Until
then, the workflow of the website only builds the site.

Before the first time, read the rules of the companies whose logos the home page shows
in its row of coding agents. Each logo is a file in `website/src/icons/agents` that
`website/src/components/Agents.astro` names, and the row works with names alone.

## Cutting a release

1. Start the workflow `Release` by hand on `main`, and wait until it has
   passed. This shows that all four binaries can be built.
2. Open a pull request that bumps `version` in `Cargo.toml`, with `Cargo.lock`
   updated to match. Title it `chore: release vX.Y.Z`.
3. After it is merged, tag the merged commit `vX.Y.Z` and push the tag. The
   workflow then makes a draft of the release, with the binaries and their
   checksums.
4. Edit the notes of the draft. Call out every breaking change with what to do
   about it, and credit the people whose issues led to a change.
5. Publish it. From then on, the install script gives everyone this version.
   Run the script once on Linux and once on macOS.

### The release workflow

`.github/workflows/release.yml` is manual-only for now. Started by hand, it
builds the files of a release and keeps them with the run, under the name
`release`, and makes no release. To switch it on, add its commented trigger, so
that it also runs for a tag.

Each binary is built and tested on a runner of its own kind by
`release/package.sh`. The binaries are not signed with an Apple developer
account. The install script does not need that, but macOS blocks a binary that
was downloaded with a browser.

The archives hold the licences of everything that is compiled in.
`release/about.toml` lists the licences that are allowed. When a new dependency
has another one, the job `Licences` fails. Read that licence before you add it.
The job also fails when it finds a licence without the names of its owners. Name
the right files of that dependency in `release/about.toml`, as for the others
there.

### Trying a release before it is out

Give the release a version such as `0.2.0-rc.1`. The workflow then marks the
draft as a pre-release, and the install script passes it over, unless somebody
asks for it with `WTCTL_VERSION=v0.2.0-rc.1`.
