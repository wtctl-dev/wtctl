# Design

## Context

`wtctl-config` reads one setting, `project`, and ignores the others. A failure
to read the config is one sentence. `attach` and `status --all` are the only
commands that read it.

`serde-saphyr`, which reads the YAML, can give the line of every key and value.
This was tried with version 3.1:

| Written | Read as text |
| --- | --- |
| `A: 1.10` | `1.10` |
| `A: on`, `A: 0x1F` | `on`, `0x1F` |
| `A:`, `A: ~`, `A: [1]` | an error with its line |
| `A` twice | an error with the line of the second one |

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Every variable has exactly one place, and a person can tell from the config
  alone which namespace a folder belongs to.
- The forms that later changes add, `include` and generated values, fit in
  without changing a config that works.

**Non-Goals:**

- A way to share a value between namespaces. It comes with references.

## Decisions

### 1. The settings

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

`path` is required, also for the only namespace. Without it, a command could
not tell from its folder which namespace is meant, and there would have to be
a second rule for such a namespace.

*Alternative:* variables at the top level that every namespace sees. A
variable would then have two possible places, and a rule would have to say
which one wins. They can be added later without breaking a config, but could
not be taken away.

### 2. The limits on names

They are strict, because a limit can be lifted later but not introduced.

- **Namespaces:** their names will become part of the names of databases and
  Compose projects. Some of these names ignore case, and Postgres cuts a name
  at 63 bytes.
- **Variables:** these are the names that every shell can use. The prefix
  `WTCTL_` is kept, so that wtctl can tell a hook about itself later without
  clashing with the project's own variables.

### 3. Choosing the namespace

Git says where the current folder is, with `git rev-parse --show-prefix`. It
gives the path below the root of the worktree, so wtctl never compares two
absolute paths, of which one may lead through a link.

The path is compared with the folder of each namespace part by part, and the
longest match wins. `./apps/web/` is brought into the form `apps/web` when the
config is read.

A namespace whose `path` is a symbolic link inside the repository is not
found from inside the folder, because git gives the real path. With a namespace
around it, such as one at the root, a command would even use that one without a
word. So `validate` refuses such a `path` and names the real folder. The other
commands do not check it, as they do not check that the folder exists.

### 4. Problems

```
 wtctl-config                              cli
 +-----------------------------+           +-----------------------------+
 | read(root)                  |---------->| attach, status --all, env   |
 |   stops on rules broken,    |           |                             |
 |   ignores unknown settings  |           |                             |
 | validate(root)              |---------->| validate                    |
 |   stops on both, and on a   |           |                             |
 |   folder that is not there  |           |                             |
 +-----------------------------+           +-----------------------------+
```

Each setting is read by a visitor of wtctl's own, which keeps the line of every
key and goes on after a broken rule. `deny_unknown_fields` of `serde` would
stop at the first unknown setting, and so cannot list them all. An error of the
YAML parser itself ends the reading, which is why a file that is not YAML gives
one problem.

`ErrorCode` stays as it is. The CLI's error for an invalid config carries the
list, and `output` writes it into `error.problems`. That is an added field, so
the schema version stays 1.

In human form:

```
$ wtctl validate
error[config_invalid]: the config /work/app/wtctl.yaml has 2 problems
/work/app/wtctl.yaml:9: namespaces.web.path: `/srv/web` is absolute; ...
/work/app/wtctl.yaml:12: namespaces.web.varaibles: there is no such setting
```

With a single problem, it is in the first line itself, because agents and
people often read only that.

### 5. What `env` needs

`env` finds the state of the worktree first, and reads the config only when it
is attached.

For the variables of this change, an environment is not necessary: they are
the same in every worktree. It is required from the start all the same, for
two reasons. The ports that come next exist only in an environment, and a
command that worked without one would then begin to fail. And an agent that
runs `env` in a worktree it forgot to attach gets told so.

*Alternative:* `env` works everywhere until something needs an environment.
Whether a command works would then depend on what is in the config.

### 6. The output of `env`

In JSON the variables are a list of objects, and not one object with the names
as its keys. The `cli` spec promises that every key is in lower case, and a
list leaves room for more about a variable, such as whether it is secret.

In human form, `eval "$(wtctl env)"` sets the variables in a POSIX shell. A
value is put in single quotes when it holds anything but letters, digits and
the characters `_./:@%+,-`. `=` is not one of them, because zsh, the shell of
macOS, puts the path of the program `ls` in the place of `=ls`.

### 7. Where the code goes

- `wtctl-config`: the settings, the rules, and finding the namespace of a
  folder. It still knows nothing about git.
- `src/cli/`: the two commands, and the question to git.
- `src/orchestrator/` stays empty. Resolving variables moves there with the
  first value that has to be worked out.

### 8. Platforms

`path` always uses `/`, so the same config works on native Windows later.

macOS ignores case in the names of files, so it finds the folder `apps/web` as
`apps/Web` too. Git gives the real name, and a command in that folder would then
not find its namespace. `validate` therefore compares `path` with the names that
the folders have, and the same config is valid on every system.

### 9. Tests

- **In `wtctl-config`:** one table of configs with the problems each has, and
  one of folders with the namespace each belongs to.
- **Through the binary:** `validate` and `env` in both forms with snapshots,
  each state of the worktree that `env` refuses, and a POSIX shell that
  evaluates the output of `env`.

## Risks / Trade-offs

- [A misspelt setting goes unnoticed by every command but `validate`] → That is
  the price of reading configs of other versions. `validate` is one of the
  commands agents use, and the skill will tell them to run it after a change
  to the config.
- [A later change gives a meaning to text such as `${...}` in a value, and an
  existing value changes] → wtctl is on `0.x`, and that change will name it.
- [`env` needs the server although nothing comes from it yet] → `attach`
  needed it too, so it is running.

## Migration Plan

A config from an earlier build needs a `namespaces` setting. The message of
the error shows the shortest one that works.

## Open Questions

None.
