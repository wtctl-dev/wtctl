# leasing Specification

## Purpose

The pool of worktrees that wtctl creates and uses again: how a session gets one with its branch and its environment, and
how it is given back with its dependencies and build caches in place.

## Requirements

### Requirement: The lease command
`wtctl lease <branch>` SHALL hand out a worktree of the pool in which the branch is checked out, and SHALL give it an
environment as `wtctl attach` does. It SHALL work in every worktree of a repository, and SHALL change nothing in the one it
is run in. Without a branch, it SHALL be a command line wtctl cannot accept, and so SHALL it be with a text that git does
not accept as the name of a branch.

#### Scenario: The first lease
- **WHEN** `wtctl lease login-page` is run in the main checkout, and there is no pool yet
- **THEN** there is a new worktree on the branch `login-page`, and it is attached
- **AND** the main checkout has the branch and the files it had

#### Scenario: No branch
- **WHEN** `wtctl lease` is run
- **THEN** the command fails with the error code `usage`

#### Scenario: Not a name
- **WHEN** `wtctl lease "login page"` is run
- **THEN** the command fails with the error code `usage`, and there is no new worktree

### Requirement: The pool
The pool SHALL hold the worktrees of the repository that `lease` created, and no others. A worktree of the pool SHALL count
as leased as long as its `.wtctl` folder names an environment, and as free otherwise.

#### Scenario: A worktree of another tool
- **WHEN** a worktree that git created is detached, and `wtctl lease login-page` is run
- **THEN** the lease is another worktree

#### Scenario: Attach in a free worktree
- **WHEN** `wtctl attach` is run in a free worktree of the pool
- **THEN** it is leased

### Requirement: Using a worktree again
`lease` SHALL take a free worktree of the pool, and SHALL create one only when there is none that it can take. Files that git
ignores SHALL stay in the worktree. When there are files that the branch of the lease does not ignore, `lease` SHALL warn and
name one. When a free worktree has the branch checked out already, `lease` SHALL take that one.

#### Scenario: One is free
- **WHEN** a leased worktree has an ignored folder `node_modules`, `wtctl detach --yes` is run in it, and then
  `wtctl lease fix-search`
- **THEN** the lease is the same worktree, on the branch `fix-search`, with `node_modules`
- **AND** its environment is a new one

#### Scenario: None is free
- **WHEN** every worktree of the pool is leased, and `wtctl lease fix-search` is run
- **THEN** the pool has one more worktree

#### Scenario: Files that the new branch does not ignore
- **WHEN** a free worktree has the file `.env`, which the branch of the earlier lease ignored, and `wtctl lease fix-search`
  takes it for a branch that does not ignore the file
- **THEN** the command succeeds with a warning that names `.env`

### Requirement: A worktree that git cannot switch
When git cannot check out the branch in a free worktree, `lease` SHALL go on to the next one, and SHALL create one when none is
left. When git cannot check it out in the new one either, the command SHALL fail and delete the new one. A folder that git no
longer takes for a worktree SHALL NOT be handed out, and nothing SHALL change in the main checkout.

#### Scenario: A lock was left there
- **WHEN** a crashed git has left `index.lock` in one of two free worktrees, and `wtctl lease fix-search` is run
- **THEN** the lease is the other one

#### Scenario: No worktree can have the branch
- **WHEN** there is a branch `a`, no worktree is free, and `wtctl lease a/b` is run
- **THEN** the command fails with the error code `git_failed`, and there is no new worktree

### Requirement: Leases at the same time
Two `lease` commands SHALL NOT hand out the same worktree, also when they run at the same time. Neither SHALL wait for the
other to finish. Only with a maximum, and when no worktree is free, SHALL one wait while another creates a worktree. It SHALL say so
on standard error, and SHALL then take a worktree that has become free meanwhile.

#### Scenario: One free worktree
- **WHEN** one worktree is free, and `wtctl lease a` and `wtctl lease b` are run at the same time
- **THEN** both succeed, with two different worktrees

#### Scenario: The same branch
- **WHEN** there is no branch `a`, and `wtctl lease a` is run twice at the same time
- **THEN** one succeeds, and the other fails with the error code `branch_in_use` and names the worktree of the first

#### Scenario: A lease was killed
- **WHEN** `wtctl lease a` is killed before the worktree has an environment, and `wtctl lease a` is run again
- **THEN** it succeeds

#### Scenario: One is given back meanwhile
- **WHEN** the pool has reached its maximum, `wtctl lease b` waits for another `lease`, and a worktree without unfinished work is
  given back with `wtctl detach` before it goes on
- **THEN** the second lease is that worktree

### Requirement: Unfinished work
A worktree of the pool SHALL count as unfinished when it is not leased and has changes that are not committed, files that git
neither tracks nor ignores, a merge, a rebase or the like that has not ended, or commits on no branch that were made since it
was last free. `lease` SHALL NOT take such a worktree, and SHALL NOT change it.

#### Scenario: A forgotten file
- **WHEN** the only worktree that is not leased has a new file that git does not ignore, and `wtctl lease fix-search` is run
- **THEN** the lease is a new worktree, and the file is still there

#### Scenario: The work is committed
- **WHEN** the file is committed on a branch, and `wtctl lease fix-search` is run
- **THEN** the lease can be that worktree

#### Scenario: The branch was deleted after a merge
- **WHEN** a worktree on `login-page` is detached, the branch `login-page` is deleted, and `wtctl lease fix-search` is run
- **THEN** the lease is that worktree

### Requirement: The branch of a lease
When the repository has the branch, `lease` SHALL check it out as it is. When only `origin` has it, `lease` SHALL create the
branch from that one and let it track it. When neither has it, `lease` SHALL create a new branch.

#### Scenario: Earlier work
- **WHEN** the branch `login-page` has two commits of its own, and `wtctl lease login-page` is run
- **THEN** the worktree has both

#### Scenario: A branch of a colleague
- **WHEN** only `origin` has the branch `login-page`, and `wtctl lease login-page` is run
- **THEN** the worktree is on a branch `login-page` that tracks `origin/login-page`

### Requirement: The name of a branch of a remote
When the repository has no branch of the name, and the name is that of a branch of a remote with the remote in it, such as
`origin/login-page`, `lease` SHALL change nothing and fail with the error code `branch_exists`. The message SHALL hold the command
that leases that branch under its own name.

#### Scenario: With the remote in the name
- **WHEN** `origin` has the branch `login-page`, and `wtctl lease origin/login-page` is run
- **THEN** the command fails with the error code `branch_exists`, and the message names `wtctl lease login-page`

### Requirement: Where a new branch starts
A new branch SHALL start from the base branch that is asked for the config, or from the branch that `--from` names. That is
a branch of the repository, a branch of a remote such as `origin/main`, or one that `origin` has under this name, in this
order. When there is none, the command SHALL fail with the error code `branch_not_found`. The new branch SHALL NOT track it.

#### Scenario: Without the flag
- **WHEN** the base branch is `develop`, there is no branch `login-page`, and `wtctl lease login-page` is run
- **THEN** `login-page` starts at the commit of `develop`

#### Scenario: Another branch
- **WHEN** there is no branch `login-page`, and `wtctl lease login-page --from release-2` is run
- **THEN** `login-page` starts at the commit of `release-2`
- **AND** the config in force is that of the base branch

#### Scenario: The state of the remote
- **WHEN** `origin/main` is ahead of `main`, and `wtctl lease login-page --from origin/main` is run
- **THEN** `login-page` starts at the commit of `origin/main`, and `main` is where it was

#### Scenario: A misspelt branch
- **WHEN** `wtctl lease login-page --from relaese-2` is run
- **THEN** the command fails with the error code `branch_not_found`, and there is no branch `login-page`

### Requirement: A start for a branch that is there
When the repository or `origin` has the branch, `lease` with `--from` SHALL change nothing and fail with the error code
`branch_exists`. The message SHALL say that the command works without `--from`.

#### Scenario: The branch would have to move
- **WHEN** there is a branch `login-page`, and `wtctl lease login-page --from release-2` is run
- **THEN** the command fails with the error code `branch_exists`, and the branch is where it was

### Requirement: A branch that is checked out elsewhere
When a worktree that `lease` cannot take has the branch checked out, `lease` SHALL change nothing and fail with the error
code `branch_in_use`. The message SHALL name that worktree. When its folder is gone, the message SHALL also name `git
worktree prune`.

#### Scenario: The main checkout has it
- **WHEN** the main checkout is on `login-page`, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `branch_in_use`, and the message names the main checkout

#### Scenario: Another session has it
- **WHEN** `wtctl lease login-page` is run twice
- **THEN** the second fails with the error code `branch_in_use`, and the message names the worktree of the first

#### Scenario: The folder was deleted
- **WHEN** the folder of a worktree on `login-page` was deleted, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `branch_in_use`, and the message names `git worktree prune`

### Requirement: Leasing without a remote
`lease` SHALL NOT contact a remote.

#### Scenario: Offline
- **WHEN** `origin` cannot be reached, and `wtctl lease login-page` is run
- **THEN** the command succeeds

### Requirement: Where the worktrees are
`lease` SHALL create worktrees in the folder `.wtctl/local/worktrees` of the main checkout, or in the one that `worktree_folder`
names, and SHALL create that folder when it is missing. The name of a worktree SHALL be that of the folder of the main
checkout, a hyphen and the lowest number from 1 that is not taken. A worktree of the pool SHALL stay in the pool when it is in
another folder.

#### Scenario: Without the setting
- **WHEN** the main checkout is `/home/me/shop`, and `wtctl lease login-page` is run for the first time
- **THEN** the worktree is `/home/me/shop/.wtctl/local/worktrees/shop-1`
- **AND** `git status` in the main checkout reports no changes

#### Scenario: From another worktree
- **WHEN** the same is run in a linked worktree
- **THEN** the worktree is in the same folder of the main checkout

#### Scenario: With the setting
- **WHEN** the config holds `worktree_folder: ../worktrees`
- **THEN** the worktree is `/home/me/worktrees/shop-1`

#### Scenario: The setting is changed
- **WHEN** a worktree of the pool is free, `worktree_folder` is changed, and `wtctl lease login-page` is run
- **THEN** the lease is that worktree, where it was

### Requirement: The config of a lease
`lease` SHALL use the config on the base branch, also when it is run in a worktree that uses another one. When the base branch
has no config, it SHALL change nothing and fail with the error code `config_not_found`. The message SHALL name the base branch,
and say that the config has to be committed there.

#### Scenario: A config that is not committed
- **WHEN** `wtctl init` has created a config that is not committed, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `config_not_found`, and there is no new worktree

### Requirement: A branch that does not lead to the config
When the later commands in the leased worktree would look for the config on another base branch than `lease` did, `lease` SHALL
fail with the error code `config_not_found`, and SHALL create no environment. The message SHALL name the branch and the base
branch.

#### Scenario: The start has no config
- **WHEN** only `develop` has a config, which names `develop` as the base branch, and `wtctl lease login-page --from main` is run
- **THEN** the command fails with the error code `config_not_found`, and there is no branch `login-page`

### Requirement: No main checkout
In a repository without a main checkout, such as a bare one, `lease` SHALL change nothing and fail with the error code
`no_main_checkout`. The message SHALL name `git worktree add` and `wtctl attach`.

#### Scenario: A bare repository
- **WHEN** `wtctl lease login-page` is run in a worktree of a bare repository
- **THEN** the command fails with the error code `no_main_checkout`

### Requirement: A lease that fails without an environment
When `lease` fails before the worktree has an environment, the worktree SHALL be free, and SHALL have no branch checked out,
unless `lease` has deleted it because git could not check out the branch there. A branch that the command created SHALL be gone.
`lease` SHALL remove what it has copied into the worktree, and SHALL NOT change what was there before.

#### Scenario: No server is running
- **WHEN** no server is running, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `server_not_running`
- **AND** there is no branch `login-page`, and no worktree is leased

#### Scenario: The branch does not ignore a copied file
- **WHEN** the check of a resource succeeds, the resource fails before it is recorded, `copy` selects `.env`, which
  the main checkout ignores and the branch does not, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `resource_failed`
- **AND** the worktree is free, and has no `.env`

#### Scenario: The worktree had a folder already
- **WHEN** the same happens in a free worktree that has a `node_modules`, which `copy` selects too
- **THEN** its `node_modules` is as before

### Requirement: A lease that fails later
When `lease` fails after the worktree has got its environment, the worktree SHALL be leased and on the branch. The message SHALL
name the worktree, and say that `wtctl attach` there goes on.

#### Scenario: A resource cannot be created
- **WHEN** a resource cannot be created, and `wtctl lease login-page` is run
- **THEN** the command fails with the error code `resource_failed`, and the message names the worktree and `wtctl attach`
- **AND** the worktree is leased

### Requirement: The output of lease
In JSON, `data` of `lease` SHALL hold what `data` of `attach` does for that worktree. It SHALL also hold the string `branch`,
the booleans `new_branch` and `new_worktree`, and `from`, the branch that a new branch started from, or `null`. The human form
SHALL name the path of the worktree and the branch, and SHALL say whether the branch is new and from which one it started.

#### Scenario: A new branch
- **WHEN** `wtctl lease login-page --json` creates the branch, and the base branch is `main`
- **THEN** `data.worktree` is the path of the worktree, `data.new_branch` is `true` and `data.from` is `main`

#### Scenario: A branch that was there
- **WHEN** `wtctl lease login-page --json` checks out a branch that the repository has
- **THEN** `data.new_branch` is `false` and `data.from` is `null`

### Requirement: Giving a worktree back
In a worktree of the pool without unfinished work, `wtctl detach` SHALL also let go of the branch: the worktree SHALL stay at the
same commit with no branch checked out. It SHALL do so before the worktree counts as free. In any other worktree, `detach`
SHALL NOT change what is checked out.

#### Scenario: The branch is needed elsewhere
- **WHEN** `wtctl detach --yes` is run in a leased worktree on `login-page`, and `git switch login-page` in the main checkout
- **THEN** both succeed

#### Scenario: A worktree of another tool
- **WHEN** `wtctl detach --yes` is run in a worktree that git created, on the branch `login-page`
- **THEN** the worktree is on `login-page` as before

#### Scenario: Detach was killed half-way
- **WHEN** `wtctl detach` in a leased worktree is killed after the server has removed the environment, and is run again
- **THEN** it succeeds, and the worktree is free and has no branch checked out

### Requirement: Detach with unfinished work
In a leased worktree with work that would make it unfinished, the question of `detach` SHALL say what there is, and that the
worktree is not handed out until it is committed or removed. With `--yes`, `detach` SHALL NOT ask. In both cases it SHALL remove
the environment, leave the work and the branch as they are, and warn. When it cannot be told whether there is such work,
`detach` SHALL fail and remove nothing.

#### Scenario: The question
- **WHEN** a leased worktree has a changed file, and `wtctl detach` is run on a terminal
- **THEN** the question says that there are uncommitted changes

#### Scenario: The answer is no
- **WHEN** the question is answered with `n`
- **THEN** the command fails with the error code `not_confirmed`, and the worktree is leased

#### Scenario: An agent runs it
- **WHEN** a leased worktree on `login-page` has a changed file, and `wtctl detach --yes` is run
- **THEN** the command succeeds with a warning, and the environment is gone
- **AND** the worktree is on `login-page` with the changed file

### Requirement: The pool in the output of detach
In JSON, `data` of `detach` SHALL also hold `pool`: `free` or `unfinished`, or `null` when the worktree does not belong to the
pool. The human form SHALL say when the worktree is free for the next lease.

#### Scenario: Given back
- **WHEN** `wtctl detach --yes --json` is run in a leased worktree without unfinished work
- **THEN** `data.pool` is `free`

#### Scenario: Not of the pool
- **WHEN** `wtctl detach --yes --json` is run in the main checkout
- **THEN** `data.pool` is `null`

### Requirement: The pool in status
In JSON, each worktree that `wtctl status` reports SHALL also hold `pool`: `leased`, `free` or `unfinished`, or `null` when it
does not belong to the pool or cannot be read. The human form of `wtctl status --all` SHALL show the same when the project has a
pool. That of `wtctl status` SHALL say in a free worktree that the next `lease` can take it.

#### Scenario: One of each
- **WHEN** the pool has a leased, a free and an unfinished worktree, and `wtctl status --all --json` is run
- **THEN** `pool` is `leased`, `free` and `unfinished` for these, and `null` for the main checkout

#### Scenario: A folder was deleted
- **WHEN** the folder of a leased worktree is deleted, and `wtctl status --all --json` is run in another worktree
- **THEN** `data.unmatched` holds the ID of its environment

### Requirement: Removing a worktree of the pool
wtctl SHALL NOT delete a worktree of the pool. When a free one was removed with git, nothing of it SHALL be left in wtctl.

#### Scenario: Git removes it
- **WHEN** `git worktree remove` is run on a free worktree, and then `wtctl status --all`
- **THEN** the output names neither the worktree nor an environment of it

### Requirement: The maximum size of the pool
With `pool.max_size` in the user's settings, `lease` SHALL NOT create a worktree when the pool of the repository has that many or
more. Every worktree of the pool whose folder is there SHALL count, however it stands. The setting SHALL be a whole number from 1.
Without it, there SHALL be no maximum. wtctl SHALL NOT remove a worktree because of it.

#### Scenario: One is free
- **WHEN** the maximum is 2, the pool has a leased and a free worktree, and `wtctl lease fix-search` is run
- **THEN** the lease is the free worktree

#### Scenario: A smaller maximum
- **WHEN** the pool has three worktrees, and the maximum is changed to 2
- **THEN** all three stay, and can be given back and leased again

#### Scenario: Several at once
- **WHEN** the maximum is 3, there is no pool yet, and `wtctl lease` is run for five branches at once
- **THEN** three succeed, and the pool has three worktrees

### Requirement: A full pool
When `lease` would have to create a worktree beyond the maximum, it SHALL fail with the error code `pool_full`, and SHALL change
nothing. The message SHALL name the maximum and the file that it is from, say how many worktrees are leased, free and unfinished, and
name `wtctl status --all`. It SHALL say how to make room: with `wtctl detach` when one is leased, by committing or removing the work
when one is unfinished, and with its path when one cannot be read.

#### Scenario: All are leased
- **WHEN** the maximum is 2, both worktrees of the pool are leased, and `wtctl lease fix-search` is run
- **THEN** the command fails with the error code `pool_full`, and says that 2 are leased
- **AND** there is no branch `fix-search`

#### Scenario: One is about to be leased
- **WHEN** the maximum is 1, `wtctl lease a` has created the only worktree and has not attached it yet, and `wtctl lease b` is run
- **THEN** the second command fails, and says that 1 is leased and none is free

#### Scenario: Unfinished work
- **WHEN** the maximum is 1, the only worktree of the pool has uncommitted changes and no environment, and `wtctl lease fix-search`
  is run
- **THEN** the command fails, and says that 1 has unfinished work, and that it has to be committed or removed

#### Scenario: No worktree any more
- **WHEN** the maximum is 1, the file `.git` of the only worktree of the pool was deleted, and `wtctl lease fix-search` is run
- **THEN** the command fails, and names the folder of that worktree

### Requirement: What a failed lease deletes
When `lease` cannot create a worktree, it SHALL delete the folder that it has created for it, with what git has left there. It SHALL NOT
delete or use a folder that another command has created at the same path since. The same SHALL hold when `lease` deletes a worktree in
which git cannot check out the branch.

#### Scenario: Another lease has taken the name
- **WHEN** git fails while `wtctl lease a` creates the worktree `shop-1`, and has deleted the folder, and `wtctl lease b` creates its
  worktree `shop-1` before the first command has ended
- **THEN** the first command fails with the error code `git_failed`
- **AND** the worktree of `b` is there, with its branch and its environment

#### Scenario: Another lease creates its folder during the cleanup
- **WHEN** there is a branch `a`, `wtctl lease a/b` deletes the worktree `shop-1` that it has created, and another command creates the
  folder `shop-1` right after that
- **THEN** the first command fails with the error code `git_failed`, and the folder of the other command is there

#### Scenario: A hook of the repository fails
- **WHEN** a `post-checkout` hook of the repository fails while `wtctl lease a` creates the worktree `shop-1`
- **THEN** the command fails with the error code `git_failed`, and there is no folder `shop-1`
