---
title: Reuse worktrees
description: Worktrees that keep their dependencies and caches from task to task.
summary: Keep caches from task to task
group: Guides
order: 7
search:
  title: Reuse git worktrees and keep node_modules
  description: Lease git worktrees that keep node_modules and build caches from task to task, so that only the first start is slow.
---

A new worktree has no installed dependencies and no build caches, so every task starts with a long wait. With this
guide, you use the same few worktrees again and again, and only the first start is slow.

## Get a worktree

`wtctl lease` hands you a worktree on the branch that you name, with an environment:

```console
$ wtctl lease fix-search
```

It takes one that nobody uses, or creates one when there is none. The output names its folder. Go there and work.

A branch that exists already is checked out as it is. Any other name becomes a new branch, which starts at your base
branch. To start it from another one, add `--from`:

```console
$ git fetch
$ wtctl lease new-cart --from origin/main
```

wtctl never fetches by itself. The config has to be committed on the base branch.

## Give it back

When the task is done, commit your work.

> **This deletes the databases of the worktree, but not your code**
>
> A worktree with changes that you have not committed stays as it is. It is not handed out again until you have dealt
> with them.

Then run this in the worktree:

```console
$ wtctl detach
```

The folder stays, with everything that git ignores, such as `node_modules` and build caches. The next `wtctl lease` uses
it again. `wtctl status --all` shows which worktrees are free.

## Copy caches into new worktrees

The first start can be faster too. Name what a new worktree needs from your main checkout, and wtctl copies it:

```yaml title="wtctl.yaml"
copy:
  - node_modules/
```

This works with `wtctl attach` as well. A copy takes no extra space at first on macOS, and on Linux with XFS or Btrfs.
On ext4, which most Linux systems use, it takes all of it.

Leave out caches that hold absolute paths, such as `.venv` of Python. A copy of them still points at the main checkout.

## Set a maximum

wtctl creates a worktree whenever none is free. To set a limit for each repo on your machine, create this file:

```yaml title="~/.config/wtctl/settings.yaml"
pool:
  max_size: 5
```

When the limit is reached, `wtctl lease` fails, and says what you can give back. It never removes a worktree. To delete
a free one yourself, use `git worktree remove`.

## Where the worktrees are

They are in `.wtctl/local/worktrees` in your main checkout, which git ignores.

> **`git clean -ffdx` deletes them**
>
> Run in the main checkout, this deletes all of these worktrees, with work that you have not committed. With a single
> `f`, as in `git clean -fdx`, git leaves them alone.

To keep them outside the repo, name a folder beside it. The path starts at the main checkout:

```yaml title="wtctl.yaml"
worktree_folder: ../shop-worktrees
```

This is for new worktrees. Those that are there already stay where they are, and are used again. To move on, delete them
with `git worktree remove` once they are free.
