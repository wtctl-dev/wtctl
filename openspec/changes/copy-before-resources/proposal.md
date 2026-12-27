# Proposal

## Why

`wtctl attach` copies files such as `.env` only after every resource is ready. A Compose file often
reads its values from the `.env` beside it, and builds images from files that git ignores. So the files
have to be in the worktree before wtctl starts what a Compose file describes.

This change belongs to phase 3. It prepares `add-compose`.

## What Changes

- `wtctl attach` first checks the resources, then copies, and then creates or removes resources.
- When a check fails, nothing is copied, as before.
- When a resource fails after that, the copies stay. The next `attach` keeps them, as it keeps
  everything that the worktree has.
- The warnings about copying are shown also when a resource fails.
- When `wtctl lease` fails and gives the worktree back to the pool, it removes what it has copied, and
  nothing that the worktree had before.

### Out of scope

- The order of env files. `attach` still writes them last, because they hold what resources give.
- What is copied, and how.

### Requirements delivered

None is new. **CAC-1** and **CAC-4** hold as before, and **DKR-1** needs this order.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `copying`: copying comes before the resources and no longer after them.
- `leasing`: a lease that fails without an environment removes its copies.

## Impact

- **Code:** the order of the steps in `cli::attach`, and what `cli::lease` takes back.
- **Public interface:** a failed `attach` can leave copies in the worktree, and can print warnings about
  them.
- **Dependencies:** none are new.

## Depends on

None
