# Design

## Context

wtctl has a state directory and a runtime directory, each with one rule for Linux and macOS. The project config is YAML, and its
reader reports a mistake with the file, the line and the key.

`lease` takes a free worktree or creates one. A lease is recorded nowhere but in the folder of the worktree, so counting the pool
means looking at each worktree that git lists.

## Goals / Non-Goals

**Goals:**

- One file for all settings of the user, which can be kept with other dotfiles.
- A maximum that holds also when several agents lease at once.

**Non-Goals:**

- Making room in a full pool.

## Decisions

### 1. The file

`settings.yaml` is in `$XDG_CONFIG_HOME/wtctl`, or in `~/.config/wtctl` when the variable is not set or not an absolute path. The
rule is the same on macOS, as for the state directory. It has another name than `wtctl.yaml`, so that nobody takes one for the
other.

wtctl never creates or changes it. It may be a symbolic link, as dotfiles often are. One that leads nowhere is an error, because the
user has settings that would otherwise silently be missing.

*Alternative:* the state directory. It holds the database and the key of the vault, which nobody should keep with dotfiles.

*Alternative:* settings in the database, with a command to change them. They could not be copied to another machine or commented.

### 2. Mistakes are errors

An unknown key, a wrong type and a value out of range are errors, as in the project config, with file, line and key. A setting
with a typing mistake would otherwise silently do nothing.

Only a command that needs a setting reads the file. So a mistake in it stops `lease`, and not `exec`. `lease` reads it before it
changes anything, also when a worktree is free. Otherwise the mistake would show only on the day on which the pool is full.

`wtctl validate` does not look at the file. It checks the project, and gives everybody the same answer.

*Alternative:* a warning, and the default in place of the setting. For a maximum, this means no maximum.

### 3. What counts for the maximum

The maximum is for one pool, which is that of one repository on this machine. It counts every worktree of the pool whose folder is
there: leased, free or unfinished. All of them take space.

`lease` takes a free worktree first, as before. Only when it would create one does it compare. A free worktree can be there all the
same, such as one in which git cannot switch the branch. The error therefore names the numbers of all three.

`max_size` is a whole number from 1. Without a pool, nobody would run `lease`.

*Alternative:* one maximum for the whole machine. The server would have to know every pool, and one project could take all places
of another.

### 4. Several leases at once

Two commands that count at the same moment would both create the last worktree. So `lease` holds a lock while it counts and creates,
on a file in `.wtctl/local` of the main checkout. The others wait, and say so on standard error. It lasts only as long as
`git worktree add`. The branch and the environment come after it. Without a maximum, there is no lock, and nobody waits.

Whoever has the lock looks for a free worktree once more before it counts. One can have been given back in the meantime, and the
command would otherwise fail beside it.

A worktree that another `lease` is about to hand out has no environment yet, and looks free. It counts as leased in the error, which
the lock on the worktree itself tells. Otherwise the error would say that one is free, and nobody could get it, or that there is
unfinished work, while git is checking the branch out. So `lease` locks only a worktree that looks free, and then looks again.

Two commands can also ask for the same new branch. Git refuses the second one, and says only that the branch is there. `lease` then
looks which worktree has it, and names that one, as it does when the branch was there from the start.

The file stays when the main checkout is detached, as the pool itself does.

### 5. Agents

A maximum is worth nothing when an agent gets around it. It could run `git worktree add`, detach the worktree of another session,
which deletes the data there, or raise the maximum. So the skill tells it to stop and to ask the user, who decides what is given
back. The error names the same ways out for a person.

### 6. Platforms

There is nothing here that differs between Linux and macOS. On Windows, the folder would be that of `APPDATA`.

## Risks / Trade-offs

- [A shell with `XDG_CONFIG_HOME` and a program without it read two files] → The same goes for the state directory. The error names
  the file, and the README names the rule.
- [A full pool stops an agent in the middle of its work] → This is what the maximum is for, and there is none unless the user sets it. The
  agent tells the user, and the message says what to do.
