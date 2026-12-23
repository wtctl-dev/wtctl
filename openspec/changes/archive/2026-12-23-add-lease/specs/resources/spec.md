# Spec Delta

## MODIFIED Requirements

### Requirement: Warnings in the JSON of detach and cleanup
In JSON, `data` of `wtctl detach` and `wtctl cleanup` SHALL also hold `warnings`, a list of
objects with the strings `name` and `message`. `name` is the namespace and the name of the
resource with a dot between them, or `worktree` when it is about unfinished work in a worktree
of the pool. The list is empty when there is nothing to warn about.

#### Scenario: Something is left behind
- **WHEN** `wtctl detach --json` cannot remove the resource `dev` of `api`
- **THEN** `data.warnings` holds one object whose `name` is `api.dev`

#### Scenario: Nothing to warn about
- **WHEN** `wtctl detach --json` is run in a worktree without resources
- **THEN** `data.warnings` is an empty list

#### Scenario: Unfinished work
- **WHEN** a leased worktree has a changed file, and `wtctl detach --yes --json` is run in it
- **THEN** `data.warnings` holds one object whose `name` is `worktree`
