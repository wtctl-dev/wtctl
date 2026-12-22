# Spec Delta

## ADDED Requirements

### Requirement: Refreshing the skill
When the server starts, it SHALL replace every installed skill whose text differs from the one it
carries, before it answers the first request. It SHALL do so however it was started. It SHALL NOT
write a skill whose text is the same, and SHALL say in its log which ones it replaced.

#### Scenario: After an upgrade
- **WHEN** the skill of an older version is installed for `claude` and `kiro`, and `wtctl server
  restart` has returned
- **THEN** both files hold the text of the new version
- **AND** the log of the server names both

#### Scenario: Nothing has changed
- **WHEN** the installed skill has the text of the server, and the server is started
- **THEN** the file is not written

### Requirement: What the server leaves alone
The server SHALL NOT install the skill for an agent that does not have it, and SHALL NOT remove one.
It SHALL NOT change a skill that does not carry the mark of wtctl, one behind a symbolic link of the
name `wtctl`, or a `SKILL.md` that is a symbolic link.

#### Scenario: The skill was removed
- **WHEN** the folder `~/.claude/skills/wtctl` was deleted, and the server is started
- **THEN** the folder is not there

#### Scenario: The skill was never installed
- **WHEN** the server is started on a machine where the skill is installed nowhere
- **THEN** it creates nothing in the folders of the agents

#### Scenario: A version of the user's own
- **WHEN** the user has taken the mark out of an installed skill, and the server is started
- **THEN** the file is unchanged

### Requirement: A skill that cannot be refreshed
When an installed skill cannot be read or replaced, the server SHALL say so in its log with the path
and the reason, SHALL go on with the other ones, and SHALL start.

#### Scenario: A file that cannot be replaced
- **WHEN** an old skill is installed for `claude` in a folder that is read-only, and another for
  `kiro`, and `wtctl server start` is run
- **THEN** the command succeeds
- **AND** the skill for `kiro` is new, and the log names the path of the other
