# Proposal

## Why

Whoever writes a config needs to know which settings there are and what each may
hold. Today that is only in the code and in the messages of `wtctl validate`. An
agent has to guess a setting and correct it afterwards. The agent skill, which
comes later in this phase, needs one place to send an agent to.

This change belongs to phase 1.

## What Changes

- `wtctl schema` prints the JSON Schema of the config that belongs to the
  installed version. It works in any folder, without a server and without a
  config.
- The schema describes every setting of the root config, in both of its forms,
  and of an included config, with an example of each.
- The schema and `wtctl validate` agree. The schema accepts every config that
  `validate` accepts, and refuses what it can. The rest is left to `validate`,
  such as a folder that does not exist.
- With `--json`, the schema is in `data.schema`. Its keys are those of JSON
  Schema, such as `additionalProperties`, and are an exception to the rule that
  wtctl writes keys in lower case with underscores.

### Out of scope

- Publishing the schema at a public address for editors. The website is not live.
  Until then, `wtctl schema > wtctl.schema.json` makes a file that an editor can
  be pointed at.
- A line in the config that `wtctl init` writes, which would name that address.
- The agent skill, and reading `wtctl.toml`.
- What `wtctl validate` checks and says. It stays as it is.

### Requirements delivered

- **CFG-8**, in part: everything but publishing the schema for editors.
- **CLI-5**, in part: the command `schema`.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: gains the command `schema`, what its schema describes, and
  how it relates to `validate`.
- `cli`: the rule for the keys in JSON output gets the exception for a JSON
  Schema.

## Impact

- **Code:** the schema as a file in `wtctl-config`, and one command in
  `src/cli`. The code that reads and checks a config does not change.
- **Dependencies:** `jsonschema`, for the tests of `wtctl-config` only. It is not
  part of the binary.
- **Public interface:** the command `schema` and `data.schema` join the contract.

## Depends on

None.
