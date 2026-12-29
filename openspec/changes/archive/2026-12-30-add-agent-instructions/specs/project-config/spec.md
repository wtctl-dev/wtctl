# project-config Specification Delta

## MODIFIED Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID, a base branch and one namespace, and a comment
that explains each. The namespace SHALL be called `root`, SHALL have the root of
the repository as its folder, and SHALL have no variables. `init` SHALL also create
the folders of the hooks, and SHALL add the instruction for coding agents. It SHALL
work without a server, and SHALL change nothing else in the repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project`, `base_branch` and `namespace`
- **AND** apart from the folders of the hooks and `AGENTS.md`, no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: An existing config is left alone
When the root of the worktree holds `wtctl.yaml`, `wtctl.yml` or
`wtctl.toml`, `init` SHALL NOT create or change any file, apart from the
instruction for coding agents. Without `--base-branch` it SHALL succeed and
name the file it found. With it, the command SHALL change nothing and SHALL fail
with the error code `config_exists`, and the message SHALL say to edit the file.

#### Scenario: The command is run again
- **WHEN** `wtctl init` is run in a worktree that has a config
- **THEN** the command succeeds and names that config
- **AND** the file is unchanged

#### Scenario: A project from before the instruction
- **WHEN** `wtctl init` is run in a worktree that has a config and no `AGENTS.md`
- **THEN** `AGENTS.md` holds the instruction

#### Scenario: The config is only on the base branch
- **WHEN** `wtctl init` is run in a worktree without a config, and the base branch has one
- **THEN** the command succeeds and names that config, and no file was created or changed

#### Scenario: The command is run again with a base branch
- **WHEN** `wtctl init --base-branch development` is run in a worktree that
  has a config
- **THEN** the command fails with the error code `config_exists`
- **AND** no file was created or changed
