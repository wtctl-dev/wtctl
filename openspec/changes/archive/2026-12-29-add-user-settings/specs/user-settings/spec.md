# user-settings Specification Delta

## Purpose

The settings that belong to the user and their machine, and not to a project: where they are, and what happens when they cannot be
used. What a setting does belongs to the capability that uses it.

## ADDED Requirements

### Requirement: The file of the user
wtctl SHALL read the user's settings from `wtctl/settings.yaml` in the folder that `XDG_CONFIG_HOME` names, or in `~/.config` when it
does not hold an absolute path. The rule SHALL be the same on Linux and macOS. wtctl SHALL NOT create or change the file, and SHALL
NOT read such a setting from the project config.

#### Scenario: The default place
- **WHEN** `XDG_CONFIG_HOME` is not set, and `~/.config/wtctl/settings.yaml` holds a setting
- **THEN** the setting is in force in every project

#### Scenario: Another place
- **WHEN** `XDG_CONFIG_HOME` is `/data/config`
- **THEN** wtctl reads `/data/config/wtctl/settings.yaml`, and not the file in `~/.config`

### Requirement: No settings
Without the file, and for each setting that it does not hold, the default SHALL be in force.

#### Scenario: No file
- **WHEN** there is no `settings.yaml`, and `wtctl lease login-page` is run
- **THEN** the command succeeds without a warning

#### Scenario: An empty file
- **WHEN** `settings.yaml` holds only comments
- **THEN** every setting has its default

### Requirement: Settings that cannot be used
When the file cannot be read, is no valid YAML, or holds an unknown key or a value that is not allowed, a command that needs a setting
SHALL fail with the error code `settings_invalid` before it changes anything. The message SHALL name the file and, where there is one,
the line and the key. A command that needs no setting SHALL work as before.

#### Scenario: A typing mistake
- **WHEN** the file holds `pool.max_sise`, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `settings_invalid`, and names the file, the line and the key
- **AND** there is no new worktree
- **AND** with `--json`, `error.problems` holds one object with `file`, `line`, `key` and `message`, as for `config_invalid`

#### Scenario: A link that leads nowhere
- **WHEN** `settings.yaml` is a symbolic link to a file that is not there, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `settings_invalid`

#### Scenario: A command without settings
- **WHEN** the file is not valid YAML, and `wtctl exec` is run
- **THEN** the program runs
