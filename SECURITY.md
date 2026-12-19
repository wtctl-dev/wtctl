# Security policy

## Supported versions

wtctl has one release line. Security fixes go into a new release, and only the
latest release is supported. wtctl has not had a release yet.

## Reporting a vulnerability

Please report a vulnerability privately. Do not open a public issue or
discussion for it.

[Report a vulnerability](https://github.com/wtctl-dev/wtctl/security/advisories/new)
on GitHub, or use **Report a vulnerability** under the repository's
**Security** tab. This opens a private report that only the maintainer can
see.

A useful report includes:

- what an attacker can do, and what they need in order to do it
- the steps to reproduce it
- your wtctl version, operating system and, where relevant, your project
  config with any secrets removed

## What happens next

- You get an acknowledgement, and updates as the fix progresses.
- The fix ships in a new release. A security advisory is published with it.
- You are credited in the advisory and the release notes, unless you ask not
  to be.

## What counts as a vulnerability

Examples of what we want to hear about:

- another user on the machine reaching the wtctl server or reading an
  environment's secrets
- secrets leaking from one environment into another, or into files that get
  committed
- wtctl modifying or removing a resource it did not create
- a project config making wtctl read or write outside the places it manages,
  other than through a hook

Two behaviours are by design and are not vulnerabilities:

- **Hooks run automatically.** A hook runs with your permissions and no
  approval prompt. Running wtctl in a repository executes the hooks that
  repository declares.
- **Secrets are visible inside their own environment.** wtctl does not hide an
  environment's secrets from the agent working in that worktree, or from any
  process running as the same user.

If you are unsure whether something is a vulnerability, report it privately
anyway.
