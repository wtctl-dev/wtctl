# Proposal

## Why

A port is not the only thing that has to differ between two worktrees. An app can
need a name of its own in a subdomain, a prefix for its keys in a shared cache,
or a key to sign its sessions with during development. With generators in place,
wtctl can make up such a text as it makes up a port.

This change belongs to phase 1.

## What Changes

- `SUBDOMAIN: { generate: text }` gives each environment a random text of its
  own, which is kept like a port.
- The text is made of lower-case letters and digits, so that it can be part of a
  name or an address. It has 32 characters, and `length` sets another number.
- A text is replaced when its `length` is changed, and any value when the kind of
  its generator is, as `add-ports` has it for every generator.

### Out of scope

- Secret values. Until there is a vault, a generated text is stored as plain text
  in the server's database, which only its owner can read. `secret` stays an
  error, as every option that wtctl does not know.
- Other characters, such as capitals or Base64. They come when an app needs them.
- Other kinds, such as numbers and UUIDs.

### Requirements delivered

- **GEN-5**, in part: generated text. Marking a value as secret comes with the
  vault.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `generators`: gains the generator `text`, and the cases of a changed kind and a
  changed length.
- `project-config`: gains the kind `text` and its option `length`.

## Impact

- **Code:** one more kind in `wtctl-model`, `wtctl-config` and
  `wtctl-registry`. The database and the requests stay as they are.
- **Dependencies:** none. `getrandom` is already used.
- **Public interface:** the kind `text` and the option `length` join the
  contract.

## Depends on

- `add-ports`
