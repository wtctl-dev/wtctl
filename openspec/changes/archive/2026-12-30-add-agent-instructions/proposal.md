# Proposal

## Why

A coding agent often starts in a worktree that its harness has just created, and that worktree has no environment. The skill
tells the agent to run `wtctl attach`, but only where a person has installed it, and only when the agent decides to load it.

Agents read one kind of file at the start of every session: the instructions of the project. Of the 13 agents for which wtctl
can install the skill, 11 read `AGENTS.md` by default. Claude Code reads it when the project has no `CLAUDE.md`, and Gemini
CLI when it is told to. No hook is as widespread. Four agents have one for a new worktree, and each has another form.

This change belongs to phase 1.

## What Changes

- `wtctl init` adds a short block to the end of `AGENTS.md` at the root of the worktree, and creates the file when there is
  none:

```md
<!-- wtctl:start -->
This project uses wtctl. In every worktree, run `wtctl attach` before you run, test or
migrate the app, and run those commands through `wtctl exec`. Use the wtctl skill if you have it.
<!-- wtctl:end -->
```

- It adds the same block to `CLAUDE.md` and `.claude/CLAUDE.md`, when the file is there and does not import `AGENTS.md`. It
  never creates one, because Claude Code would then no longer read `AGENTS.md` by itself.
- A file that has the block is left alone, also when somebody has edited it. Everything else in a file stays as it is.
- In a project that has a config, `init` adds the block too. Until now, it changed nothing there.
- `init` names the files that it changed, and says to commit them. `--no-agent-instructions` leaves this step out.

### Out of scope

- `GEMINI.md`, and the files of other agents that can stand in the way of `AGENTS.md`, such as `WARP.md` and `.cursorrules`.
  The README says what to do.
- `CLAUDE.local.md`, and files outside of the worktree. They belong to one person.
- Bringing a block up to date after an upgrade of wtctl, and removing it. The skill has the details, and wtctl keeps that one
  up to date.
- Adding the block in `attach` or `lease`. They run in every worktree, and would leave a change there that nobody asked for.
- Snippets for the setup hooks of single agents (AGT-5). They are documentation.

### Requirements delivered

- **AGT-8**, which is new. Its text is proposed here: "(phase 1) `wtctl init` adds a short instruction to the files that
  coding agents read in every session, so that an agent without the skill attaches its worktree too. It changes nothing else
  in them."

This change also corrects `docs/prd.md`:

- **POOL-10**, the worktree hooks of Claude Code, moves to "Direction, not yet committed". They would serve a single agent,
  which does not give back the worktrees of its subagents. `add-claude-worktree-hooks` leaves the plan of phase 4.
- **CFG-9** and "Setting up a project" name the instruction.

### A principle that changes

The constitution says that wtctl only modifies what it created, with one exception, an env file that the config names.
`AGENTS.md` can be a file of the project, so this change adds a second exception to `docs/constitution/product-principles.md`
and `openspec/config.yaml`: "`wtctl init` adds a marked block to the instruction files of coding agents, and changes nothing
else in them."

### Open questions settled

None of `docs/prd.md`.

## Capabilities

### New Capabilities

- `agent-instructions`: the block, the files that get it, what `init` says about them, and what happens when one cannot be
  changed.

### Modified Capabilities

- `project-config`: what `init` creates, and what it does in a project that has a config.

## Impact

- **Code:** `init` in the CLI, and a module of its own for the instruction files.
- **Public interface:** the flag `--no-agent-instructions`, and `agent_files` and `warnings` in the JSON of `init`. No error
  code is new.
- **Documents:** the README, `docs/prd.md`, and the two files that hold the principle.
- **Dependencies:** none are new.

## Depends on

None
