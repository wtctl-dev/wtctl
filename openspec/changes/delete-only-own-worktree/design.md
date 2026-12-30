# Design

## Context

`Free::create` in `src/cli/pool/free.rs` creates an empty folder with the lowest free number, and has git fill it. Only one command can
create the folder, so its path is safe for as long as the folder is there.

What happens to the folder when `git worktree add` fails:

| Git fails | The folder |
| --- | --- |
| before it makes anything, such as for a commit that does not exist | is still there and empty |
| halfway | was deleted by git |
| in a `post-checkout` hook | is still there, with a complete worktree |

In the first and the last case, `lease` has to delete it. In the second, it is gone, and its name is free for another `lease`. Today,
`delete` runs `git worktree remove --force` on the path in all three.

## Goals / Non-Goals

**Goals:**

- `lease` never deletes a folder that it has not created.

**Non-Goals:**

- Keeping the name for the command after git has deleted the folder. Another `lease` may have it.

## Decisions

### 1. The folder is held open, and compared before it is deleted

`create_root` opens the folder that it has created, and returns it together with its path, as one type. This type deletes the folder, and
first compares the file number of the open folder with that of the folder at the path. `wtctl_platform::file_number` is there already.

It has to stay open. On ext4, a folder that is deleted and created again got the same number in 200 of 200 tries, and in none of 200 while
the first one was held open. Git keeps the folder when it fills it, so a worktree that was created has the same number as before.

Nothing can come between the comparison and the deletion. Git has ended by then, and no other `lease` can create a folder that is there.

When the folder cannot be opened or compared, it is not deleted. An empty folder or a worktree that is left over does less harm than one
that is lost.

*Alternatives:*

- *Not deleting anything when git has failed.* After a hook that fails, a worktree would stay for good that belongs to no pool.
- *A lock for each name.* It would leave a file for every name, and all versions of wtctl would have to use it.
- *Names that are never used twice.* The spec promises the lowest free number.
- *Looking for the mark of the pool in the folder.* Another `lease` writes it only once git has finished, so there would still be a gap.

### 2. Platforms

It is the same on Linux and macOS. File numbers, and opening a folder like a file, are Unix facilities. Windows has an identifier for a
file as well, and needs a flag to open a folder. Opening it goes into `wtctl-platform`, next to `file_number`, if it needs more than the
standard library there.

### 3. Tests

One test through the binary, with a program in place of git, as the order of events has to be forced. For `git worktree add`, it deletes
the folder, runs another `wtctl lease` to its end, and fails with the words of git. After that, the worktree of the other lease has to be
there.

The case of a hook has a test already, `a_hook_of_the_repository_that_fails_leaves_no_worktree`. The one in which git makes nothing is
checked by hand.

## Risks / Trade-offs

- [A file system that gives the same number to two folders, such as some network ones] → The folder is deleted, as today.
