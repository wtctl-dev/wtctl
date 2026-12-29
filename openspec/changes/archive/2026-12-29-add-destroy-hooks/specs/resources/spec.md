# Spec Delta

## MODIFIED Requirements

### Requirement: Detach and cleanup remove resources
`detach` and `cleanup` SHALL remove every resource of an environment, and SHALL then
drop the environment. They SHALL NOT need the config of the project for it. Only the destroy
hooks, which `detach` runs, need it.

#### Scenario: Detach
- **WHEN** `wtctl detach` is run in a worktree whose environment has a resource
- **THEN** the resource is removed, and the database holds nothing of it

#### Scenario: The worktree is gone
- **WHEN** the folder of a worktree with a resource is deleted, and `wtctl cleanup` is
  run with the ID of its environment
- **THEN** the resource is removed

#### Scenario: One is created meanwhile
- **WHEN** another command records a resource while `detach` removes the others
- **THEN** `detach` removes that one too
