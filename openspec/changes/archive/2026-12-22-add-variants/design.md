# Design

## Context

A variable is known by its `VariableName`, which is its namespace and its name. References, the order in which they are
filled in, generated values, what a resource uses, leftovers and the scope of `rotate` all compare it. The server keeps
a generated value under the environment, the namespace, the resource if it has one, and the name.

A `Template` turns a relative name such as `${PORT}` into a `VariableName` with the namespace that the text belongs to.

## Goals / Non-Goals

**Goals:**

- One place knows what a variant takes over from its namespace. Everything after it sees a complete set.
- The default values behave as before, and are stored as before.

**Non-Goals:**

- A general way to combine sets, such as variants of variants.

## Decisions

### 1. The variant is part of the name

`VariableName` gets `variant: Option<String>`, between the namespace and the name. `None` is a default value. It is shown
as `web.test.PORT`, which is also how a reference is written. All code that compares names tells the two apart without
knowing about variants, such as whether a resource uses a value.

*Alternative:* `web.test` as the name of a namespace. Nothing would have to change on the server, but a text would have
two meanings, and `rotate --namespace web` would have to take it apart again.

### 2. The config completes each variant

After all files are read, each variant gets the variables that it does not list:

```
 of the namespace                 in the variant `test`
 ------------------------------   ---------------------------------------
 APP_URL: http://...:${PORT}  --> the same text, which belongs to `test`,
                                  so ${PORT} is web.test.PORT
 KEY: {generate: text}        --> the text ${web.KEY}, the default value
```

A text belongs to a namespace and a variant, and `seen_from` takes both. With that, a variant is only more variables. The
order of references, the values that the vault and the resources have to give, and the values that the server has to make
come out right with the code that is there.

A resource belongs to the namespace, so a plain name in its settings is a default value.

*Alternative:* completing the set when a command asks for it. Then each user of the config would need the rule: the
order, the vault, the env files and `rotate`.

### 3. Problems are reported once

A variable that was completed is marked as such while the config is checked. A name that is missing in its text is
missing for the namespace too, because a variant takes nothing away. So it is not reported again. A circle is not
reported again when every variable in it was completed and the default values form it too. The second part is needed for
`A: ${web.test.A}` in `web`: `web.test.A` then refers to itself, while `web.A` is not in the circle.

### 4. References

`${a.b.NAME}` is a variable of the variant `b` of `a`. `${a.resource.b.NAME}` is an output, as today. The names that are
kept for namespaces are kept for variants too, and `resource` is one of them, so the two cannot be mixed up.

`${web.NAME}` in a variant of `web` is the default value. This is how a variant builds on it, as in
`NAME: ${web.NAME}-test`, while `NAME: ${NAME}-test` is a circle.

### 5. The database

A migration adds the column `variant` to `generated_value`, which is empty for a default value, and builds the unique
index anew with it. A check allows no row with both a variant and a resource. SQLite can do this without a new table, so
the values stay.

A secret is encrypted together with its place, which is made of the parts of its key. That of a resource is
`namespace, resource, name`, so `namespace, variant, name` would be the same for a variant and a resource that are both
called `test`. The place of a value of a variant therefore gets one part more. That of a default value does not change.

### 6. Rotate

`Scope::Variable` holds a namespace and a name, and no variant, so it fits the variable in all of them. The two other
scopes fit already. `rotate` gets no flag. A flag would need a rule for what `rotate --namespace web` means without it, and
either answer surprises somebody.

This has a price. When a variant no longer has a generator of its own, the value is left behind, and the only command that
removes it also replaces the default value of the same name. `status` says so. Nothing breaks when it stays, and
`detach` removes it.

### 7. The commands

`env`, `exec` and `shell` pass a namespace and an optional variant to the same function, which also gives the env files
their values. The lookup of the namespace comes first, then that of the variant.

`requested_format` reads the command line of `exec` without clap, to find out where the program starts. It knows that
`--namespace` takes a value, and has to know the same of `--variant`.

In JSON, `variant` is always there, and `null` for a default value, as `config` is in `status`.

### 8. Tests

- **In `wtctl-config`:** the table of configs, for the rules, the names, both forms, references and circles, against the
  schema too. A table of what a variant has in the end.
- **In `wtctl-registry`:** a default value, one of a variant and one of a resource with the same names, also encrypted; and
  the scopes of `rotate`.
- **Through the binary:** `env`, `exec` and the files with and without a variant, compared with each other; `rotate` and
  `status`; and `variant_not_found`. Snapshots of the JSON.

Nothing here depends on the operating system.

## Risks / Trade-offs

- [Tests run on the port of the app, because the variant does not list `PORT`] -> The schema and the README say that a
  generated value is shared unless the variant has a generator too.
- [`API_URL` of the variant leads to the default `api`, although `api` has a variant `test`] -> This is on purpose, so that
  no reference depends on how a command was started. The variant writes `${api.test.PORT}` when it needs that.
- [A program that is started in `wtctl shell --variant test` with a plain `wtctl exec` still has variables that only the
  variant declares] -> The same is true for two namespaces today. All others get the default value.
- [Without a value in the shell, `attach` warns for the namespace and for each variant with env files] -> Each file lacks
  it, and each warning names the variable that is concerned.
