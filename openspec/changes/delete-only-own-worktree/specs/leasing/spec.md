# leasing Specification Delta

## ADDED Requirements

### Requirement: What a failed lease deletes
When `lease` cannot create a worktree, it SHALL delete the folder that it has created for it, with what git has left there. It SHALL NOT
delete a folder that another command has created at the same path since.

#### Scenario: Another lease has taken the name
- **WHEN** git fails while `wtctl lease a` creates the worktree `shop-1`, and has deleted the folder, and `wtctl lease b` creates its
  worktree `shop-1` before the first command has ended
- **THEN** the first command fails with the error code `git_failed`
- **AND** the worktree of `b` is there, with its branch and its environment

#### Scenario: A hook of the repository fails
- **WHEN** a `post-checkout` hook of the repository fails while `wtctl lease a` creates the worktree `shop-1`
- **THEN** the command fails with the error code `git_failed`, and there is no folder `shop-1`
