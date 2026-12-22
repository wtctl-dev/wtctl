# Design

## Context

`cli::env` works out the variables of one namespace for `env`, `exec` and `shell`. It asks the server for
the generated values and the vault, and the resources for their outputs, and `orchestrator::variables` puts
them together. `attach` and `rotate` do not do this today: they only make values and set resources up.

`attach` ends with copying, which can bring over a `.env` of the main checkout with the values of its
environment. Copying makes an item in `.wtctl/copies`, on the filesystem of the worktree, and renames it.

## Goals / Non-Goals

**Goals:**

- A file and `exec` cannot disagree, because one piece of code works out the values for both.
- `add-variants` only adds more sets of variables to write, and changes nothing here.

**Non-Goals:**

- Guarding against another command in the same worktree at the same time.
- Support for a reader with rules of its own, such as `docker run --env-file`.

## Decisions

### 1. The steps

```
 attach: values --> resources --> copies --+
                                           +--> env files
 rotate: values --> resources -------------+
                                                   |
       cli::env: the variables of each namespace <-+
                         |
       orchestrator::env_files: text --> .wtctl --> rename to its place
```

| Module | Job |
| --- | --- |
| `wtctl-config` | Checks each path, and gives it a form that starts at the root |
| `cli::env` | Gives the variables of a namespace, to `env`, `exec`, `shell` and the files |
| `orchestrator::env_files` | Turns variables into the text of a file, and writes it. It does not print |
| `cli::env_files` | Goes through the namespaces, and builds output and warnings |
| `cli::git` | Tells which of the files git does not ignore |
| `wtctl-platform` | Puts a private file in its place |

### 2. The values are asked for again

`cli::env` is split in two. One part finds the worktree, its environment and its config. The other gives the
variables of a namespace for those, and the env files use only that one. It asks the server again after the
resources are ready, although `attach` has some of the values already. That is a few short requests, and
only if there is an env file.

*Alternative:* handing on what `attach` has collected. Setting a resource up can replace values, so this
would be a second way to the same result, which can be wrong when the first is right.

A variable that is too long fails `attach` with `variable_too_long`, as it does `exec`.

### 3. Quotes

There is no standard for these files. A value is written in the first form that fits:

| Form | When |
| --- | --- |
| `NAME=value` | Only letters, digits and `_./:@%+,-`, or empty |
| `NAME='value'` | No `'`, no two backslashes in a row and none at the end |
| `NAME="value"` | None of `"`, `\`, `$` and the backtick |
| left out, with a warning | Anything else, and any value with a carriage return |

This was tried with 23 values, such as JSON, two lines, `$(id)` and spaces at the ends. 17 have a form.
dotenv 18.0 for Node, `node --env-file` of Node 24, python-dotenv 1.2, dotenv 3.2 for Ruby, Docker Compose 5.1
and bash read all 17 as they are, with one exception. python-dotenv replaces `${NAME}` also in single
quotes. Vite 8.4 does the same with every `$`. The escape that Vite knows, `\$`, is read as it is by
others, so there is no form for all of them.

- Two backslashes: python-dotenv makes one of them, also in single quotes.
- A carriage return: dotenv for Node turns it into a line feed.

*Alternative:* a setting for the reader of each file. That can be added when somebody needs it.

*Alternative:* the quotes of `wtctl env`. They are for a shell, and write a `'` as `'\''`, which dotenv does
not read.

### 4. Writing

The text is compared with the file first. If they are the same, only the permissions are put right, which
does not change the modification time. Otherwise the file is made in `.wtctl` with mode 0600 and renamed.
The rename replaces a link and not what it leads to, and nobody reads half a file. A draft next to the file
could stay there after a crash, with secrets in it and not ignored by git. The folder for the draft is made only when
a file differs, so a worktree that is right already need not be writable.

`write_private_file` in `wtctl-platform` does this with a draft next to the file. It gets a second form that is
given the place of the draft.

Before that, each folder from the root of the worktree to the file is looked at without following links. A link
ends the command. If the folder of the namespace is missing, its files are skipped. If a folder below that is
missing, the path is most likely wrong, so the command fails. An empty folder of a namespace counts as missing: git keeps none, except
for a submodule that was not fetched, and it does not fetch one into a folder that has a file.

A config is shared, and the file system of macOS ignores case. So `.git` and `.wtctl` are refused in any case, and two
files that differ only in case are one, on every system. The two folders are refused as the folder of a namespace too,
because the path of a file starts there.

On Windows, the mode has no meaning, and a file that is open cannot be replaced. Both are behind that one
function.

### 5. Failures

The error is `environment_file_failed`, which exists for the files in `.wtctl` and names the action and the path.
Files are written one after the other, and the first failure ends the command. Running it again finishes the rest.

`attach` goes back to "not attached" only while the environment has no resource and setting them up fails. The env
files come after that, so the worktree stays attached.

### 6. Git

`git check-ignore --quiet` is asked about each file, and says with its status whether git ignores it. It says no for a
file that git tracks, also when a pattern covers it, so one question answers both. This was tried with git 2.53.
Only `attach` asks.

- Each question is asked in the folder of the file. Asked at the root, git refuses a file in a submodule, and an app
  can be one.
- `--literal-pathspecs` does not work with this command. The path starts with `./` instead, so that git does not take
  a name with a `:` at the start for an instruction. `GIT_LITERAL_PATHSPECS`, which git sets for its hooks, is cleared
  for the same reason.

### 7. Warnings

A variable that is left out is named with its namespace, as in `web.STRIPE_KEY`, and gets the message of `env`.
`attach` already warns about each missing value of the vault. So it leaves out the warnings about variables whose
reason is one of those. `rotate` has no such list, and gives all of them.

### 8. Tests

- **In `wtctl-config`:** the table of configs, for each rule of a path and a file that is named twice.
- **In the orchestrator:** a table of values and their form. Files in a temporary folder, for a link, a link on
  the way, permissions, and a file that is right already.
- **Through the binary:** `attach` in two worktrees, compared with `exec`; `rotate`; a missing value; a file that git
  tracks and one that it does not ignore; and a snapshot of the JSON.
- The readers are not part of the tests, because they would have to be installed. bash is: the file is read with
  `.` and compared.

## Risks / Trade-offs

- [The first `attach` after `env_files` is added replaces a `.env` with keys that a developer collected, in every
  checkout, and git has no copy] → This was discussed and accepted. The PRD lists it as a known risk, and the
  schema says it at the setting.
- [Secrets are in plain text in the worktree, and stay there after `detach`] → Only the user can read the file, and
  `attach` warns when git does not ignore it. The PRD lists it as a known risk.
- [After a change to the config or the vault, `exec` has the new value and the file does not] → `attach` writes it, and
  `vault set` says so.
- [The file holds the values of the shell in which `attach` ran, and another shell has others] → The spec says so. A
  project that needs one value everywhere puts it into the config or the vault.
- [A reader expands a `$` in a value] → No form prevents it for all. Values that wtctl makes hold no `$`.
