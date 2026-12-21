# Design

## Context

With `add-cleanup`, the registry keeps the last known path and the last use of
each environment, and `list_environments` answers both for one project.
`cleanup` works by ID in any folder.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Every environment on the machine can be found, wherever its clone was.

**Non-Goals:**

- Judging which environments are left behind.

## Decisions

### 1. A subcommand of `wtctl server`

CLI-3 allows only `wtctl server` to show more than one project. The registry
covers every project of the user (SRV-4), and this shows that registry. So
the command is `wtctl server environments`.

*Alternatives:*

- *`wtctl status --everything`.* `status` is about the project of the folder,
  and an agent runs it.
- *`wtctl cleanup` without an ID lists them.* A command that removes things
  would then also be the way to look, and a slip of the arguments would turn
  one into the other.

### 2. What is shown

| Column | Holds |
| --- | --- |
| project | the project ID |
| environment | the environment ID |
| last known path | from the last `attach`, or nothing |
| last used | how long ago, or nothing |

Rows are sorted by project, then by last known path, with those without one
last, then by ID. The project ID means little on its own, and the last known
path shows which clone it was.

In JSON, `data.environments` is a list of objects with the strings `project`,
`environment`, `last_known_path` and `last_used`, the last two as in
`status --all`.

The human form ends with `remove one with: wtctl cleanup <id>`. With no
environments, it says so.

### 3. The request

`list_environments` takes an optional project. Without one, the server answers
every environment. The request is a read, and does not count as a use.

The command needs the server, and is not one of the exceptions to the rule that
the CLI and the server are the same version.

### 4. Platforms

Nothing here differs between systems.

### 5. Tests

- **Through the binary:** two projects attached, both listed with their paths;
  no environments; no server; and snapshots of both forms.

## Risks / Trade-offs

- [The list shows environments that are in use] → It says nothing about use
  beyond the last use, and `cleanup` refuses an environment that a worktree of
  the folder's repository has.
