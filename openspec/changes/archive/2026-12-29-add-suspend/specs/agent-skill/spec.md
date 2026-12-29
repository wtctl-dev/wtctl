# agent-skill Specification Delta

## ADDED Requirements

### Requirement: What the skill says about suspending
The skill SHALL say that a suspended environment keeps its data, that `wtctl exec` starts it again, and that `wtctl attach`
does so for an app that is started without wtctl. It SHALL tell the agent to run `wtctl suspend` only when the user asks for
it, and to suspend other worktrees only when the user names them or asks for all, because other agents can be at work there.

#### Scenario: A database that does not answer
- **WHEN** the environment is suspended, and an agent looks for the reason why the database does not answer
- **THEN** the skill has told the agent that `wtctl status` says so, and which commands start it again
