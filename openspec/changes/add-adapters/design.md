# Design

## Context

`add-resource-records` gives the server a record for each resource. Nothing uses it
yet. `detach` and `cleanup` ask the server to drop an environment, and the values go
with it.

`docs/constitution/rust.md` plans the crate `wtctl-adapters`, which may depend on
`wtctl-model` and `wtctl-exec`. The orchestrator uses neither `cli` nor `server`.
`docs/design/resources.md` holds the reasons for the behaviour. They are not repeated
here.

## Goals / Non-Goals

**Goals:**

- A new adapter needs its own folder and one line, and no change to the core.
- The core never asks which adapter it has.
- All of this can be tested without a tool and without the CLI.

**Non-Goals:**

- Creating several resources at the same time.

## Decisions

### 1. The interface

```rust
pub trait Adapter {
    const KIND: &'static str;
    type Settings;
    type Record: Serialize + DeserializeOwned;

    fn is_secret(setting: &SettingPath) -> bool;
    fn parse(written: &Setting) -> Result<Self::Settings, Vec<SettingProblem>>;
    fn output_names(settings: &Self::Settings) -> Vec<OutputName>;
    fn outputs(record: &Self::Record, values: &Values) -> Outputs;

    async fn check(settings: &Self::Settings, values: &Values) -> Result<(), Failure>;
    async fn plan(settings: &Self::Settings, values: &Values, name: &str)
        -> Result<Plan<Self::Record>, Failure>;
    async fn create(record: &Self::Record, values: &Values) -> Result<(), Failure>;
    async fn remove(record: &Self::Record, values: &Values) -> Result<LeftBehind, Failure>;
}
```

`Plan` holds the record, the values that the server has to make, and the settings that
name what the resource lives inside. The names may still change while this is built.

- `parse` and `output_names` contact nothing, so `validate` can use them.
- `check` runs for every resource that is to be created, before the first change. When a
  setting comes from a resource that does not exist yet, it checks only the tool.
- `create` finishes what is there. `remove` succeeds when nothing is there.

There is no `renew` yet, because nothing would call it. `add-resource-renewal` adds it.

### 2. A set of adapters with different types

`Adapters` holds them by kind, and hides `Settings` and `Record` behind a private trait
that takes and returns JSON. This is the one place with `Box<dyn ...>`, because the kind
is known only at run time. `Adapters::built_in()` is the lookup, and is empty for now.
`Adapters::new` takes any list, which the tests use.

A record that the adapter cannot read is a `Failure`, and so a resource that cannot be
removed.

### 3. A setting, and where its value comes from

An adapter gets a tree of `Setting`: a text, a list or a map, each with its line. A text
is one of these:

| Text | What it is | What a record holds |
| --- | --- | --- |
| `Plain` | Written in the config, or filled in from the shell or a variable | The text |
| `Named` | A secret, a generated value or an output of another resource | The path of the setting, such as `server.password` |
| `Open` | A reference that is not filled in. Only `validate` has these | Nothing, because nothing is planned |

So a record can say "what `server.password` stands for" and the adapter never learns
where it came from. The orchestrator stores beside the record what each path stands for,
and builds `Values` from that when an operation runs. That works in `cleanup` too, which
has no config.

A type that carries a secret prints nothing of it in its `Debug` form.

*Alternative:* the adapter stores the reference itself. It would then have to know what
the vault and the shell are.

### 4. What the orchestrator does

`attach`:

```
 read the records -> compare with the config -> check all that is to be created
   -> remove what changed or is gone, in the reverse order
   -> for each in order:  fill in -> plan -> record -> create -> ready
```

`detach` and `cleanup`:

```
 read the records -> remove each, in the reverse order -> drop the environment,
   naming every resource; if the server knows one more, begin again
```

A resource that is rebuilt keeps its row until the new record takes its place, so a crash
in between leaves the old one, whose removal can be repeated.

Removing something that lives inside a resource which is removed too is skipped. Its
record goes with the environment, or is forgotten.

The orchestrator reaches the server through a trait, `Records`, which `cli::client`
implements. The tests implement it with a registry in a temporary folder, so that the
real rules of the server apply.

### 5. The hash

The text that is hashed is made from the kind and the tree. Maps are sorted. Each part is
written with its type and its length in front, so two different trees never give the same
text. `Plain` goes in as its text, and `Named` as it is written in the config. The number of
the form is 1.

`sha2` does the hashing. Rust's own hash may differ between versions, and writing SHA-256
by hand is not worth the risk.

### 6. The name

`wtctl_<project>_<environment>_<namespace>_<name>`. Both IDs have eight characters, so
the first part always has 24, and 24 are left. When namespace and name need more, they are
cut to 17 characters, and `_` and the first six characters of a hash of both follow.

48 leaves room below the 63 bytes at which Postgres cuts a name, for what frameworks add,
such as `test_` in front or `_12` at the end. Hyphens stay as they are: `a-b` with `c` and
`a` with `b-c` would otherwise give the same name.

The rule is a pure function in `wtctl-model`.

### 7. The output

`warnings` has the form that `attach` and `env` have. In human form they are lines on
standard error, as the capability `cli` says.

### 8. Platforms

Nothing here differs between Linux and macOS. `wtctl-adapters` uses nothing that Windows
does not have.

### 9. Tests

A fake adapter keeps its resources in a folder, and can be told to fail at a step. With it,
the orchestrator is tested for:

- the order, both ways, and links in a diamond;
- a failure at each step, and the run after it;
- a changed setting, a resource that is gone, and one that lives inside another;
- a removal that fails in `attach` and in `detach`, and something left behind;
- an environment that is removed meanwhile, and a resource that appears meanwhile.

The hash and the name each get a table of examples. Through the binary, only the empty list
of warnings can be seen for now.

## Risks / Trade-offs

- [The interface is guessed before a real adapter exists] → All of these changes are in one
  pull request, and `add-postgres` can still change it. If so, this document is corrected.
- [A failed removal is forgotten, and the thing stays] → The warning names it with its
  address. wtctl is for development, where a leftover does little harm.
- [Two `attach` at once both rebuild a resource] → Both end with the same record and the
  same name, and creating can be repeated.
