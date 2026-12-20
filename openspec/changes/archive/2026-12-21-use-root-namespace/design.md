# Design

## Context

`env`, `exec` and `shell` look for the deepest namespace whose folder holds the
current folder. `add-rotate` adds a command that does not, because it throws
something away. Without a namespace, it works on all of them.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- One rule for every command that works on a namespace, now and later.

**Non-Goals:**

- Fewer namespaces. An app reads fixed names, such as `PORT`, and a process has
  one value for each. Namespaces are what lets two apps have their own.

## Decisions

### 1. The root namespace is the one in `.`

| Command, in any folder | Works on |
| --- | --- |
| `wtctl exec npm start` | the root namespace |
| `wtctl exec --namespace web npm start` | `web` |
| `wtctl rotate` | the values of the root namespace |
| `wtctl rotate PORT` | `PORT` of the root namespace |
| `wtctl rotate PORT --namespace web` | `PORT` of `web` |
| `wtctl rotate --all` | every value |

The config can say this already: every namespace has a `path`, and no two have
the same one. So there is nothing new to declare, and it works in both forms of
the config.

*Alternatives:*

- *The name `root` decides.* Then every config would have to use that name, also
  one for a single app that has a better one.
- *The only namespace, if there is just one.* Adding a second one would break
  every command that has no flag.
- *The folder for the commands that only read, and the flag for the others.* It
  is shorter in a monorepo, but there would be two rules to know.

### 2. A project without a root namespace

A monorepo may have nothing at its root. Commands without the flag then fail with
`namespace_not_found`, and the message lists the namespaces. wtctl does not pick
one.

### 3. `rotate --all`

Without `--all`, `rotate` would be the one command for which no flag means every
namespace. It also throws away the most, so it is right that it has to be asked
for. `status --all` uses the same word for more than the usual.

`--all` together with a variable or with `--namespace` is an error of the command
line. `--all` needs no root namespace, and also removes what namespaces that were
taken out have left behind.

The request to the server has these scopes already.

### 4. The name `root`

`init` writes `root`, because that is what the namespace is. A reference then
reads `${root.PORT}`. Whoever has one app can rename it.

`root` for another folder is an error in the config, because everybody would take
it for the namespace that commands use by default.

### 5. A config that is not included

In the folder of a config that nobody included, `env` used to fail, so that
nobody got the variables of the app around it. Now no folder changes what a
command does, so this check has nothing to protect.

One part of it stays useful. An app that only a branch has is not in the config
in force, and `--namespace` with its name fails. The message then names the base
branch and `wtctl attach --config`. So it does when only a branch has the root
namespace, and a command without the flag fails.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

- **In `wtctl-config`:** `root` for another folder, in both forms. The tests of
  the namespace of a folder go.
- **Through the binary:** `env` in several folders gives the same, a project
  without a root namespace, an app that only a branch has, and `rotate` without
  a flag, with `--all` and with flags that do not go together.

## Risks / Trade-offs

- [Somebody starts an app in its folder and forgets the flag. The app then gets
  the variables of the root namespace, such as its `PORT`, and nothing says so] →
  The start script of the app holds the flag, so it is written once. A monorepo
  that has no app at its root can leave out the root namespace, and the command
  then fails.
- [Every start script in a monorepo gets longer] → That is the price of one rule.
