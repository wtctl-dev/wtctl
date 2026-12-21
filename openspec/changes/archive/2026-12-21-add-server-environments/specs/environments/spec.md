# Spec Delta

## ADDED Requirements

### Requirement: Every environment of the server
`wtctl server environments` SHALL list every environment the server knows, of
every project, with its project ID, its last known path and its last use. It
SHALL work in any folder, and SHALL change nothing. It SHALL need a server,
and without one SHALL fail with the error code `server_not_running`.

#### Scenario: Two projects
- **WHEN** a worktree of each of two projects is attached, and
  `wtctl server environments` is run in a folder that is in no repository
- **THEN** the output holds both environments, each with its project ID and
  the path of its worktree as the last known path

#### Scenario: A clone was deleted
- **WHEN** the clone of an attached worktree is deleted and
  `wtctl server environments` is run
- **THEN** the output holds the ID of its environment

#### Scenario: Nothing is attached
- **WHEN** `wtctl server environments` is run and the server knows no
  environment
- **THEN** the command succeeds and says so

### Requirement: The output of the list
In JSON, `data` SHALL hold `environments`, a list of objects with the strings
`project`, `environment`, `last_known_path` and `last_used`, the last two as in
`wtctl status --all`. The list SHALL be sorted by project, then by last known
path, with those without one last, then by environment. The human form SHALL
show the same, with how long ago each environment was used, and SHALL name
`wtctl cleanup`.

#### Scenario: One environment
- **WHEN** `wtctl server environments --json` is run and the server knows one
  environment
- **THEN** `data.environments` holds one object with `project`,
  `environment`, `last_known_path` and `last_used`

#### Scenario: The human form
- **WHEN** `wtctl server environments` is run and the server knows one
  environment
- **THEN** the output names `wtctl cleanup`
