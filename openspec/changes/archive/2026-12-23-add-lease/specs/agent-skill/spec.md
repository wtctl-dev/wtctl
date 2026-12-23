# Spec Delta

## ADDED Requirements

### Requirement: What the skill says about leasing
The skill SHALL tell the agent to get a further worktree with `wtctl lease <branch>`, and not with `git worktree add`, when
the user asks for one or when work is to go on beside that in the current worktree. It SHALL tell the agent to do that work in
the folder that the command names, to stay in the worktree it was started in otherwise, and to commit its work before it runs
`wtctl detach --yes`.

#### Scenario: Two tasks side by side
- **WHEN** the user asks the agent for two pieces of work at the same time
- **THEN** the skill has told it to run `wtctl lease` with a branch for each further one

#### Scenario: A worktree of the harness
- **WHEN** the harness has started the agent in a worktree of its own
- **THEN** the skill has told it to run `wtctl attach` there, and not to lease another one
