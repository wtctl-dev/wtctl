# Spec Delta

## ADDED Requirements

### Requirement: What exec says about the worktree
`exec` and `shell` SHALL also set `WTCTL_ENVIRONMENT`, the ID of the environment, `WTCTL_WORKTREE` and
`WTCTL_MAIN_CHECKOUT`, the absolute paths of the two roots, and `WTCTL_BRANCH`, the branch that is checked out. A variable that
has nothing to hold SHALL be removed, also when the caller has it. `env` SHALL NOT print them, and env files SHALL NOT hold them.

#### Scenario: A linked worktree
- **WHEN** the worktree `/home/me/shop-login` of the main checkout `/home/me/shop` is on the branch `login-page`, and `wtctl
  exec printenv WTCTL_MAIN_CHECKOUT WTCTL_WORKTREE WTCTL_BRANCH` is run in it
- **THEN** `/home/me/shop`, `/home/me/shop-login` and `login-page` are printed

#### Scenario: The main checkout
- **WHEN** a program is run with `wtctl exec` in the main checkout
- **THEN** `WTCTL_WORKTREE` and `WTCTL_MAIN_CHECKOUT` are the same

#### Scenario: No branch
- **WHEN** the worktree has no branch checked out, the caller has `WTCTL_BRANCH` set, and a program is run with `wtctl exec`
- **THEN** the program does not have `WTCTL_BRANCH`

#### Scenario: A bare repository
- **WHEN** a program is run with `wtctl exec` in a worktree of a bare repository
- **THEN** the program does not have `WTCTL_MAIN_CHECKOUT`
