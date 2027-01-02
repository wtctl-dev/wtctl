# Proposal

## Why

Nobody learns from wtctl that there is a newer version. They would have to look at the releases on GitHub. Most commands are run by coding
agents, so even a message in the terminal would often be seen by nobody.

Only a version that has this can tell of the next one. So it belongs into `v0.1.0`, or its users never hear of `v0.2.0`.

This change belongs to phase 1.

## What Changes

- The server asks GitHub once a day for the version of the newest release. It is on by default, and `version_check: false` in the user's own
  settings turns it off. A wtctl that was built from source does not ask.
- `wtctl status` and `wtctl server status` say when there is a newer version, with the command that upgrades to it. In JSON, it is
  `newer_version`. No other command says anything.
- The skill tells agents to mention it to the user once, at the end of a task, and to upgrade only when the user says so.
- The install script does nothing when the version that it would install is there already. When it runs twice at once, one waits for the other.
- With auto-start on, the server finds the settings of the user also when `XDG_CONFIG_HOME` names another folder for them.

### Out of scope

- A command `wtctl upgrade`. Running the install script again stays the way to upgrade.
- Upgrading without being asked.
- Telling what is new in a version, and telling of pre-releases.
- A notice in other commands. It could get into the output of a program that `wtctl exec` runs.

### Requirements delivered

This change adds three to `docs/prd.md`:

- **SRV-15** (phase 1). Once a day, the server looks for a newer release, and `wtctl status` tells of it. The user can turn this off. It sends
  nothing about the user, the machine or their projects.
- **AGT-9** (phase 1). The skill tells the agent to mention a newer version to the user, and not to upgrade on its own.
- **Installing**: the install script does nothing when the newest version is installed.

It also corrects "The server has no unattended job yet" there.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `version-notice`: when wtctl looks for a newer version, how this is turned off, and where it says what it has found.

### Modified Capabilities

- `installation`: what the script does when the version is there already, and when it runs twice at once.
- `agent-skill`: what the skill says about a newer version.
- `server`: what the registration for auto-start carries.

## Impact

- **Code:** a job in `src/server`, both status commands in `src/cli`, the settings in `wtctl-config`, the registration in `wtctl-platform`,
  `SKILL.md`, `website/public/install.sh`, and `release/package.sh`.
- **Network:** the first connection that wtctl makes by itself. It is one request a day to github.com, made with `curl`.
- **Files:** `newest-release.json` in the state directory.
- **Dependencies:** none that are new. Without `curl`, there is no notice.
- **Public interface:** the setting `version_check`, and the field `newer_version` in the JSON of two commands.
- **Docs:** the page on upgrading, that on the settings, and the README.

## Depends on

None.
