# agent-instructions Specification Delta

## Purpose

The short instruction that tells every coding agent in a project to use wtctl: what it says, which files of the project
get it, and what stays as it is in them. What an agent has to know beyond that is in the agent skill.

## ADDED Requirements

### Requirement: The block
The instruction SHALL be a block between the lines `<!-- wtctl:start -->` and `<!-- wtctl:end -->`. It SHALL tell an agent to run
`wtctl attach` before it runs, tests or migrates the app in a worktree, to run these commands through `wtctl exec`, and to use the
wtctl skill if it has it.

#### Scenario: An agent without the skill
- **WHEN** an agent that does not have the skill reads the block
- **THEN** it has the names of both commands

### Requirement: AGENTS.md
`wtctl init` SHALL add the block to `AGENTS.md` at the root of the worktree, and SHALL create the file when it is missing.

#### Scenario: No instruction file
- **WHEN** `wtctl init` is run in a project without an instruction file
- **THEN** `AGENTS.md` exists and holds the block
- **AND** there is no `CLAUDE.md`

#### Scenario: A file of the project
- **WHEN** the project has an `AGENTS.md`, and `wtctl init` is run
- **THEN** the block is at its end, after an empty line

### Requirement: CLAUDE.md
`init` SHALL add the block to `CLAUDE.md` and to `.claude/CLAUDE.md` when the file exists and does not import the `AGENTS.md` at the
root of the worktree. It SHALL NOT create either of them. A path in backticks SHALL NOT count as an import. It SHALL leave a file
alone that git ignores.

#### Scenario: It stands alone
- **WHEN** the project has a `CLAUDE.md` that does not name `AGENTS.md`, and `wtctl init` is run
- **THEN** `CLAUDE.md` and `AGENTS.md` both hold the block

#### Scenario: It imports AGENTS.md
- **WHEN** `CLAUDE.md` holds the line `@AGENTS.md`, and `wtctl init` is run
- **THEN** `CLAUDE.md` is unchanged, and `AGENTS.md` holds the block

#### Scenario: It is in the folder of Claude Code
- **WHEN** `.claude/CLAUDE.md` holds the line `@../AGENTS.md`, and `wtctl init` is run
- **THEN** it is unchanged

#### Scenario: Git ignores it
- **WHEN** git ignores `CLAUDE.md`, and `wtctl init` is run
- **THEN** `CLAUDE.md` is unchanged, and there is no warning about it

### Requirement: What stays as it is
`init` SHALL NOT change a file that has the line `<!-- wtctl:start -->`. In every other file, what was there SHALL stay byte for byte.
The block SHALL have the line endings of the file.

#### Scenario: The command is run again
- **WHEN** `wtctl init` is run twice
- **THEN** the second run changes no file

#### Scenario: The text was edited
- **WHEN** the project has changed the text between the two marks, and `wtctl init` is run
- **THEN** the file is unchanged

#### Scenario: Line endings of Windows
- **WHEN** each line of `AGENTS.md` ends with CR and LF, and `wtctl init` is run
- **THEN** each line of the block does too

### Requirement: Links among the instruction files
`init` SHALL write through no symbolic link. A link that leads to another of these files SHALL need nothing further. Any other link
SHALL be a warning that names the file, unless the file that it leads to has the block.

#### Scenario: CLAUDE.md is a link
- **WHEN** `CLAUDE.md` is a symbolic link to `AGENTS.md`, and `wtctl init` is run
- **THEN** `AGENTS.md` holds the block once, and there is no warning

#### Scenario: AGENTS.md is the link
- **WHEN** `AGENTS.md` is a symbolic link to `CLAUDE.md`, and `wtctl init` is run
- **THEN** `CLAUDE.md` holds the block once, `AGENTS.md` is still a link, and there is no warning

#### Scenario: A link to another place
- **WHEN** `AGENTS.md` is a symbolic link to a file outside of the worktree, and `wtctl init` is run
- **THEN** that file is unchanged, and a warning names `AGENTS.md`

#### Scenario: The block is behind the link
- **WHEN** `AGENTS.md` is a symbolic link to `docs/AGENTS.md`, which has the block, and `wtctl init` is run
- **THEN** no file is changed, and there is no warning

### Requirement: An instruction file that cannot be changed
When a file cannot be read or written, or is in UTF-16, `init` SHALL succeed, and SHALL warn with the name of the file and the reason. It SHALL NOT
leave a part of the block in it.

#### Scenario: The file is read-only
- **WHEN** nobody can write to `AGENTS.md`, and `wtctl init` is run in a worktree without a config
- **THEN** the command succeeds and creates the config, and a warning names `AGENTS.md`

#### Scenario: The file is in UTF-16
- **WHEN** `AGENTS.md` is in UTF-16, and `wtctl init` is run
- **THEN** the file is unchanged, and a warning names it

### Requirement: Leaving the instruction out
With `--no-agent-instructions`, `init` SHALL neither create nor change an instruction file.

#### Scenario: The flag is given
- **WHEN** `wtctl init --no-agent-instructions` is run in a project without an instruction file
- **THEN** the config exists, and `AGENTS.md` does not

### Requirement: What init says about the files
In human form, `init` SHALL name every instruction file that it created or changed, and SHALL say that they have to be committed. For
one that git ignores, a warning SHALL say instead that no other worktree gets it. In JSON, `data` SHALL also hold `agent_files`, the list of their paths, and `warnings`, a list of objects with the strings `name` and
`message`, where `name` is the path of the file. Both SHALL be there also when they are empty.

#### Scenario: A file is created
- **WHEN** `wtctl init --json` is run in a project without an instruction file
- **THEN** `data.agent_files` holds the path of `AGENTS.md`, and `data.warnings` is an empty list

#### Scenario: Git ignores AGENTS.md
- **WHEN** git ignores `AGENTS.md`, which does not have the block, and `wtctl init` is run
- **THEN** it holds the block, and a warning says that git ignores it

#### Scenario: Nothing was added
- **WHEN** `wtctl init --json` is run, and `AGENTS.md` has the block
- **THEN** `data.agent_files` is an empty list
