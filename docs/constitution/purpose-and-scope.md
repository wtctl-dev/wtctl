# Purpose and scope

## Purpose

wtctl gives every git worktree its own complete development environment, so
several coding agents or developers can work on one repository in parallel
without colliding.

Git worktrees isolate code only. wtctl manages everything else that must
differ between two environments, such as ports, databases, env files,
containers and build caches, for any stack.

wtctl is open source under the MIT license, and is built to be used as widely
as possible.

## Out of scope

- **Starting or supervising the application.** The developer starts the app as
  in any repository. wtctl starts a backing service, such as a database, only
  when an environment needs its own.
- **Third-party plugins.** Adapters are built in and live in wtctl's own
  repository.
- **Tracking what hook scripts do.** A hook's side effects are the hook's
  responsibility.
