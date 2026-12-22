# Design

## Context

`wtctl-config` reads YAML with the line of each setting, splits texts into templates, and
sorts all variables so that each comes after those it refers to. It knows nothing of adapters
and may depend only on `wtctl-model`. The orchestrator resolves variables from what the config,
the server and the shell give.

`add-adapters` gives the orchestrator everything it needs to set up resources, once somebody
hands it their settings.

## Goals / Non-Goals

**Goals:**

- One graph for variables and resources.
- `wtctl-config` never knows what a setting of a kind means.
- A mistake in a resource is reported as any other: with file, line and key, and together with
  all others.

**Non-Goals:**

- A default for `kind`, or a short form without settings.

## Decisions

### 1. How the config asks about kinds

`wtctl-config` defines a small trait:

```rust
pub trait Kinds {
    fn names(&self) -> Vec<&str>;
    fn check(
        &self,
        kind: &str,
        settings: &Setting,
    ) -> Option<Result<Vec<OutputName>, Vec<SettingProblem>>>;
}
```

The orchestrator implements it with the set of adapters. Each function that reads a config
takes it. There is no answer for a kind that is not there. Otherwise it has the outputs that
the resource will have, which is all that the references need. A `SettingProblem` has the path and the line, and `wtctl-config` adds the file
and the key before it.

*Alternative:* checking the resources in a second pass, outside of `wtctl-config`. A person
would then see the problems of the variables first, and those of the resources only after they
are fixed.

### 2. Everything unknown is an error

A setting that wtctl does not know is ignored by most commands, because a branch can hold a
config for another version. Inside a resource it is an error for every command, as it is inside
a generator. With `sever` in place of `server`, `attach` would otherwise make the database on
another server than the one that is written there.

### 3. One graph

A node is a `VariableName` or a `ResourceName`. The walk that sorts variables and finds circles
already works on indexes, so it does not change. `Config::order` holds nodes, and `needed_by`
gives those that a namespace needs.

A link between two resources needs more than the graph, because a variable can stand between
them. A resource uses whatever it reaches through variables.

### 4. References

After `resource.`, a reference has the name of the resource and the output, both of which can
have no dot. So the parts between the dots tell the forms apart:

| Parts | Form |
| --- | --- |
| 1 | `${NAME}` |
| 2 | `${namespace.NAME}`, or a kept word such as `vault` |
| 3 | `${resource.name.OUTPUT}` |
| 4 | `${namespace.resource.name.OUTPUT}` |

`resource` is already a name that no namespace can have.

### 5. Filling in settings

`orchestrator::variables` resolves the templates of variables to a text. The settings need to
know where each part of a text comes from, so a module of its own, `orchestrator::settings`,
fills them in. Both look up the shell and the vault with the same code. Each text of the
settings becomes `Plain` or `Named`:

- It is `Named` when the adapter calls the setting secret, or when any reference in it leads,
  through variables or not, to the vault, to a generated value or to an output.
- For a `Named` text, the hash gets the text of the config with every variable replaced by what
  it stands for, until only references to the vault, generated values and outputs are left. A
  part that comes from the shell or is written in the config is a part of it, unless the
  setting is secret. Then only the references are given for the hash.
- What a `Named` text comes to is stored as a secret of the resource, so it is encrypted, and
  `cleanup` needs neither the config nor the shell.

`attach` already stores those secrets again when they have changed, also for a resource that it
leaves alone, so that a password that was changed in the shell is there for `cleanup`.

*Alternative:* storing a reference to the vault with the ID of the project, and looking it up
when it is needed. The current value would then be there without another `attach`. But a text
can mix a reference with other parts, and can go through variables that the config no longer
has, so whoever removes the resource would have to resolve templates too. With one way for all
texts, `cleanup` uses the value of the last `attach`.

An output is known only once its resource is recorded. So it is filled in just before the
resource that uses it is planned. The check runs earlier. When an output is still missing then,
the adapter is told which settings it cannot know yet, and looks only for its program.

### 6. The steps of attach

```
 read the config -> read the vault for resources: fail when a value is missing
   -> create the environment -> make the values of variables
   -> check the resources -> write `.wtctl` -> set the resources up
```

When something fails before `.wtctl` is written, the environment is removed again, as today.
When something fails after that and no resource is recorded yet, such as when the first one
cannot be planned, a new worktree is detached again. The server decides this: it refuses to
drop an environment that has a resource. From the first record on, the worktree stays attached,
and the next `attach` goes on. The check comes after the values are made, because a setting can
use one.

A worktree that is detached again keeps the config that was chosen for it before.

A worktree that is attached already and goes over to another config is different. Making the
values can replace some, such as a port, so `.wtctl` is written right after that and before the
check. When the check fails, the worktree is on the new config, and its values and its config
still agree. The next `attach` goes on from there.

### 7. Outputs in variables

`env`, `exec` and `shell` ask for the resources only when the namespace needs an output. Its
adapter works it out from the record. `Resolved::Missing` gains two reasons: there is no such
resource yet, and its output cannot be told, such as when a secret of it cannot be decrypted.

An output that holds a secret is marked by the adapter. This matters only for the hash and for
what a record holds. `wtctl env` prints it, as it prints any secret of the environment.

### 8. The schema

`schema.json` stays written by hand. It describes `resources` with a place for the kinds. Each
adapter brings a JSON Schema for its settings, also written by hand, and a function puts them
together. While there is no kind, `resources` can only be empty.

The tests that compare the schema with the code run with the fake kind here, and with every
built-in kind from `add-postgres` on.

### 9. What attach reports

`kept` is in the JSON and not in the human form, so that a second `attach` stays short. A
resource that was rebuilt or removed is named with the reason: its settings changed, or the
config no longer has it.

### 10. Platforms

Nothing here differs between Linux and macOS, or would on Windows.

### 11. Tests

- **In `wtctl-config`:** the table of configs grows: both forms, names, kinds, a problem deep in a
  setting, each form of reference, a misspelt output, and circles through resources.
- **In the orchestrator, with the fake adapter:** what is `Plain` and `Named`, a value that is
  missing directly and through a variable, outputs of a ready, an unfinished and a missing
  resource, and a lost key.
- **Through the binary:** an unknown kind in `validate` and `attach`, and the empty lists in the
  output of `attach` and `status`. The rest needs a real kind, and is tested in `add-postgres`.

## Risks / Trade-offs

- [`attach` can delete a database because somebody changed the config on the base branch] → The
  data of an environment is disposable. `attach` names what it rebuilt, and why.
- [`attach` from a shell with another value of a variable rebuilds a resource] → The same. Whoever
  does not want this keeps the value in the config or in the vault.
- [Most of this cannot be seen through the binary before `add-postgres`] → Until then,
  the tests with the fake adapter cover it.
