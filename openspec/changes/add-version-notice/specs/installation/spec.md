# installation Specification Delta

## ADDED Requirements

### Requirement: The version is there already
When the wtctl in the folder has the version that the script would install, the script SHALL succeed and change nothing. It SHALL NOT download
the archive, and a running server SHALL go on.

#### Scenario: A second agent upgrades
- **WHEN** one agent has upgraded wtctl to the newest version, and another one runs the script after it
- **THEN** the script says that this version is installed already
- **AND** the server is the one from before

#### Scenario: The installed wtctl does not run
- **WHEN** the file `wtctl` in the folder is damaged, and the script is run
- **THEN** it installs the newest version

### Requirement: Two runs at once
While one run of the script replaces wtctl in a folder, another one for the same folder SHALL wait for it, and then look again at which version
is installed. A run that was killed SHALL NOT keep later ones out.

#### Scenario: Two agents at the same moment
- **WHEN** a server is running with auto-start on, and the script is started twice at the same moment
- **THEN** both succeed, and a server of the new version is running

#### Scenario: A run that was killed
- **WHEN** a run was ended with `SIGKILL` while it replaced wtctl, and the script is run again
- **THEN** it installs the newest version

## MODIFIED Requirements

### Requirement: What the script says
The script SHALL say which version it has installed, or that it was installed already, and where. When the folder is not on the `PATH`, it SHALL
print the line that adds it. When another `wtctl` comes first on the `PATH`, it SHALL name that one. When no server is running
afterwards, it SHALL name `wtctl server start` and `wtctl server auto-start on`. It SHALL NOT change the settings of a shell, and SHALL NOT turn
auto-start on.

#### Scenario: The folder is not on the PATH
- **WHEN** the script is run, and `~/.local/bin` is not on the `PATH`
- **THEN** it succeeds, and prints a line that adds the folder

#### Scenario: The version is there, and no server is running
- **WHEN** an earlier run was killed before it started the server again, and the script is run
- **THEN** it says that this version is installed already, and names `wtctl server start`
