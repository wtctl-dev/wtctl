# Spec Delta

## MODIFIED Requirements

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
