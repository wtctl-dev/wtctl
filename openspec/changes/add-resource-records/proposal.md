# Proposal

## Why

An environment will own things outside of wtctl, such as a database. When a
command dies half-way, or a worktree is deleted, the only way to find such a thing
again is what the server recorded of it. So the record comes before the first
adapter.

This change belongs to phase 1. It is the first of the changes that
`docs/design/resources.md` describes.

## What Changes

- The server records each resource of an environment: its namespace, name and kind,
  what is needed to find it again, what it depends on, a hash of its settings, and
  whether it is ready.
- A resource is recorded as unfinished before it is created, and is called ready
  afterwards.
- The server makes the values that a resource asks for, such as a password, in the
  same step. They use the generators that variables use.
- Secrets that belong to a resource are kept encrypted, in the vault.
- An environment that has resources can be dropped only by a caller that says what
  became of each of them.

No command creates a resource yet, so nothing changes for a user.

### Out of scope

- Creating and removing anything: `add-adapters`.
- `resources` in the config, and showing them in `wtctl status`:
  `add-resource-config`.
- Replacing the values of a resource: `add-resource-renewal`. Until then, `rotate`
  leaves them alone.

### Requirements delivered

- **SRV-6** and **SRV-8**, the part of the server.
- **VLT-1**, in part: the credentials of resources have a place in the vault.

This change also edits GEN-1 in `docs/prd.md`, which speaks only of the values of
variables.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `resources`: what an environment owns outside of wtctl: how it is recorded,
  created, rebuilt, removed and reported.

### Modified Capabilities

None.

## Impact

- **Code:** `wtctl-model` gains the types, `wtctl-registry` a module `resource`, and
  the protocol five requests. The generated values of `wtctl-registry` can belong to
  a resource too.
- **Database:** one step, with two new tables. `generated_value` is built anew, and
  its values are made again.
- **Public interface:** none.

## Depends on

None.
