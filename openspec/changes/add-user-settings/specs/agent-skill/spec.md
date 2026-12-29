# agent-skill Specification Delta

## ADDED Requirements

### Requirement: What the skill says about a full pool
When `lease` fails with `pool_full`, the skill SHALL tell the agent to stop, to show the user which worktrees there are, and to ask
which one can be given back. It SHALL tell the agent not to create a worktree in another way, not to detach the worktree of another
session on its own, and not to change the user's settings.

#### Scenario: A full pool
- **WHEN** an agent runs `wtctl lease fix-search`, and the command fails with the error code `pool_full`
- **THEN** the skill has told the agent to ask the user, and not to run `git worktree add`
