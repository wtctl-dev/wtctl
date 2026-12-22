# Proposal

## Why

The skill that `add-agent-skill` installs belongs to one version of wtctl. After an upgrade it would
be out of date until somebody runs `wtctl skill install` again, and nobody remembers that.

This change belongs to phase 1.

## What Changes

- When the server starts, it replaces every installed skill whose text differs from its own.
- It never installs the skill where it is not, and never touches a skill that wtctl did not write.
- A skill that cannot be replaced is reported in the log. The server runs all the same.

An upgrade needs no further step. A command that needs the server refuses to work with one of another
version, so a new server, and with it the new skill, comes before the first such command.

### Out of scope

- An `update` command. `wtctl skill install` does it by hand.
- A warning in `wtctl attach` about an old skill.
- Agents that have loaded the old text already. They get the new one in their next session.

### Requirements delivered

- **AGT-4**, as `add-agent-skill` corrects it.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-skill`: the server keeps installed skills up to date.

## Impact

- **Code:** one step in the start of the server, which uses `wtctl-skill`.
- **Files outside the repository:** the server changes files in the home folder that a person had
  wtctl put there. Changes that somebody made to such a file are lost. The file says so.
- **Public interface:** none. There is no new command, flag or error code.

## Depends on

- `add-agent-skill`
