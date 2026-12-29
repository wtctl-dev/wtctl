# Spec Delta

## MODIFIED Requirements

### Requirement: What the skill says about starting
The skill SHALL tell the agent to look at `wtctl status`, to run `wtctl attach` when the worktree has
no environment, to migrate and seed a new or rebuilt database through `wtctl exec` when no hook of the project
does it, and to run everything that needs the environment through `wtctl exec`. It SHALL tell the agent to run `wtctl
server start` or `wtctl server restart` itself when a command asks for it, and to turn to the user
only when that fails.

#### Scenario: No server is running
- **WHEN** a command of the agent fails with `server_not_running`
- **THEN** the skill has told it to run `wtctl server start` and to repeat the command

#### Scenario: wtctl was upgraded
- **WHEN** a command of the agent fails with `version_mismatch`
- **THEN** the skill has told it to run `wtctl server restart` and to repeat the command

#### Scenario: A project with a hook
- **WHEN** `wtctl attach` has run the step `10-migrate.sh`
- **THEN** the skill has not told the agent to migrate the database again

## ADDED Requirements

### Requirement: What the skill says about writing hooks
The skill SHALL tell the agent where the hooks are, how a step is named, that it has to be executable and name its interpreter in the first
line, and that it runs with the variables of `wtctl exec`. It SHALL say what each of the four hooks is for: cleaning up belongs in
`before-destroy`, and only the files of containers that have stopped in `after-destroy`, which has no variables of the app.

#### Scenario: A project without hooks
- **WHEN** the user asks the agent to have every new worktree migrated and seeded
- **THEN** the skill has told it to write steps in `.wtctl/hooks/after-create`

#### Scenario: A bucket
- **WHEN** a step of `after-create` makes a storage bucket for the environment
- **THEN** the skill has told the agent to delete it in `before-destroy`

### Requirement: What the skill says about running a step twice
The skill SHALL say that every step has to be safe to run twice: the second run succeeds, and does not destroy data that somebody has
worked with. It SHALL say why, with how to keep the rule for seeds, dumps, and what is created or deleted. It SHALL tell the
agent to run each new step twice with `wtctl exec` before it is committed, and not to delete in a destroy hook what other worktrees use.

#### Scenario: Restoring a dump
- **WHEN** the agent writes a step that restores a dump
- **THEN** the skill has told it to restore only into an empty database

#### Scenario: A shared dump
- **WHEN** every worktree restores the same dump, and the agent writes a step for `before-destroy`
- **THEN** the skill has told it not to delete the dump there

### Requirement: What the skill says about a step that fails
When a step fails, the skill SHALL tell the agent to read what it printed, to correct the cause, to try the step with `wtctl exec`, and to run
`wtctl attach` or `wtctl detach --yes` again. It SHALL tell the agent to use `--no-hooks` only when the user agrees.

#### Scenario: A migration fails
- **WHEN** `wtctl attach` fails with `hook_failed`
- **THEN** the skill has told the agent to correct the step, and not to pass over it
