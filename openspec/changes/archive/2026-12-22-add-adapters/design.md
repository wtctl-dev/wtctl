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

    fn is_secret(&self, setting: &SettingPath) -> bool;
    fn parse(&self, written: &Setting) -> Result<Self::Settings, Vec<SettingProblem>>;
    fn output_names(&self, settings: &Self::Settings) -> Vec<OutputName>;
    fn outputs(&self, record: &Self::Record, values: &Values) -> Result<Outputs, Failure>;
    fn describe(&self, record: &Self::Record) -> String;

    async fn check(&self, settings: &Self::Settings, values: &Values) -> Result<(), Failure>;
    async fn plan(&self, settings: &Self::Settings, values: &Values, name: &str)
        -> Result<Plan<Self::Record>, Failure>;
    async fn create(&self, record: &Self::Record, values: &Values) -> Result<(), Failure>;
    async fn remove(&self, record: &Self::Record, values: &Values)
        -> Result<Vec<LeftBehind>, Failure>;
}
```

`Plan` holds the record and the values that the server has to make. The names may still
change while this is built.

- An adapter is a value, so that one can hold what it needs. The fake one holds its folder
  and the step at which it fails.
- `parse` and `output_names` contact nothing, so `validate` can use them.
- `check` runs for every resource that is to be created, before the first change. When a
  setting comes from a resource that does not exist yet, it checks only the tool.
- `create` finishes what is there. `remove` succeeds when nothing is there.
- `describe` says what the resource is and where, because the warning about one that cannot be
  removed has to name that. Only the adapter knows it.
- `outputs` fails when a value that it needs cannot be decrypted.
- A `LeftBehind` names the part that stays and what it stays for.

There is no `renew` yet, because nothing would call it. `add-resource-renewal` adds it.

### 2. A set of adapters with different types

`Adapters` holds them by kind, and hides `Settings` and `Record` behind a private trait
that takes and returns JSON. This is the one place with `Box<dyn ...>`, because the kind
is known only at run time. `Adapters::built_in()` is the lookup, and is empty for now.
`Adapters::with` adds one, which the tests use.

A record that the adapter cannot read is a `Failure`, and so a resource that cannot be
removed.

`Adapters` offers `check`, `plan`, `create`, `remove` and `describe`. The rest of the trait is not
reached through it before `add-resource-config` asks for it.

### 3. A setting, and where its value comes from

An adapter gets a tree of `Setting`: a text, a list or a map, each with its line. A text
is one of these:

| Text | What it is | What a record holds |
| --- | --- | --- |
| `Plain` | Written in the config, or filled in from the shell or a variable | The text |
| `Named` | A secret, a generated value or an output of another resource. The adapter does not see what the config says | The path of the setting, such as `server.password` |
| `Open` | A reference that is not filled in. Only `validate` has these | Nothing, because nothing is planned |

So a record can say "what `server.password` stands for" and the adapter never learns
where it came from. The orchestrator stores what each path stands for, and builds `Values`
from that when an operation runs. That works in `cleanup` too, which has no config.

Both go in `details`, the JSON that the server keeps without understanding it. It has two
parts: the record of the adapter, and the list of paths with what each stands for. Only the
orchestrator knows this form, and an adapter sees only its own part. Here, a path can stand
for a secret of the resource. `add-resource-config` adds the vault, generated values of
variables and outputs, because it reads the references.

A type that carries a secret prints nothing of it in its `Debug` form.

*Alternative:* the adapter stores the reference itself. It would then have to know what
the vault and the shell are.

### 4. What the orchestrator does

`attach`:

```
 read the records -> compare with the config -> check all that is to be created
   -> remove what changed or is gone, in the reverse order, and forget each at once
   -> for each in order:
        new or removed above:  fill in -> plan -> record -> create -> ready
        unfinished:            store its secrets -> create -> ready, from the record
                               that is there
        ready:                 store its secrets
```

`detach` and `cleanup`:

```
 read the records -> remove each, in the reverse order, and forget it at once
   -> drop the environment, naming what was left behind;
      if the server knows one more, begin again with that
```

A resource is forgotten as soon as it is removed, so the server never calls something ready
that is gone. Otherwise a config that is changed back, or an `attach` after a `detach` that
was cut short, would find a ready resource with the right settings and leave it alone. When
a command dies between the two steps, the record is still there, and removing can be
repeated. Only when it dies at that very moment, and `attach` then finds the old settings, is
the loss not noticed. `detach` and then `attach` helps.

The values go with the record, so a resource that is rebuilt has a new password and new
ports. Programs get them when they are started again.

*Alternative:* keeping the row until the new record takes its place. The values would stay,
but the row would need a third state, `removing`.

An unfinished resource is not checked and not planned again. A check, too, would ask the server
that the settings lead to now. Planning can look at the shell, and could lead
to another server. The new record would then hide what was begun on the first one.

The secrets of a resource that stays are sent to the server when they are not those that it
has, together with the hash. Otherwise a `create` that failed because of a wrong password would
fail each time, although the password was corrected: the hash holds only the reference. The
request changes nothing else of the resource.

When `create` fails, `attach` looks whether the record is still there. If not, somebody has
removed the environment meanwhile and could not see the parts that came later, so `attach`
removes them.

`detach` gives the server the whole records of what it leaves behind, and not only the names.
Another `attach` can have created one of the names anew, on another server than the one that
the warning names.

`attach` runs these steps from now on, after `.wtctl` is written, with an empty list of
resources from the config. So the code is in use, and `add-resource-config` only has to
fill the list.

The orchestrator reaches the server through a trait, `Records`, which `cli::client`
implements. The answer `HasResources` becomes an outcome there, and is no longer an error.
The tests implement it with a registry in a temporary folder, so that the real rules of the
server apply.

### 5. The hash

The text that is hashed is made from the kind and the tree. Maps are sorted. Each part is
written with its type and its length in front, so two different trees never give the same
text. `Plain` goes in as its text, and `Named` as a mark. What the config says in the place of each
`Named` text follows after the tree, with its path. When the adapter calls the setting secret,
that is only its references: the hash is not encrypted, and a weak password that the config
holds could be guessed from it. The number of the form is 1.

Hashes of two forms cannot be compared. A resource whose hash has another form is left alone,
and gets the new hash.

A dot in a key is written as `\.` in the path of a setting, so that `a.b` and `b` in `a` have
different paths.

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

When a command fails after something was left behind, or after `attach` removed a resource, nothing
else knows of it any more. The document of a failure has no `warnings`, so they are then printed on
standard error, with `--json` too.

`attach` names what it rebuilt or removed in its human form. In JSON, `add-resource-config` adds
that.

### 8. Platforms

Nothing here differs between Linux and macOS. `wtctl-adapters` uses nothing that Windows
does not have.

### 9. Tests

A fake adapter keeps its resources in a folder, and can be told to fail at a step. With it,
the orchestrator is tested for:

- the order, both ways, and links in a diamond;
- a failure at each step, and the run after it;
- a changed setting, and a resource that is gone;
- a setting that is changed back after the removal, and `attach` after half a `detach`;
- an unfinished resource that is not planned again;
- a removal that fails in `attach` and in `detach`, and something left behind;
- an environment that is removed meanwhile, also when the adapter fails, and a resource that
  appears meanwhile, also under the name of one that was left behind;
- a secret that is corrected, and a hash of another form.

The hash and the name each get a table of examples. Through the binary, a resource of a kind that
wtctl does not know is recorded by the test itself, which shows the warnings and the error code.

## Risks / Trade-offs

- [The interface is guessed before a real adapter exists] → It is private to wtctl, and
  `add-postgres` can still change it.
- [A server that is rebuilt would leave the databases in it recorded as ready] → No kind can
  hold another one in phase 1. Containers bring that link with them, in phase 3.
- [A failed removal is forgotten, and the thing stays] → The warning names it with its
  address. wtctl is for development, where a leftover does little harm.
- [Two `attach` at once both rebuild a resource] → Both end with the same record and the
  same name, and creating can be repeated.
