# Design

## Context

A root config has two forms today, and `include` tells them apart. Its design said
that an empty `include` still chooses the second form. So `include: []` with
`namespace` is already a project with one app. This change makes that line
unnecessary.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- One rule that tells the forms apart, and not one more form.

**Non-Goals:**

- Fewer settings than `project` and `namespace` for the smallest config.

## Decisions

### 1. `namespaces` tells the forms apart

| | With `namespaces` | Without |
| --- | --- | --- |
| This file declares | every app | the app in its own folder |
| Other files | none | those in `include`, if there is one |
| At the top level | no `include`, `namespace` or `variables` | `namespace`, `variables`, `include` |

An included config then looks like a root config without `project` and
`base_branch`, and a project grows from one app to several by one line.

*Alternative:* a third form next to the two. It would allow the same configs, but
the rules and the messages would have to name three cases.

### 2. An `include` that is not there is an empty one

`Config::included` becomes a plain list, because nothing distinguishes the two any
longer. As a consequence, `wtctl validate` no longer says that a config differs
from the one in force when the only difference is `include: []`, or the form in
which a project with one app is written. Both mean the same.

### 3. The messages

| The config has | The problem |
| --- | --- |
| `namespaces` and `include` | at `namespaces`, as today |
| `namespaces` and `namespace` or `variables` | at the latter: it does not go together with `namespaces`; describe the app in there |
| `variables` and no `namespace` | at `variables`, as today: it belongs to no namespace; add `namespace` |
| an empty `include` and no `namespace` | at `include`, as today |
| an empty `namespaces` | at `namespaces`: it holds no namespace; add one, such as `root: {path: .}` |
| none of them | the file: it has no namespace; for a single app, add `namespace: root` |

Each mistake is reported once. `variables` without `namespace` is not reported
again as a config without a namespace.

### 4. What `init` writes

```yaml
# The namespace of the app at the root of the repository, which holds its
# environment variables. Each further app has one of its own: a file
# `wtctl.yaml` in its folder, with its own `namespace` and `variables`, and
# the folder in `include`.
namespace: root
# variables:
#   LOG_LEVEL: debug
# include:
#   - apps/web
```

The name stays `root`, so that every command finds the app without `--namespace`,
as today.

### 5. The schema

With `project`, `base_branch`, `namespaces` or `include` in it, a file is still
taken for a root config. The branch below that asks for `namespaces` in place of
`include`.

One mistake is now left to `validate`: `project` in an included config. Such a file
looks just like the root config of a project with one app, and only where it is
tells them apart. The spec of the schema already allows for that.

The first whole example becomes the short form. The one with two apps keeps
`namespaces`.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

The tables of `wtctl-config` cover the rules and the schema together. The case with
`namespace` and `variables` without `include` moves from the broken configs to the
valid ones. The snapshot of what `init` writes changes. One test through the binary
is enough for `wtctl env` with the short form, and the one that uses a config of
`init` can be it.

## Risks / Trade-offs

- [There are two ways to write a project with one app] → `init` and the first
  example of the schema show one of them. The other has to stay, because a project
  with several apps in one file is written like that.
- [An older wtctl refuses the short form] → There is no release yet.
