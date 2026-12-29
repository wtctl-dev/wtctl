# leasing Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
