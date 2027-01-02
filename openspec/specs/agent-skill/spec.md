# agent-skill Specification

## Purpose

How coding agents learn to use wtctl: what the agent skill tells them, which agents it can be
installed for, and the commands that install it on a machine and remove it.

## Requirements

### Requirement: The form of the skill
The skill SHALL be one file, `wtctl/SKILL.md`, that follows the Agent Skills standard. It SHALL hold
everything that the agent needs for its daily work with wtctl, and SHALL NOT send the agent to a
command to read more before it can start. It SHALL say that wtctl wrote it and replaces it. It SHALL
NOT ask an agent to allow any command without approval.

#### Scenario: The standard
- **WHEN** the skill is installed
- **THEN** its front matter holds the `name` `wtctl`, which is also the name of its folder
- **AND** its `description` has at most 1,024 characters

#### Scenario: Permissions
- **WHEN** the skill is installed
- **THEN** its front matter has no `allowed-tools`, because `wtctl exec` runs any program

### Requirement: When the skill applies
The description of the skill SHALL say that it is for projects that have a config of wtctl, and
SHALL name the work it is for: running, testing and migrating the app, and changing that config.

#### Scenario: A project without wtctl
- **WHEN** an agent that has the skill works in a project that has no config of wtctl
- **THEN** the description tells it that the skill does not apply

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

### Requirement: What the skill leaves to the user
The skill SHALL tell the agent to run `wtctl detach --yes` only when the user says that the task is
finished, and `wtctl cleanup` only when the user asks for it. When a value of the vault is missing,
the skill SHALL tell the agent to ask the user to run `wtctl vault set`, and never to ask for the
value itself.

#### Scenario: The tests have passed
- **WHEN** the agent has finished its work and the user has not said that the task is finished
- **THEN** the skill has told it to leave the environment in place

#### Scenario: A missing secret
- **WHEN** `wtctl attach` warns that `STRIPE_KEY` is missing in the vault
- **THEN** the skill has told the agent to ask the user to run `wtctl vault set STRIPE_KEY`

### Requirement: What the skill says about the config
To change the config, the skill SHALL tell the agent to read `wtctl schema`, and to run `wtctl
validate` afterwards. It SHALL say that the config on the base branch stays in force, and how to try
the changed one in the worktree.

#### Scenario: A changed config
- **WHEN** the agent has changed `wtctl.yaml` on a branch
- **THEN** the skill has told it to try the change with `wtctl attach --config`

### Requirement: Commands in the skill
Every command and flag of wtctl that the skill names SHALL exist in the wtctl that carries it.

#### Scenario: A flag is renamed
- **WHEN** a flag that the skill names is renamed in wtctl, and the skill is not changed
- **THEN** the tests of wtctl fail

### Requirement: The agents
wtctl SHALL know these agents by these names, and the folder in the home folder where each looks for
skills:

- `~/.claude/skills`: `claude`
- `~/.agents/skills`: `codex`, `copilot`, `gemini`, `antigravity`, `opencode`, `amp`, `goose`, `zed`,
  `warp`, `devin`, and `other` for any other agent that reads this folder
- `~/.cline/skills`: `cline`
- `~/.kiro/skills`: `kiro`

When one of these folders is a symbolic link to another, their agents SHALL count as sharing one
folder.

#### Scenario: Agents that share a folder
- **WHEN** `wtctl skill install --agents codex` has succeeded
- **THEN** the skill is there for Zed and Antigravity too, because they read the same folder

#### Scenario: A folder linked to another
- **WHEN** `~/.claude/skills` is a link to `~/.agents/skills`, the skill is installed, and `wtctl
  skill remove --all` is run
- **THEN** the command succeeds, and its output names the folder once, with Claude Code and Codex

### Requirement: Installing the skill
`wtctl skill install --agents <names>` SHALL write the skill for each of the agents, which are
separated by commas, and SHALL create the folders that are missing. It SHALL also bring every other
installed copy up to date, and SHALL remove none. It SHALL ask nothing, and SHALL need neither a
repository nor a server.

#### Scenario: Outside a repository
- **WHEN** `wtctl skill install --agents claude` is run in a folder that is in no git repository, and
  no server is running
- **THEN** `~/.claude/skills/wtctl/SKILL.md` exists, and no other skill folder was created

#### Scenario: Another agent later
- **WHEN** the skill is installed for `claude`, and `wtctl skill install --agents kiro` is run
- **THEN** it is installed for both

#### Scenario: Run again
- **WHEN** the same command is run twice
- **THEN** the second succeeds and changes no file

#### Scenario: An unknown agent
- **WHEN** `wtctl skill install --agents claude,nope` is run
- **THEN** the command fails with the error code `usage`, and the message lists the names wtctl knows
- **AND** nothing was installed

### Requirement: Choosing from a list
Without `--agents`, `wtctl skill install` SHALL show a list on the terminal in which the user ticks
agents. Agents that share a folder SHALL be one entry, and each entry SHALL name its folder. After
the return key, the skill SHALL be installed and up to date for every entry that is ticked, and
removed from every other one. The list SHALL NOT be on standard output.

#### Scenario: Ticking another entry
- **WHEN** the skill is installed for `claude`, and the user ticks the entry of `kiro` too
- **THEN** it is installed for both

#### Scenario: Unticking an entry
- **WHEN** the skill is installed for `claude` and `kiro`, and the user unticks the entry of `kiro`
- **THEN** it is removed for `kiro`, and the output names the folder

#### Scenario: Nothing is ticked
- **WHEN** the skill is not installed, and the user presses the return key with no entry ticked
- **THEN** the command succeeds and changes nothing

### Requirement: What is ticked at first
When the skill is installed anywhere, the list SHALL start with exactly the entries that have it
ticked. When it is installed nowhere, it SHALL start with those ticked whose agents are found on the
machine. An entry with an agent that is found SHALL say so.

#### Scenario: The first run
- **WHEN** the skill is installed nowhere, the home folder holds `.claude`, and `wtctl skill install`
  is run
- **THEN** the entry of `claude` is ticked, and that of `kiro` is not

#### Scenario: An agent that came later
- **WHEN** the skill is installed for `claude`, the home folder has got a folder `.kiro` since, and
  `wtctl skill install` is run
- **THEN** the entry of `kiro` says that it was found, and is not ticked

### Requirement: Leaving the list
When the user leaves the list with the escape key, the command SHALL change nothing and fail with the
error code `not_confirmed`. When a signal ends it, as with Ctrl-C, it SHALL change nothing, and the
terminal SHALL be as it was before, also when the signal comes while the list is being drawn. The
command SHALL end by the signal that it was sent.

#### Scenario: The escape key
- **WHEN** the user unticks an entry and presses the escape key
- **THEN** the command fails with the error code `not_confirmed`, and the skill is still installed

#### Scenario: Ctrl-C
- **WHEN** the user presses Ctrl-C while the list is shown
- **THEN** no file has changed, and the terminal shows its cursor and what is typed

#### Scenario: A signal while the list appears
- **WHEN** another program sends `SIGTERM` to the command just as the list appears
- **THEN** the command ends by `SIGTERM`, and the terminal shows its cursor and what is typed

### Requirement: Nobody to choose
When standard input or standard error is not a terminal, `wtctl skill install` without `--agents`
SHALL change nothing and fail with the error code `no_terminal`. The message SHALL name `--agents`
and the names it takes.

#### Scenario: A script
- **WHEN** a script runs `wtctl skill install` without a terminal
- **THEN** the command fails with the error code `no_terminal`, and the message names `--agents`

### Requirement: Removing the skill
`wtctl skill remove --agents <names>` SHALL remove the skill from the folders of these agents, and
`wtctl skill remove --all` from every folder that wtctl knows. It SHALL ask nothing. Exactly one of
the two flags SHALL be given. The output SHALL name every agent that wtctl knows to read a folder
from which the skill was removed.

#### Scenario: Agents that share a folder
- **WHEN** `wtctl skill remove --agents codex` is run and the skill is installed
- **THEN** `~/.agents/skills/wtctl` is gone, and the output names Zed too

#### Scenario: It is not installed
- **WHEN** `wtctl skill remove --agents kiro` is run and the skill is not installed for `kiro`
- **THEN** the command succeeds and says so

#### Scenario: No flag
- **WHEN** `wtctl skill remove` is run
- **THEN** the command fails with the error code `usage`, and nothing was removed

### Requirement: Only what wtctl wrote
wtctl SHALL replace or remove only a skill that carries its mark, and SHALL leave any other file in
that folder. When `install`, or `remove` with `--agents`, concerns a folder that holds another skill
called `wtctl`, a symbolic link of that name, or a `SKILL.md` in it that is a symbolic link, it SHALL
change nothing at all and fail with the error code `skill_exists`. The message SHALL name the path.
`remove --all` SHALL pass over it.

#### Scenario: A skill of somebody else
- **WHEN** `~/.kiro/skills/wtctl/SKILL.md` was written by the user, and `wtctl skill install --agents
  claude,kiro` is run
- **THEN** the command fails with the error code `skill_exists`, and the file is unchanged
- **AND** the skill was not installed for `claude` either

#### Scenario: A file beside the skill
- **WHEN** the user has put `notes.md` beside an installed `SKILL.md`, and the skill is removed
- **THEN** `SKILL.md` is gone and `notes.md` is still there

#### Scenario: A linked file
- **WHEN** `~/.claude/skills/wtctl/SKILL.md` is a link to a copy of the skill in another folder, and
  `wtctl skill install --agents claude` is run
- **THEN** the command fails with the error code `skill_exists`, and the link and the copy are
  unchanged

#### Scenario: A version of the user's own
- **WHEN** the user has taken the mark out of an installed skill
- **THEN** wtctl no longer replaces or removes that file

### Requirement: A skill that cannot be written
When the home folder is not known, or a skill cannot be read, written or removed, the command SHALL
fail with the error code `skill_failed`, and the message SHALL name the path. An agent SHALL never
find a part of a skill. The command SHALL go on with the other folders, and the message SHALL say
what was done there. Running the command again SHALL complete the work.

#### Scenario: A folder that is read-only
- **WHEN** `~/.kiro/skills` cannot be written to and `wtctl skill install --agents kiro` is run
- **THEN** the command fails with the error code `skill_failed`, and the message names the folder

#### Scenario: Another copy cannot be replaced
- **WHEN** an old skill in `~/.agents/skills` cannot be replaced, and `wtctl skill install --agents
  claude` is run
- **THEN** the skill is installed for `claude`
- **AND** the command fails with the error code `skill_failed`, and the message names both files

### Requirement: The output of the skill commands
In JSON, `data` of both commands SHALL hold `skills`, a list of objects sorted by path. Each SHALL
hold the `path` of the file, `agents`, the names of those that read it, and `action`. For `install`,
the action SHALL be `installed`, `updated`, `unchanged` or `removed`, and the list SHALL hold every
folder that has the skill or had it before. For `remove`, it SHALL be `removed` or `not_installed`.

#### Scenario: Installed for the first time
- **WHEN** `wtctl skill install --agents claude --json` is run and the skill is installed nowhere
- **THEN** `data.skills` holds one object, whose `agents` is `["claude"]` and whose `action` is
  `installed`

#### Scenario: The human form
- **WHEN** the same is run without `--json`
- **THEN** the output names Claude Code and the path of the file

### Requirement: Refreshing the skill
When the server starts, it SHALL replace every installed skill whose text differs from the one it
carries, before it answers the first request. It SHALL do so however it was started. It SHALL NOT
write a skill whose text is the same, and SHALL say in its log which ones it replaced.

#### Scenario: After an upgrade
- **WHEN** the skill of an older version is installed for `claude` and `kiro`, and `wtctl server
  restart` has returned
- **THEN** both files hold the text of the new version
- **AND** the log of the server names both

#### Scenario: Nothing has changed
- **WHEN** the installed skill has the text of the server, and the server is started
- **THEN** the file is not written

### Requirement: What the server leaves alone
The server SHALL NOT install the skill for an agent that does not have it, and SHALL NOT remove one.
It SHALL NOT change a skill that does not carry the mark of wtctl, one behind a symbolic link of the
name `wtctl`, or a `SKILL.md` that is a symbolic link.

#### Scenario: The skill was removed
- **WHEN** the folder `~/.claude/skills/wtctl` was deleted, and the server is started
- **THEN** the folder is not there

#### Scenario: The skill was never installed
- **WHEN** the server is started on a machine where the skill is installed nowhere
- **THEN** it creates nothing in the folders of the agents

#### Scenario: A version of the user's own
- **WHEN** the user has taken the mark out of an installed skill, and the server is started
- **THEN** the file is unchanged

### Requirement: A skill that cannot be refreshed
When an installed skill cannot be read or replaced, the server SHALL say so in its log with the path
and the reason, SHALL go on with the other ones, and SHALL start.

#### Scenario: A file that cannot be replaced
- **WHEN** an old skill is installed for `claude` in a folder that is read-only, and another for
  `kiro`, and `wtctl server start` is run
- **THEN** the command succeeds
- **AND** the skill for `kiro` is new, and the log names the path of the other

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

### Requirement: What the skill says about suspending
The skill SHALL say that a suspended environment keeps its data, that `wtctl exec` starts it again, and that `wtctl attach`
does so for an app that is started without wtctl. It SHALL tell the agent to run `wtctl suspend` only when the user asks for
it, and to suspend other worktrees only when the user names them or asks for all, because other agents can be at work there.

#### Scenario: A database that does not answer
- **WHEN** the environment is suspended, and an agent looks for the reason why the database does not answer
- **THEN** the skill has told the agent that `wtctl status` says so, and which commands start it again

### Requirement: What the skill says about a full pool
When `lease` fails with `pool_full`, the skill SHALL tell the agent to stop, to show the user which worktrees there are, and to ask
which one can be given back. It SHALL tell the agent not to create a worktree in another way, not to detach the worktree of another
session on its own, and not to change the user's settings.

#### Scenario: A full pool
- **WHEN** an agent runs `wtctl lease fix-search`, and the command fails with the error code `pool_full`
- **THEN** the skill has told the agent to ask the user, and not to run `git worktree add`

### Requirement: What the skill says about a newer version
When `wtctl status` tells of a newer version, the skill SHALL tell the agent to mention it to the user once, at the end of the task, and to offer
the upgrade. Before that, the agent SHALL look at `wtctl status` again, because another one may have upgraded meanwhile. The skill SHALL tell it
to upgrade only when the user says so, and SHALL say why: for a moment, no agent on the machine has a server.

#### Scenario: A newer version
- **WHEN** `wtctl status` has told an agent of a newer version at the start of its work
- **THEN** the skill has told it to do the work first, and not to run the install script by itself

#### Scenario: Another agent was faster
- **WHEN** wtctl was upgraded while the agent worked
- **THEN** the skill has told it to look again, and it has nothing to mention
