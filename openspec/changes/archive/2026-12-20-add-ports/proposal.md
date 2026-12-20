# Proposal

## Why

Every worktree of a project still gets the same variables, so two of them
cannot run the same app at the same time: both bind the same port. The port has
to come from something that knows about every worktree on the machine, and it
has to stay the same for as long as the environment exists.

A port is the first of several values that wtctl makes up for an environment,
so this change also adds the general idea: a generator.

This change belongs to phase 1.

## What Changes

- The value of a variable can come from a generator. `PORT: { generate: port }`
  gives each environment a port number of its own.
- A generated value is made once. The server keeps it until the environment is
  removed.
- `attach`, `env`, `exec` and `shell` make the values that the config asks for
  and the environment does not have yet. So a port that is added to the config
  later needs no step of its own.
- They replace a value when its generator was changed in the config. So what a
  program gets when it is started always matches the config. A program that is
  running keeps what it was started with.
- A port is unique across all projects of the user. It comes from fixed ranges
  that are built into the server: one for web apps, one for databases and a
  common one. `range: web` is a hint, and without it the common range is used.
- The server leaves out a port that another program is using at that moment.
- `wtctl status` shows the ports of the environment.
- One error code: `no_free_port`.

### Out of scope

- Any generator but `port`. `add-text-generator` adds the next one.
- Values that refer to others, such as a URL with the port in it.
  `add-references` adds them.
- Making a new value although the config is the same, and removing one that the
  config no longer asks for. `add-rotate` adds both.
- Secret values. They need the vault.
- Changing the ranges. Neither the project nor the user can.
- A preferred number, which the main checkout would get (VAR-6).
- Ports in `wtctl status --all`.
- Freeing the ports of a worktree that was deleted. Nothing does that on its own.
  `wtctl cleanup` (CLI-4) will, when a person asks for it, and is the next change
  after the ones that build on this.

### Requirements delivered

- **GEN-1**, **GEN-2** and **GEN-3**, which this change adds to the document.
- **VAR-5**: unique ports, which are recorded and freed with the environment.
- **VAR-1**, in part: the set of variables holds allocated ports.
- **ENV-10**, in part: `attach` adds what is new.
- **CLI-3**, in part: `status` shows ports.
- **SRV-7**, for the new requests: each is one change or one read, and safe to
  repeat.

This change also edits `docs/prd.md`. It adds the term "generator" and the
requirements GEN-1 to GEN-5, names the sources of values in VAR-1, and says in
VLT-1 which generated values belong in the vault. GEN-4 and GEN-5 are delivered
by `add-rotate` and `add-text-generator`.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `generators`: The values that wtctl makes up for an environment: when they
  are made, how long they are kept, and what each kind of generator gives.

### Modified Capabilities

- `project-config`: the value of a variable can be a generator.
- `environments`: `attach` in an attached worktree makes missing values, and
  `status` shows ports.
- `variables`: `env` can make missing values.

## Impact

- **Code:** `wtctl-config` reads generators. `wtctl-registry` gains a table and
  the choice of a port. `wtctl-platform` gains the question whether a port is in
  use. `src/protocol/` and `src/server/` gain two requests, and
  `src/orchestrator/` gets its first content.
- **Dependencies:** none.
- **Existing configs:** nothing changes for them.
- **`wtctl attach` in an attached worktree:** it now reads the config, and fails
  when the config cannot be used. Before, it succeeded.
- **Public interface:** the settings `generate` and `range`, the names of the
  ranges, one error code, and `ports` in the JSON of `status` join the contract.

## Depends on

None.
