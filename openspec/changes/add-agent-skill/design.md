# Design

## Context

See `proposal.md` for the motivation, and `specs/` for the behaviour.

Each coding agent reads skills from folders of its own. This is what the documentation of each said
on 2026-12-23 about the home folder:

| Agent | Folder used here | Source |
| --- | --- | --- |
| Claude Code | `~/.claude/skills` | [code.claude.com](https://code.claude.com/docs/en/skills) |
| Codex | `~/.agents/skills` | [learn.chatgpt.com](https://learn.chatgpt.com/docs/build-skills) |
| GitHub Copilot | `~/.agents/skills` | [docs.github.com](https://docs.github.com/en/copilot/concepts/agents/about-agent-skills) |
| Gemini CLI | `~/.agents/skills` | [geminicli.com](https://geminicli.com/docs/cli/skills) |
| Antigravity | `~/.agents/skills` | [antigravity.google](https://antigravity.google/docs/skills) |
| OpenCode | `~/.agents/skills` | [opencode.ai](https://opencode.ai/docs/skills) |
| Amp | `~/.agents/skills` | [ampcode.com](https://ampcode.com/docs/markdown/customize/skills) |
| Goose | `~/.agents/skills` | [goose-docs.ai](https://goose-docs.ai/docs/guides/context-engineering/using-skills/) |
| Zed | `~/.agents/skills` | [zed.dev](https://zed.dev/docs/ai/skills) |
| Warp | `~/.agents/skills` | [docs.warp.dev](https://docs.warp.dev/agent-platform/capabilities/skills) |
| Devin CLI | `~/.agents/skills` | [docs.devin.ai](https://docs.devin.ai/cli/extensibility/skills/overview.md) |
| Cline | `~/.cline/skills` | [docs.cline.bot](https://docs.cline.bot/features/skills) |
| Kiro | `~/.kiro/skills` | [kiro.dev](https://kiro.dev/docs/skills) |

Several of them have a folder of their own too. Where an agent reads the shared one, wtctl uses that.

**Cursor is not in the list.** The addresses of its documentation lead to that of another product,
so its folder could not be confirmed. The page there names `~/.agents/skills`, which `other` covers.
Adding it later is one line.

## Goals / Non-Goals

**Goals:**

- An agent that has loaded the skill can start at once.
- Supporting another agent is one more entry in one list, and no other code changes.

**Non-Goals:**

- Knowing every agent. `other` covers those that read the shared folder.
- Different texts for different agents.

## Decisions

### 1. The whole text is in the skill

*Alternative:* a skill of a few lines that sends the agent to a command, which prints the rest. It
would never be out of date, but costs every session a call before the work starts. The maintainer
decided against it.

*Alternative:* a skill in the repository. Every upgrade would mean a commit in every project, and
teammates with different versions of wtctl would share one text.

### 2. The text

It is a file in the crate, built in with `include_str!`, as the schema of the config is. This is the
draft. Its wording may still change, and what it says follows `specs/`.

```markdown
---
name: wtctl
description: Runs the app, its tests and its migrations in the environment that wtctl gives this git worktree, with its own databases, ports and variables. Use it only in a project that has a `wtctl.yaml` or `wtctl.yml`, before you run, test, migrate or seed the app there, when a port or a database is taken, and to change that config. Not for projects without such a file.
metadata:
  generated-by: wtctl
---

<!-- wtctl writes this file and replaces it after an upgrade. Your changes would be lost. To keep a
version of your own, remove the line `generated-by`. -->

# wtctl

wtctl gives every git worktree an environment of its own: databases, ports and variables. Other
worktrees have theirs, so you can work beside other agents without a clash.

## Start

1. Run `wtctl status`. If the worktree has no environment, run `wtctl attach`.
2. If `attach` created or rebuilt a database, it is empty. Run the project's migrations and seeds
   through `wtctl exec`.

If a command says that no server is running, run `wtctl server start` and repeat the command. If it
says that the server has another version, run `wtctl server restart` and repeat it. Do both without
asking. Tell the user only if that fails.

## Work

- Run everything that needs the environment through wtctl, such as the app, its tests and its
  migrations: `wtctl exec npm test`. For a command line with `&&` or a variable in it, use
  `wtctl exec sh -c '...'`.
- `wtctl exec --variant test` uses the values of the variant `test`, and `--namespace web` those of
  the app `web`. The config says which there are.
- `wtctl env` prints the variables. They can hold secrets, so do not repeat them to the user.
- Take ports, names of databases and addresses from the variables. Never write one into the code, and
  never copy one or an env file from another worktree.
- When a command of wtctl fails, do what its message says. Pass its warnings on to the user.
- When a value of the vault is missing, ask the user to run `wtctl vault set NAME`. Never ask for the
  value itself.

## Change the config

1. Read `wtctl schema`. It describes every setting.
2. Edit the config, and run `wtctl validate`.
3. The config on the base branch stays in force until yours is merged. To try yours in this worktree,
   run `wtctl attach --config wtctl.yaml`. `wtctl attach --default-config` goes back.

A resource whose settings changed is created from scratch, without its data.

## Finish

- Run `wtctl detach --yes` only when the user says that the task is finished. It deletes the databases
  of this worktree.
- Run `wtctl cleanup` only when the user asks for it.

`wtctl <command> --help` has the details. If wtctl is not installed, say so, and do not run the app
without it.
```

A test takes every command of wtctl out of the text and gives it to the parser of the CLI, so the
text cannot name a command or a flag that is gone.

### 3. A crate, `wtctl-skill`

It owns the text, the list of agents, and the files: what is installed, installing, and removing. It
is handed the home folder, and knows nothing of the CLI or the server. Both use it, because the
server refreshes the skill in `add-skill-refresh`. It depends on no other crate of wtctl. The table
of crates in `docs/constitution/rust.md` gets a row for it.

*Alternative:* a module in `orchestrator`, which the CLI and the server also share. That one carries
out the lifecycle of environments, and the skill has nothing to do with it.

Each supported agent is a `Harness`, which holds its configuration, and `HARNESSES` is the list of
them:

```rust
pub struct Harness {
    /// The name that `--agents` takes.
    pub name: &'static str,
    /// The name for people.
    pub label: &'static str,
    /// Where it looks for skills, in the home folder.
    skills: &'static str,
    /// The folder in the home folder that shows that it is on the machine.
    found_by: Option<&'static str>,
}

const HARNESSES: &[Harness] = &[
    Harness { name: "claude", label: "Claude Code", skills: ".claude/skills", found_by: Some(".claude") },
    Harness { name: "kiro", label: "Kiro", skills: ".kiro/skills", found_by: Some(".kiro") },
    // ...
];
```

Everything else comes from the list: the names that `--agents` takes and that an error shows, the
entries on the terminal, and the folders that `install`, `remove` and the server work on. To support
another agent, somebody adds its `Harness`. No other code names an agent. `other` is an entry without
`found_by`.

The files of the crate each have one job:

- `SKILL.md`: the text.
- `harness.rs`: `Harness` and the list.
- `folder.rs`: one skill folder. What is in it is an enum: nothing, a skill of wtctl that is current or
  out of date, or something else. It writes and removes the skill there.
- `skills.rs`: `Skills`, which installs and removes across the folders. It groups the list by the
  folder that `skills` leads to, so agents that share a folder are one, and a new folder needs no entry
  elsewhere.

*Alternative:* a trait that each agent implements. They differ only in names and paths, which is data.
A trait would add about a dozen types with the same methods, and a list of them all the same. If an
agent ever needs another form of the file, that difference becomes a trait in this crate, and the CLI
and the server stay as they are.

*Alternative:* an enum of the agents. Each new one would need a line in every `match` on it.

The home folder comes from `HOME`. `wtctl-platform` reads it, and already ignores a path that is not
absolute.

### 4. The folders are the record

There is no list of the agents that were chosen. A folder that holds the skill was chosen, as in
OpenSpec. Whoever deletes a folder by hand has removed the skill, and no record disagrees with that.

So nobody can say afterwards whether the user ticked Codex or Zed. This does not matter, because they
read the same file.

### 5. The mark

`generated-by: wtctl` in the front matter says that wtctl wrote the file. The standard allows keys of
one's own under `metadata`. Without the mark, the file belongs to the user. A `wtctl` folder that is a
symbolic link counts as the user's too: wtctl never makes one, and through it would change a file
somewhere else. So does a `SKILL.md` that is a link, which wtctl would replace with a file. The folder
`skills` itself may be a link, as in a home folder that is kept in git. When it leads to the folder of
other agents, the two are one place.

All folders that a command concerns are checked before the first is changed. After that, a folder that
cannot be read or changed does not hold up the others: the command does what it can, and then fails.

*Alternative:* a hash of every text that was ever released, as OpenSpec keeps. It tells an edited file
from an untouched one, but grows with every release. The file says that changes are lost.

### 6. Writing

The new text goes into a temporary file in the same folder, which then takes the place of the old one.
An agent reads the old text or the new one. A text that is the same is not written.

Removing deletes `SKILL.md`, and then the folder `wtctl` if nothing else is in it.

### 7. The list on the terminal

`dialoguer` draws it, on standard error. It adds five packages, two of which wtctl has already.
`inquire` does the same with 34. Writing it ourselves would mean raw mode, arrow keys and redrawing.

```
Which coding agents do you use? (space ticks, return confirms, escape cancels)
> [x] ~/.claude/skills   Claude Code (found)
  [x] ~/.agents/skills   Codex, Zed (found), Amp, Antigravity, Devin CLI, Gemini CLI, ...
  [ ] ~/.cline/skills    Cline
  [ ] ~/.kiro/skills     Kiro
```

In an entry, the agents that are found come first. An entry is cut to the width of the terminal,
because a line that wraps is not redrawn properly.

`dialoguer` hides the cursor. On Ctrl-C the process ends by the signal, and the cursor would stay
hidden. `wtctl-platform` catches that signal for `wtctl vault set` already, and the list uses the same
code to show the cursor first.

### 8. Flags only add

`--agents` could have meant the complete list, as the ticks do. Then `--agents kiro` would silently
remove the skill for Claude Code. Removing without the list has a command of its own, whose flags say
what goes.

`remove` does not ask. What it removes comes back with one command.

### 9. Which agents are found

An agent counts as found when its own folder is in the home folder: `.claude`, `.codex`, `.copilot`,
`.gemini`, `.config/opencode`, `.config/amp`, `.config/goose`, `.config/zed`, `.warp`,
`.config/devin`, `.cline` and `.kiro`. It is a hint and decides only what is ticked at first, so it
may be wrong. Antigravity shares `.gemini` with Gemini CLI.

### 10. Platforms

The folders are the same on Linux and macOS. On Windows, the home folder comes from `USERPROFILE`, and
some agents use `%APPDATA%`, so a `Harness` would get a second path there. Replacing a file by renaming
works on all three.

## Risks / Trade-offs

- [An agent changes its folder] → Its entry in the list is corrected, and `install` writes to the new
  one. The old copy stays until it is deleted by hand.
- [Some agents, such as OpenCode, read `~/.claude/skills` and `~/.agents/skills`, and find the skill
  twice] → Both copies are the same.
- [`CLAUDE_CONFIG_DIR` may move the skills of Claude Code. Its documentation does not say so] → wtctl
  uses `~/.claude`. If it turns out to move them, that is a change of its own.
- [An agent has the description in view in every project] → It is short, and says that it is for
  projects with a config of wtctl.
- [An agent may not follow the skill] → The tests cannot show that. Task 4.2 tries it with a real
  agent.
