# Proposal

## Why

wtctl gives a worktree its own databases, ports and variables, but nothing tells a coding agent to
use them. Whoever starts an agent has to explain wtctl each time. An agent skill does that once.

This change belongs to phase 1.

## What Changes

- wtctl carries an agent skill, which holds everything an agent needs for its daily work with wtctl.
  The agent makes no extra call to read it.
- `wtctl skill install` writes the skill into the home folder, for the coding agents that a person
  picks from a list. It works in any folder. Run again, it shows what is installed, and adds or
  removes what is ticked or unticked.
- `wtctl skill install --agents claude,codex` does it without the list. It only adds.
- `wtctl skill remove` takes `--agents` or `--all`, and removes the skill.
- `wtctl init` names `wtctl skill install` when no agent on the machine has the skill.

The skill belongs to the machine and not to the project. There is one wtctl on a machine, and the
skill has to match that one. A copy in the repository would match the wtctl of whoever committed it.

### Out of scope

- Refreshing the skill after an upgrade. `add-skill-refresh` does that. Until then, `wtctl skill
  install` does it by hand.
- A skill in the repository.
- An `update` command. `install` and the server cover it.
- A snippet for the setup hooks of agents (AGT-5), and sandbox settings (AGT-6).
- What an agent does about hooks. The skill tells it to migrate with `wtctl exec`, until there are
  hooks.

### Requirements delivered

- **AGT-1** and **AGT-2**, as corrected below.

This change also corrects `docs/prd.md`:

- AGT-1: the skill is installed for each agent in the home folder, and is not committed.
- AGT-2: the agent also starts or restarts the server when a command asks for it.
- AGT-3: removed. One machine has one wtctl, and the skill comes from it.
- AGT-4: the server refreshes the skill, in place of a warning. `add-skill-refresh` delivers it.
- Section 4: `wtctl init` writes only the config, and each developer runs `wtctl skill install` once
  on a machine.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `agent-skill`: what the skill tells an agent, which agents it can be installed for, and the
  commands that install and remove it.

### Modified Capabilities

- `project-config`: `wtctl init` names the command that installs the skill.

## Impact

- **Code:** a new crate, `wtctl-skill`, with the text, the list of agents and the files. A module in
  `cli` for the commands and the list on the terminal.
- **Dependencies:** `dialoguer`, for the list with boxes to tick.
- **Files outside the repository:** wtctl writes into the folders where agents look for skills, such
  as `~/.claude/skills/wtctl`. It does so only for the agents that were chosen.
- **Public interface:** the command `skill`, its JSON, and the error codes `skill_exists` and
  `skill_failed`.

## Depends on

None.
