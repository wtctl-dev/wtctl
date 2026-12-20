# Spec Delta

## MODIFIED Requirements

### Requirement: Status reports the database
When a server of the same version is running, `wtctl server status` SHALL
report the path of its database and the version of the database's layout.
In JSON, `data` SHALL hold them as the string `database` and the whole
number `database_layout`. For a server of another version, and when no
server is running, `data` SHALL hold neither.

#### Scenario: A server is running
- **WHEN** `wtctl server status --json` is run while a server of the same
  version is running
- **THEN** `data.database` is the path of `wtctl.db` in the state directory
- **AND** `data.database_layout` is the newest layout version that server
  knows

#### Scenario: No server is running
- **WHEN** `wtctl server status --json` is run and no server is running
- **THEN** `data` holds neither `database` nor `database_layout`
