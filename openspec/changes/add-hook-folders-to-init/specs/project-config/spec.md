# Spec Delta

## MODIFIED Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID, a base branch and one namespace, and a comment
that explains each. The namespace SHALL be called `root`, SHALL have the root of
the repository as its folder, and SHALL have no variables. `init` SHALL also create
the folders of the hooks. It SHALL work without a server, and SHALL change nothing
else in the repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project`, `base_branch` and `namespace`
- **AND** apart from the folders of the hooks, no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: A config that cannot be written
When the config, or a folder of a hook or the file in it, cannot be written, `init` SHALL fail with the
error code `config_write_failed`, and the message SHALL name what could not be created. It SHALL NOT
leave a part of a file behind, and SHALL NOT leave a config. The next `init` SHALL create what is
missing.

#### Scenario: The folder is read-only
- **WHEN** `wtctl init` is run in a worktree whose root cannot be written to
- **THEN** the command fails with the error code `config_write_failed`

#### Scenario: A file is in the way
- **WHEN** `.wtctl/hooks` is a file, and `wtctl init` is run in a worktree without a config
- **THEN** the command fails with the error code `config_write_failed`, and the message names `.wtctl/hooks`
- **AND** there is no config, and the file is unchanged

#### Scenario: The cause is gone
- **WHEN** the file is then deleted, and `wtctl init` is run again
- **THEN** the command creates the config and the folders of the hooks

### Requirement: The output of init
In JSON, `data` SHALL hold the path of the config as the string `config` and
the boolean `created`. When the config was created, it SHALL also hold the
strings `project` and `base_branch`, and `hook_folders`, the list of the paths of the folders of the
hooks, in the order in which the hooks run. In human form, `init` SHALL name these folders, and SHALL say that they and the
config have to be committed.

#### Scenario: A config is created
- **WHEN** `wtctl init --json` creates a config
- **THEN** `data.created` is `true`
- **AND** `data` holds `config`, `project`, `base_branch` and `hook_folders`

#### Scenario: There is a config already
- **WHEN** `wtctl init --json` is run in a worktree that has a config
- **THEN** `data.created` is `false`
- **AND** `data` holds none of `project`, `base_branch` and `hook_folders`

## ADDED Requirements

### Requirement: The folders of the hooks
When `init` creates a config, it SHALL also create a folder for each hook that wtctl has, in `.wtctl/hooks` at the root of the
worktree, with a file `README.md` in it. The file SHALL say when the hook runs, how a step is named, that a step has to be
executable, and that it has to be safe to run twice. `init` SHALL NOT create a step.

#### Scenario: A new project
- **WHEN** `wtctl init` has created a config
- **THEN** `.wtctl/hooks/before-create/README.md` and `.wtctl/hooks/after-create/README.md` exist
- **AND** `wtctl validate` succeeds and lists no step

#### Scenario: A teammate
- **WHEN** what `init` has created is committed, and the repository is cloned
- **THEN** the clone has the folders of the hooks

#### Scenario: A project with a config
- **WHEN** `wtctl init` is run in a worktree that has a config and no folder of a hook
- **THEN** the command succeeds, and creates none

### Requirement: Hooks that are there before init
`init` SHALL NOT change a file that is there already in `.wtctl/hooks`, and SHALL create only what is missing. When `.wtctl`,
`.wtctl/hooks` or the folder of a hook is a symbolic link, `init` SHALL write nothing through it, and SHALL fail as when a file is in the
way.

#### Scenario: A hook is there already
- **WHEN** `.wtctl/hooks/after-create` holds `10-migrate.sh` and a `README.md` of the project, and `wtctl init` is run in a worktree
  without a config
- **THEN** both files are unchanged
- **AND** `.wtctl/hooks/before-create/README.md` exists

#### Scenario: A link
- **WHEN** `.wtctl/hooks` is a symbolic link to a folder outside the repository, and `wtctl init` is run in a worktree without a config
- **THEN** the command fails with the error code `config_write_failed`, and nothing was created in that folder
