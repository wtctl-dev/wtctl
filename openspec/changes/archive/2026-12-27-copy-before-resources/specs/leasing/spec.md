# leasing Specification Delta

## MODIFIED Requirements

### Requirement: A lease that fails without an environment
When `lease` fails before the worktree has an environment, the worktree SHALL be free, and SHALL have no branch checked out,
unless `lease` has deleted it because git could not check out the branch there. A branch that the command created SHALL be gone.
`lease` SHALL remove what it has copied into the worktree, and SHALL NOT change what was there before.

#### Scenario: No server is running
- **WHEN** no server is running, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `server_not_running`
- **AND** there is no branch `login-page`, and no worktree is leased

#### Scenario: The branch does not ignore a copied file
- **WHEN** the check of a resource succeeds, the resource fails before it is recorded, `copy` selects `.env`, which
  the main checkout ignores and the branch does not, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `resource_failed`
- **AND** the worktree is free, and has no `.env`

#### Scenario: The worktree had a folder already
- **WHEN** the same happens in a free worktree that has a `node_modules`, which `copy` selects too
- **THEN** its `node_modules` is as before
