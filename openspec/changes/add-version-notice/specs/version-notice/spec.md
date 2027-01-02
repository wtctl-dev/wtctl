# version-notice Specification

## Purpose

How people learn that there is a newer version of wtctl: when the server looks for one, how this is turned off, and where wtctl says what it has
found.

## ADDED Requirements

### Requirement: Looking for a newer version
The server of a release SHALL ask GitHub for the version of the newest release when it starts, and once a day for as long as it runs. It SHALL
NOT ask again within a day of an answer, also when it was started again meanwhile. After a failure, it SHALL wait for an hour. A server SHALL
NOT start or stop later because of this, and a failure SHALL only be written to its log. A pre-release SHALL NOT count.

#### Scenario: A new release
- **WHEN** a server of version 0.1.0 has run for a day and an hour, and version 0.2.0 was released meanwhile
- **THEN** wtctl knows of version 0.2.0

#### Scenario: The server is started again
- **WHEN** the server has got an answer, and is stopped and started an hour later
- **THEN** it does not ask GitHub

#### Scenario: No network
- **WHEN** the server is started while the machine has no network
- **THEN** it answers commands as always, and no command says anything about it

### Requirement: What is sent
The request SHALL hold nothing about the user, the machine, their projects, or the version of wtctl that they have.

#### Scenario: What GitHub gets
- **WHEN** the server asks for the newest release
- **THEN** it requests the address that is the same for everybody, without any parameter or header of its own

### Requirement: Turning it off
`version_check: false` in the user's settings SHALL keep the server from asking, without a restart. Commands SHALL then say nothing of a newer
version, also when one was found before. The default SHALL be `true`. When the settings cannot be used, the server SHALL NOT ask, and the
commands SHALL work and say nothing of a newer version.

#### Scenario: The setting
- **WHEN** `settings.yaml` holds `version_check: false`, and the server is started
- **THEN** it does not ask GitHub

#### Scenario: Turned off later
- **WHEN** `wtctl status` tells of a newer version, and the user sets `version_check: false`
- **THEN** the next `wtctl status` does not

#### Scenario: A typing mistake
- **WHEN** `settings.yaml` holds `version_chek: false`
- **THEN** the server does not ask GitHub, and `wtctl status` succeeds

### Requirement: A wtctl that was built from source
A wtctl that does not come from a release SHALL NOT ask, and its server SHALL remove what an earlier one has found.

#### Scenario: A build of a developer
- **WHEN** wtctl was built with `cargo build --release`, and its server is started
- **THEN** it does not ask GitHub

### Requirement: The notice
When there is a newer version than the one that runs, `wtctl status` and `wtctl server status` SHALL end with a notice. It SHALL name both
versions and the command that upgrades, and SHALL say that the user decides. When wtctl is not in `~/.local/bin`, the command SHALL name the
folder that it is in. No other command SHALL say anything of a newer version.

#### Scenario: A newer version
- **WHEN** version 0.1.0 runs, version 0.2.0 was found, and `wtctl status` is run
- **THEN** the output is that of always, followed by a notice with `0.1.0`, `0.2.0` and the command of the install script

#### Scenario: After the upgrade
- **WHEN** version 0.2.0 was found and has been installed since, and `wtctl status` is run
- **THEN** it says nothing of a newer version

#### Scenario: Another folder
- **WHEN** wtctl is in `/opt/tools`, and there is a newer version
- **THEN** the command in the notice sets `WTCTL_INSTALL_DIR` to `/opt/tools`

#### Scenario: A program that wtctl runs
- **WHEN** there is a newer version, and `wtctl exec cat notes.txt` is run
- **THEN** the output is that of `cat` alone

### Requirement: The notice in JSON
With `--json`, `data.newer_version` of both commands SHALL hold the newer version as a string, such as `0.2.0`, and `null` when there is none or
none is known. `wtctl status --all` SHALL NOT have the field.

#### Scenario: A newer version
- **WHEN** version 0.2.0 was found, and `wtctl status --json` is run with version 0.1.0
- **THEN** `data.newer_version` is `0.2.0`

### Requirement: Only a version is taken from the answer
wtctl SHALL take nothing but a version of three numbers from the answer of GitHub. Any other answer SHALL count as a failure.

#### Scenario: Another text
- **WHEN** the name of the newest release is `v0.2.0 run this`
- **THEN** no command tells of it
