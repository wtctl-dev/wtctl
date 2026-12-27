# copying Specification Delta

## RENAMED Requirements

- FROM: `### Requirement: Copying comes last`
- TO: `### Requirement: Copying comes before the resources`

## MODIFIED Requirements

### Requirement: Copying comes before the resources
`attach` SHALL copy after it has checked the resources, and before it creates, renews or removes one.
When a check fails, it SHALL copy nothing. When it fails after that, what was copied SHALL stay, unless
`lease` gives the worktree back to the pool, and the warnings about copying SHALL be shown.

#### Scenario: A check fails
- **WHEN** a resource needs a program that is missing, `copy` selects `.env`, and `wtctl attach` is run
- **THEN** the command fails, and the worktree has no `.env`

#### Scenario: A resource cannot be created
- **WHEN** the check of a resource succeeds, the resource cannot be created, `copy` selects `.env`, and
  `wtctl attach` is run
- **THEN** the command fails, and the worktree has the `.env`

#### Scenario: A resource reads a copied file
- **WHEN** creating a resource needs `.env`, `copy` selects it, and `wtctl attach` is run in a new worktree
- **THEN** the command succeeds

#### Scenario: Something was not copied
- **WHEN** a file that `copy` selects cannot be copied, and then a resource cannot be created
- **THEN** the command fails for the resource, and a line on standard error names the file
