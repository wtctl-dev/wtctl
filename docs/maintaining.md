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
| Pull request creation | Everyone |
| Merge methods | Squash only |
| Delete branch on merge | On |
| Homepage | `https://wtctl.dev` |

Protection on `main`:

- Require a pull request, with zero required approvals. Pull requests are
  also opened under the maintainer's own account, and GitHub does not let an
  author approve their own pull request.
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

The site is hosted by Cloudflare as plain files, as `website/wrangler.jsonc` says.
Nothing publishes it by itself. To do so, be on `main` without changes of your own,
and run:

```sh
cargo build
cd website
pnpm install
pnpm exec wrangler login    # only the first time
pnpm run deploy
```

This checks the site first. **It also publishes the install script**, which everyone
who installs or upgrades wtctl runs. So publish a change to the script only when it
works with the newest release.

Web Analytics is on in the dashboard of Cloudflare, and counts the visits. Cloudflare
adds its script to each page that it sends to a browser, so the script is not in this
repository, and `curl` does not show it. The site collects nothing else about its
visitors. So keep everything else that adds scripts to pages turned off, and under
"Network" also "Network Error Logging", which has browsers report failed connections.

Keep "Always Use HTTPS" on, so that nobody gets the install script without encryption.
Keep the automatic renewal of `wtctl.dev` on too: every installed wtctl names that
address.

The home page names coding agents without their logos. Before you add one, read the
rules of its owner. Most ask for a permission first.

## Cutting a release

Nothing about a release starts by itself, because the runners of GitHub are
scarce. One build is started by hand, and the files that were tested are the ones
that are released.

1. Open a pull request that bumps `version` in `Cargo.toml`, with `Cargo.lock`
   updated to match. Title it `chore: release vX.Y.Z`, and merge it. The version
   is part of the binaries, so this comes before the build.
2. Start the build on `main`, and wait until it has passed:

   ```sh
   gh workflow run release.yml --ref main
   gh run list --workflow release.yml --limit 1    # shows the ID of the run
   ```

3. Download the files, and try them on Linux and on macOS:

   ```sh
   gh run download RUN_ID --name release --dir files
   ```

4. Make a draft of the release from the same run:

   ```sh
   release/draft.sh RUN_ID
   ```

   It uses the commit that was built, also when `main` has moved on. It refuses a
   run that failed or that was not on `main`, and a version that has a tag already.
5. Edit the notes of the draft. Call out every breaking change with what to do
   about it, and credit the people whose issues led to a change.
6. Publish it. Only now does GitHub create the tag, and the install script give
   everyone this version. Run the script once on Linux and once on macOS.

Until it is published, a draft can be deleted and made again. GitHub keeps the
files of a run for 90 days.

### The release workflow

`.github/workflows/release.yml` builds the files of a release and keeps them with
the run, under the name `release`. It makes no release. When no Mac is free, GitHub
cancels that job after a while. `gh run rerun RUN_ID --failed` then builds only what
is missing.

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

Give the release a version such as `0.2.0-rc.1`. `release/draft.sh` then marks the
draft as a pre-release, and the install script passes it over, unless somebody
asks for it with `WTCTL_VERSION=v0.2.0-rc.1`.
