# Design

## Context

`wtctl init` creates `wtctl.yaml` and the folders of the hooks, for the project to commit. When there is a config, it names
it and changes nothing. It works without a server.

Which instruction files an agent reads, according to the documentation of each in December 2026:

| Agent | Reads |
| --- | --- |
| Amp, Antigravity, Cline, Codex, Copilot, Devin, goose, Kiro, OpenCode, Warp, Zed | `AGENTS.md` |
| Claude Code | `CLAUDE.md`, `.claude/CLAUDE.md` and `CLAUDE.local.md`. `AGENTS.md` only when there is none of these, also in the folders above |
| Gemini CLI | `GEMINI.md`, or the names under `context.fileName` in its settings |

Three of the first group skip `AGENTS.md` for another file: Warp for `WARP.md`, Codex for `AGENTS.override.md`, and Zed for
the first it finds of an older set, such as `.rules` and `.cursorrules`.

## Goals / Non-Goals

**Goals:**

- An agent that starts in a new worktree knows that it has to attach it, whichever tool created the worktree.
- A person can run `init` in any project, and sees in `git diff` nothing but what it says.

**Non-Goals:**

- Forcing an agent. It can overlook an instruction. Where a harness has a setup hook, the snippet of AGT-5 is the surer way.

## Decisions

### 1. Writing the files, and not only printing the text

A printed text is easily forgotten, and then no agent ever sees it. `init` already writes files that the project reviews and
commits, so one more is no surprise. It says which files it changed, and the flag leaves the step out.

The principle that wtctl modifies only what it created gets a second exception. It is narrow: one command that a person runs,
an addition at the end, between two marks.

*Alternative:* ask on the terminal. Agents run `init` too, and have none. The change is not committed, and is easy to take
back.

### 2. Which files

`AGENTS.md` always gets the block. `CLAUDE.md` and `.claude/CLAUDE.md` get it when Claude Code would otherwise not see it:
the file is there, and does not import `AGENTS.md`. An import is a word of its own such as `@AGENTS.md`, `@./AGENTS.md` or,
in `.claude`, `@../AGENTS.md`. In backticks, Claude Code does not count it, and neither does wtctl.

A `CLAUDE.md` that git ignores is the file of one person, and is left alone. No other worktree has it, so Claude Code reads
`AGENTS.md` there. An ignored `AGENTS.md` gets the block, because it helps in this worktree, and a warning says that a commit
leaves it out. The CLI asks git, and hands the answer to the module that writes the files.

Only the root of the worktree is looked at. Agents read the file there also when they work in the folder of an app.

*Alternative:* add `@AGENTS.md` to `CLAUDE.md`. This would bring all of `AGENTS.md` into a file whose owner has kept them
apart.

*Alternative:* `GEMINI.md` in the same way. It is one agent of 13, one setting makes it read `AGENTS.md`, and the skill works
there too.

### 3. The block

It names the two commands that matter, and the skill for all else. So it helps an agent that has no skill, and rarely has to
change. `attach` can be run at any time, so the text needs no condition.

A file has the block when a line of it is `<!-- wtctl:start -->`. Then nothing is written. A project can thus change the
text, or keep the two marks with nothing between them to have none.

*Alternative:* replace a block that differs from that of this wtctl. Edits would be lost, or wtctl would have to know every
text that it ever had.

### 4. Changing a file of the project

The block is added at the end, after an empty line, with the line ending that the file uses. What was there stays byte for
byte, and so do the permissions. When writing fails half-way, the file gets its old length back. A new file that cannot be
written whole is removed, as for the folders of the hooks.

A file with a NUL byte is most likely in UTF-16. The block would be unreadable there, so it is a warning.

wtctl writes through no symbolic link, as everywhere in a worktree. A link to another of these files needs nothing:
`CLAUDE.md` is often a link to `AGENTS.md`, or the other way round. When `AGENTS.md` is the link, `CLAUDE.md` gets the block,
and both names lead to it. A link to anything else is a warning that names the
file and the target. It is no longer given once somebody has added the block there.

### 5. When it fails

A file that cannot be changed is a warning, and `init` succeeds. The config is what the project needs, and it is there. The
warning names the file and the reason. The next `init` tries again, because it also adds a missing block where there is a
config.

This comes after the config. When the config cannot be written, no file of the project was changed.

Nothing is added when `init` finds the config only on the base branch, and not in the worktree, or when it fails because of
`--base-branch`. In the first case, the worktree has an old branch, and the block belongs beside the config.

### 6. Output

In JSON, `agent_files` lists the paths of the files that were changed, and `warnings` has the same form as in `attach`. Both
are always there. In human form, `init` prints a line for each file, and says to commit it.

### 7. Platforms

Nothing differs between Linux and macOS. macOS usually ignores the case of a name, so `Agents.md` there is `AGENTS.md`, for
the agents too. On Windows, git can check out a link as a text file with the path in it. The block would then be added to
that text. This has to be looked at when Windows is planned.

## Risks / Trade-offs

- [A teammate has no wtctl, and their agent reads that it has to run it] → The same teammate cannot use `wtctl.yaml` either.
  The project has decided for wtctl when it commits both. The text can be edited.
- [`CLAUDE.md` shows `@AGENTS.md` only as an example in a block of code] → It counts as an import, and the block is missing
  there. This is rare, and reading Markdown for it is not worth it.
- [`CLAUDE.local.md` alone keeps Claude Code from reading `AGENTS.md`] → It is the file of one person. The README says to
  import `AGENTS.md` there.
- [The instruction reaches a new worktree only from a branch that has it] → The same goes for the config, and `init` says to
  commit both.
