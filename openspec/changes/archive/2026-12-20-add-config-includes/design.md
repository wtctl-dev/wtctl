# Design

## Context

With `add-namespaces` in place, `wtctl-config` reads one file and returns the
namespaces, the rules that are broken, and the settings it does not know. Each
namespace has a name, a folder and variables.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Which form a project uses is settled by one thing, `include`, and can be seen
  in the first lines of the root config.
- After reading, nothing in wtctl knows which form was used.

**Non-Goals:**

- Mixing the forms, such as an inline namespace beside an included one. There
  would be two places to look for a namespace.

## Decisions

### 1. The two forms

Everything in the root config:

```yaml
project: w8n3r6ty
base_branch: "main"

namespaces:
  app:
    path: .
    variables:
      LOG_LEVEL: debug
  web:
    path: apps/web
    variables:
      LOG_LEVEL: info
```

The same with a config for each app:

```yaml
# wtctl.yaml
project: w8n3r6ty
base_branch: "main"
include:
  - apps/web

namespace: app
variables:
  LOG_LEVEL: debug
```

```yaml
# apps/web/wtctl.yaml
namespace: web
variables:
  LOG_LEVEL: info
```

In the second form there is no `path`. The folder of the file says it, so a
folder can be moved with its config, and only `include` changes.

An empty `include` still chooses the second form. What counts is whether the
setting is there.

### 2. A list, and not a search

The root config names each folder. A search would also find configs that are
not meant: in test fixtures, in examples, and in a vendored repository that
uses wtctl itself. It would also have to walk the whole repository for every
command.

The price is a line in the root config for each new app, and forgetting it is
easy. Without a check, a command in the new app's folder would quietly use the
namespace of the root. So a command that chooses the namespace by folder looks
for a config in each folder from the current one up to that of the namespace,
and stops if it finds one that is not part of the project.

This check also holds in the first form, where a config below the root has no
meaning. There the message says to put its settings into `namespaces`, because
following the advice to add it to `include` would mix the forms.

A folder in a repository of its own, such as a submodule, cannot be included.
Git gives that repository as the root, so a command in it would read the app's
config as a root config. `validate` refuses it. Such an app can be declared
with `namespaces`, where `--namespace` reaches it from the outer repository.
`wtctl-config` does not know about git, so the caller tells it which folders
are repositories.

*Alternative:* a pattern such as `apps/*`, as package managers have. It can be
added to `include` later, when somebody asks for it.

### 3. Reading in two steps

```
 text of the root config
        |
 Root: settings, folders to include          (wtctl-config, no files)
        |
 the caller gets the config of each folder
        |
 Config: the namespaces of all of them, or the problems
```

The rules work on text, with the name of the file it came from. Getting the
text is apart from them. `add-project-wide-config` needs that, because it gets
the same files from git and not from the folder, and `wtctl-config` must not
know about git.

The folders that were included stay with the `Config`, so that the check in 2
can tell an included config from another one.

A rule that concerns two files, such as a namespace that is declared twice, is
one problem in the second file whose message names the first.

### 4. All or nothing

A command needs the whole config to be valid, also when it works on one
namespace only. An environment holds every namespace, so one that is broken
would otherwise show only later, half-way through `attach`.

### 5. Platforms

Nothing here depends on the operating system.

### 6. Tests

- **In `wtctl-config`:** the table of configs from `add-namespaces` grows by
  the rules of this change, and one test compares the same project in both
  forms.
- **Through the binary:** `validate` with problems in two files, and the check
  for a config that is not included.

## Risks / Trade-offs

- [Two forms are more to document and to learn] → The starter config has one
  form only, and the error for a mixed config says which setting to move.
- [Running a command inside an example that has a config of its own fails] →
  That folder is a project of its own, or should be included. `--namespace`
  works either way.
- [A broken config of one app stops the commands in all of them] → The message
  names the file and the line.

## Open Questions

None.
