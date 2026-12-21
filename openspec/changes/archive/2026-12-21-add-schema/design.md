# Design

## Context

`wtctl-config` reads YAML setting by setting, with code written for it. That is
how it reports every problem with its line, and takes `1.10` as it is written. No
type in it derives its form from serde, so there is nothing a schema could be
generated from.

A draft of the schema was tried against `wtctl validate` with about 50 configs
before this was written. It refused none that `validate` accepts.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- One text that is enough for an agent to write a config from.
- A schema that cannot fall behind the code without a test failing.

**Non-Goals:**

- Good messages from the schema. Those are the job of `validate`.

## Decisions

### 1. `validate` does not run on the schema

It keeps its own checks. A validator for JSON Schema sees values without lines and
without the way they were written, and its messages name rules of the schema and
not what to do. It would also be one more library in the binary, for a second
answer to a question that is answered already.

The price is that the rules are written down twice. Decision 4 deals with it.

### 2. The schema is a file

`crates/wtctl-config/src/schema.json` is written by hand and built into the binary
with `include_str!`. `wtctl-config` offers it as the text `SCHEMA`. It can be read
in a review as what it is, and published later as it is.

*Alternative:* `schemars`, which generates a schema from types. It would need types
that exist for the schema only, and those could differ from the code that reads the
config just as the file can.

*Alternative:* each part of the reading code also describes itself. Then the
schema is spread over seven files, and nobody can read it as a whole. The parts
would still be written by hand.

### 3. The form of the schema

- **Draft-07.** Editors support it most widely, for YAML and for TOML. Beside a
  `$ref` it ignores everything else, so a setting that needs both uses `allOf`.
- **One schema for every file.** A root config and an included one can have the
  same name, so an editor or an agent could not choose between two schemas. With
  `project`, `base_branch`, `namespaces` or `include` in it, a file is taken for a
  root config, and otherwise for an included one. With `include`, a root config is
  of the form that has it. This is written with `if`, because a failed `oneOf`
  reports the problems of every form at once.
- **Values as `validate` takes them.** Where it takes a number or a boolean as a
  text, the schema allows them too: `base_branch: 2.0` is the name of a branch.
  Where a setting may be there without a value, such as `variables:`, `null` is
  allowed.
- **A range wtctl does not know is refused**, and so is an unknown setting. The
  schema follows `validate`, and not the commands that are more lenient because the
  config may be for another version.
- **References are explained, not checked.** They are part of a text and not of the
  structure. A pattern for them would be hard to read, and could not tell whether
  the variable exists.

### 4. The two are kept in step by tests

The tests of `wtctl-config` have a table for each group of rules, with a config
that breaks one. Each case gets one more field, which says whether the schema
refuses it too or leaves it to `validate`. The helper that runs the tables checks
that. The helper for valid configs checks that the schema accepts them, unless they
hold a setting wtctl does not know. So whoever adds a setting or a rule, with the
tests that it needs anyway, has to change the schema.

The cases are tuples of four now. With a fifth value they become a struct with
named fields.

Lists that the code holds as data, which are the names kept for references and the
names of ranges, are compared with those in the schema.

`jsonschema` checks the configs. It is a dependency of the tests only, without its
default features, which would fetch schemas over the network. Writing a validator
for the tests would mean testing our reading of JSON Schema with itself.

A few YAML values have no form in JSON, such as `.inf` and the hash `1234e567`,
which YAML reads as a number that is too large. The tests leave those out.

### 5. The command

`src/cli/schema.rs` has one type, like `version.rs`. `Display` gives the text of
the file, and `Serialize` gives it as the object `schema`. It cannot fail in a way
that needs an error code: the file is part of the binary, and a test reads it.

The human form is the bare schema and not a table or a summary, because its use is
to be read by an agent or written to a file.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

- **In `wtctl-config`:** the tables, as in decision 4. The whole configs in the
  schema are read by wtctl. Every setting has a description and an example.
- **Through the binary:** `wtctl schema` outside a repository, and that both forms
  hold the same schema. The schema is not kept as a snapshot, because that would be
  a second copy to change each time.

## Risks / Trade-offs

- [A setting is added without any test, and is missing in the schema] → An editor
  or an agent would call it wrong. Every setting so far has a case in the tables,
  and a review has to ask for one.
- [A root config that holds only `namespace` passes the schema] → `validate` says
  what is missing, and the schema tells the reader to run it.
- [An editor uses another validator than the tests] → The schema uses only what
  draft-07 has, and patterns without lookahead, which not every validator knows.
