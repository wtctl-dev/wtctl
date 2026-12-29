# Design

## Context

`add-docs` brings the section, the styles and the check of links and examples. The README has the content of every guide, written as
one long page.

## Goals / Non-Goals

**Goals:**

- A reader finds the answer to one task on one page.

**Non-Goals:**

- Everything that the README says. Rare cases stay there until it is shortened.

## Decisions

### 1. One guide for one task

A guide starts with the result, then shows the config, the commands, and what to watch out for. What several guides need, such as
the main config, is on the reference pages, and the guides link to it.

### 2. Suspending and the vault have no page of their own

Suspending only does something for containers, so it is in "Docker Compose". The vault holds the values that must not be in a
committed config, which a reader meets in "Env files". The list stays as designed, at seven guides.

### 3. After "Get started" comes "Coding agents"

The next page is normally the next one in the list. "Get started" names another one in its front matter, because most readers use
wtctl for their agents.

### 4. Platforms

The guides are the same for Linux and macOS. "Reuse worktrees" says that a copy takes no extra space on macOS, XFS and Btrfs, and
all of it on ext4.

## Risks / Trade-offs

- [A guide leaves out a case that somebody needs] → It links to the reference pages, which are complete.
- [The commands of a guide are not checked by a script, only its configs] → Each is run once by hand in this change. Running them in
  a script would need Docker and Postgres for a website.
