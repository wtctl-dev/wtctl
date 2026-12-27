# agent-skill Specification Delta

## ADDED Requirements

### Requirement: What the skill says about containers
The skill SHALL tell the agent to start the containers of the worktree with `wtctl attach`, and never with
`docker compose up`, and not to remove them with `docker compose down`. It SHALL name `wtctl exec docker compose
logs` for their logs, where the config sets `COMPOSE_PROJECT_NAME`.

#### Scenario: A container has stopped
- **WHEN** the database of the worktree does not answer because its container has stopped
- **THEN** the skill has told the agent to run `wtctl attach`

#### Scenario: Looking for a cause
- **WHEN** a service fails, and the config sets `COMPOSE_PROJECT_NAME`
- **THEN** the skill has told the agent how to read its logs
