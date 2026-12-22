# Design

## Context

`attach` reads the config in force, makes the values, writes `.wtctl` and sets the resources up.
All of that is in the CLI, and so is git: `cli::git` is the only module that calls it.
`orchestrator` knows neither git nor the output.

ext4 has no copy-on-write, and a cache can be large. The `target` of wtctl's own repository has
25 GB in about 70,000 files. So the full copy is a normal case, and not an exception.

## Goals / Non-Goals

**Goals:**

- Git decides what a pattern selects, so that wtctl and git never disagree.
- Whatever happens, an item is there completely or not at all.
- One way for every source of patterns, so that `add-worktreeinclude` only adds a source.

**Non-Goals:**

- A setting for how many files are copied at once.
- Guarding against another command in the same worktree at the same time.

## Decisions

### 1. The steps

```
 config in force --> pattern lists --> cli::git: which items?
                                              |
                     .wtctl/copies/<n>  <-- orchestrator::copying
                              |                (clone or copy)
                              +-- rename --> its place in the worktree
```

| Module | Job |
| --- | --- |
| `wtctl-config` | Checks each pattern, and gives it a form that starts at the root |
| `cli::git` | Finds the main checkout, and the items that a list selects there |
| `cli::copies` | Asks for the items of every list, drops duplicates, and builds output and warnings |
| `orchestrator::copying` | Copies items into the worktree, and says how each one ended |
| `wtctl-platform` | Clones one file, and removes folders that are not writable |

`orchestrator::copying` gets the two roots and the items. It does not print. It reports the start
of each folder to a function that it is given.

### 2. Patterns start at the root

Git reads the patterns of `--exclude-from` from the root of the repository, also when it runs in a
folder below. So a pattern of `apps/web` is rewritten by the rules of `.gitignore`:

| In `apps/web` | From the root |
| --- | --- |
| `dist/` | `/apps/web/**/dist/` |
| `/dist` | `/apps/web/dist` |
| `lib/dist` | `/apps/web/lib/dist` |
| `!dist` | `!/apps/web/**/dist` |

A pattern that has a `/` before its end is bound to its folder, and any other one matches at every
depth. Characters of the folder's own name that mean something in a pattern get a `\`. A pattern of
the root namespace stays as it is. `Pattern` is a type of `wtctl-config` that can only be made from
a valid text.

*Alternative:* matching in wtctl, with a crate for `.gitignore`. That would be a second opinion
about what git ignores, and one more dependency.

### 3. Finding the items

For each list, the patterns go to a file in `.wtctl`, and git runs in the main checkout:

1. `git ls-files -z --others --ignored --directory --exclude-standard` lists what git ignores. A
   folder that it ignores as a whole is listed without its content. But git also lists every folder on
   the way to a match. So an entry counts only if no other one is inside it. The exception is a
   folder with a `.gitignore` of its own that makes git ignore everything in it, as many caches have.
   Git lists its content too, but it is one entry. A second listing, of what git neither tracks nor
   ignores, tells whether something in it is not ignored.
2. The same with `--exclude-from=<file>` lists what the patterns select.
3. The items are the entries of step 1 that are selected, or that are in a selected folder. So a
   `node_modules` in a selected folder is one item, also when git does not ignore that folder.
4. What is selected inside a folder of step 1 is an item only if a pattern names where it is. For
   that, step 2 runs again without the patterns that look for a single name at every depth, such as
   `dist/` or `apps/**/dist/`. They would find the `dist` of every package, and leave a
   `node_modules` in the worktree that looks complete and is not. `**/dist/**` is in between: it
   counts in a folder of step 1 that `**/dist/` selects, and in no other one.

Git does not look into a folder that is a repository of its own. So a pattern that goes on below one
selects nothing, and `attach` warns when the pattern spells out the way there. Behind a wildcard, it
stays silent.

*Alternative:* listing inside each such repository too. That is one more rule and one more walk for a
rare case, and the whole clone can be copied.

No path goes to git, apart from the folder of the namespace. So neither their number nor an odd name
matters. This was tried with git 2.53, with tracked files in a selected folder, exceptions, names with
a line break, and repositories inside a folder. Listing the 70,000 files of `target` takes 0.4
seconds.

Each list runs by itself, because a `!` must not reach another list. A namespace passes its folder
as a path, so git looks only there. Afterwards an item is dropped when it is the same as one of an
earlier list, or is inside a folder of any list.

*Alternative:* `git check-ignore` for what the patterns select. It also names a folder whose own
`.gitignore` holds `*` and then an exception, it reads a name that starts with `:` as an instruction,
and it does not say which folder is ignored as a whole.

*Alternative:* leaving out `--directory` and copying file by file. Then a `node_modules` that is
there in part would be filled up from another version.

### 4. The main checkout

The worktree is the main checkout when `git rev-parse --git-dir` and `--git-common-dir` lead to the
same folder. Otherwise the main checkout is the first entry of `git worktree list`, unless that is a
bare repository or has no `.git`. This also holds for a submodule, where git lists the folder of the
repository.

### 5. In place only when complete

An item is built in `.wtctl/copies` and then renamed. `.wtctl` is in the worktree, so this is one
filesystem, and git ignores it. A type owns this folder: it removes what an earlier run left, creates
it, and removes it again on `Drop`. So a full disk is free again before the next item starts. `detach`
removes `.wtctl` with the same function, because an interrupted copy can leave folders that are not
writable.

Missing folders on the way are created with the permissions that they have in the main checkout, so
that a private folder stays private. Only the user can always write to them, because more items may go
into them. Each one that is there is looked at without following links,
and a link or a file ends the item with a warning.

*Alternative:* a hidden folder next to the item. After a crash, it could be anywhere.

### 6. Copying a folder

The walk goes through the folder and leaves out:

- `.wtctl` at the root of the main checkout;
- a folder whose `.git` is a file, because it is another worktree or a submodule and belongs to a
  repository elsewhere. This also keeps `attach` from copying the worktree into itself. It is copied
  when `.git` leads to a repository inside the item by a relative path, as in the submodules of a
  clone;
- sockets, pipes and devices.

The second rule also holds for the folders on the way to an item. Git hides what is in another worktree,
but not once the repository of that one is gone.

A folder whose `.git` is a folder is a clone of its own, and is copied. Mix and others keep
dependencies like that.

Modification times and permissions are set after the content. A folder gets its own last, since it
may not be writable. Without the times, Cargo builds most of a copied `target` again, as
[Worktrunk found out](https://github.com/max-sixty/worktrunk/issues/4248).

A source file that is gone when it is its turn is left out, because a build can run in the main
checkout. Any other error ends the item.

An item is copied in three steps: create every folder, copy the files, and set the times and
permissions of the folders, the innermost first. Only the second step uses several threads, four of
them. So no two threads create the same folder, and a folder that is not writable gets its
permissions when nothing more goes into it. All of this blocks, so it runs on blocking threads.

Small files are the slow part. These times were measured on ext4 with an NVMe disk, up to when
everything was on the disk:

| Method | 12,229 files, 295 MB, in memory | 63,781 files, 2.5 GB, not in memory |
| --- | --- | --- |
| Four at a time | 0.3 to 0.5 s | 3.4 and 4.4 s |
| One at a time | 0.5 to 0.6 s | 13 s |
| Tar file, then extract | 0.8 to 1.2 s | 20 s |
| Zip, then unzip | 9 s | not measured |

*Alternative:* packing the folder into an archive, and unpacking that. Each small file is still read
and created once, and the archive is written and read on top of that. It would also rule out
cloning, because unpacked files share no data with the original.

### 7. Cloning

`wtctl-platform` offers one function that copies a file and says whether it was cloned:

- **Linux:** the `FICLONE` request, through `rustix`. Btrfs and XFS have it.
- **macOS:** `fclonefileat`, through `rustix`. APFS has it.
- **Otherwise,** and when the clone fails for any reason, `std::fs::copy`. If there is a real
  problem, it fails too, and gives the reason.

It is tried for each file, because a folder can hold another filesystem. An item is `cloned` when
every file with content was. One without any content, such as a link, is `copied`.

*Alternative:* the crate `reflink-copy`. It does the same with one more dependency, while `rustix`
is there already.

On Windows, ReFS has a request of its own, and NTFS needs the full copy. Permissions and links differ
there. All of this is behind the one function, apart from the kinds of files in the walk.

### 8. Warnings and output

A failure never reaches `Error`. `cli::copies` turns it into a `Warning` with the path as its name, or
`copy` when git fails, there is no main checkout or a pattern leads into another repository. The second
comes only if there is a pattern.

A folder is named on standard error before it is copied, in both formats, since standard output holds
the result. A single file is not, because it is quick.

`from` is a text and not `namespace`, because `add-worktreeinclude` adds a source that is none.

### 9. Tests

- **In `wtctl-config`:** the table of configs, and a table of rewritten patterns.
- **In the orchestrator:** folders in a temporary directory, for times, permissions, links, a socket,
  a worktree and a clone inside, a link on the way, a file that cannot be read, and leftovers.
- **Through the binary:** one real repository with two namespaces. It checks the items against git,
  which is where the patterns can go wrong.
- **Cloning** depends on the filesystem of the machine. The tests accept `cloned` and `copied`, and
  check the content. Cloning itself is checked by hand on Btrfs.

## Risks / Trade-offs

- [A large cache takes a lot of space on ext4, and on a slow disk a lot of time] → `attach` names the folder before it
  starts and says that it was copied in full. The project decides what is worth listing. An option for
  "only if it can be cloned" can be added later.
- [A build in the main checkout changes files during the copy, so the cache holds a mix] → A build
  tool has to cope with this after a crash too. Deleting the folder and running `attach` again helps.
- [A cache holds absolute paths, such as `.venv`] → The schema and the known risks in the PRD name it.
- [A copied `.env` holds the values of the main checkout, such as a port] → `wtctl exec` sets the
  variables of the environment, and most tools that read `.env` do not replace what is set.
