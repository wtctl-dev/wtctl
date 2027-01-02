# installation Specification

## Purpose

How wtctl gets onto a machine and is upgraded there: what the install script checks, changes and says, and what a release holds for each
system.

## Requirements

### Requirement: Installing with one command
The script at `https://wtctl.dev/install.sh` SHALL install the newest release of wtctl for the system that it runs on: Linux or macOS, with an
x86-64 or an ARM64 processor. It SHALL put the binary `wtctl` into `~/.local/bin`, or into the folder that `WTCTL_INSTALL_DIR` names, and SHALL
create the folder when it is missing. It SHALL need no rights of an administrator. When `WTCTL_VERSION` names a release, it SHALL install that
one.

#### Scenario: A new machine
- **WHEN** the script is run where there is no wtctl
- **THEN** `~/.local/bin/wtctl --version` prints the version of the newest release
- **AND** no server is running

#### Scenario: A system without a binary
- **WHEN** the script is run on FreeBSD
- **THEN** it fails, names the system, and says how to build wtctl from source
- **AND** nothing is installed

#### Scenario: A certain version
- **WHEN** the script is run with `WTCTL_VERSION=v0.1.0`
- **THEN** it installs version 0.1.0

### Requirement: A binary is checked before it is installed
The script SHALL compare the download with the checksum of the release, and SHALL run the new binary once. When either fails, or the download
does, the script SHALL fail and say why. What was installed before SHALL be as it was, and a running server SHALL go on.

#### Scenario: A damaged download
- **WHEN** the checksum of the archive is not the one of the release
- **THEN** the script fails and says so, and the wtctl that was there is still there

#### Scenario: The script is cut off
- **WHEN** the connection breaks while the script itself is downloaded into `sh`
- **THEN** nothing is downloaded, changed or deleted

### Requirement: Upgrading
When wtctl is installed already, the script SHALL replace it. A server that is running SHALL be stopped before that, and a server of the new
version SHALL be running when the script ends. When none was running, the script SHALL NOT start one. Auto-start SHALL stay as it was.

#### Scenario: A server is running
- **WHEN** a server of version 0.1.0 is running, and the script installs version 0.2.0
- **THEN** `wtctl server status` reports a running server of version 0.2.0

#### Scenario: Auto-start is on
- **WHEN** the same is done while auto-start is on for the wtctl in the same folder
- **THEN** the new server runs under the service manager, and starts at the next login

#### Scenario: The server does not stop
- **WHEN** the running server cannot be stopped
- **THEN** the script fails, and the old binary is still there

#### Scenario: The server does not start
- **WHEN** the new binary is in place, and the server cannot be started
- **THEN** the script fails, says that wtctl was installed, and prints what wtctl has said

### Requirement: What the script says
The script SHALL say which version it has installed, and where. When the folder is not on the `PATH`, it SHALL print the line that adds it. When
another `wtctl` comes first on the `PATH`, it SHALL name that one. When no server is running, it SHALL name `wtctl server start` and
`wtctl server auto-start on`. It SHALL NOT change the settings of a shell, and SHALL NOT turn auto-start on.

#### Scenario: The folder is not on the PATH
- **WHEN** the script is run, and `~/.local/bin` is not on the `PATH`
- **THEN** it succeeds, and prints a line that adds the folder

### Requirement: What a release holds
A release SHALL hold an archive with the binary for each of the four systems, and a file with their checksums. The binary for Linux SHALL need
no library of the system. Each archive SHALL also hold the licence of wtctl, and those of the packages that are compiled into it.

#### Scenario: An old Linux
- **WHEN** the binary for Linux is run on a distribution with an older C library than the machine that has built it, or with musl
- **THEN** it runs
