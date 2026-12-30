# Design

## Context

- `InForce::root_namespace` in `src/cli/config.rs` gives the namespace of a command without the flag. `env`, `exec` and `shell` reach it
  through `InForce::set`, and `rotate` calls it.
- Before `use-root-namespace`, wtctl knew the app of a folder: `git rev-parse --show-prefix` gave the folder, and
  `Config::namespace_of` the deepest namespace that holds it. Both went with that change.

## Goals / Non-Goals

**Goals:**

- Nobody gets the variables of an app that they did not mean without a word.
- One rule for all four commands, as before.

**Non-Goals:**

- Shorter commands in a monorepo.

## Decisions

### 1. An error, and no choice

| Command in `apps/web` | Today | With this change |
| --- | --- | --- |
| `wtctl exec npm start` | the root namespace | fails |
| `wtctl exec --namespace web npm start` | `web` | `web` |
| `wtctl exec --namespace root npm start` | the root namespace | the root namespace |
| `wtctl rotate --all` | every value | every value |

*Alternatives:*

- *Take the app of the folder.* The same command would do different things in different folders, and `rotate` would throw away the values
  of whichever app one is in.
- *Warn, and go on with the root namespace.* The migration has then changed the wrong database already, and a warning is easy to miss
  among what the program prints.

### 2. A code of its own

`namespace_required` tells a script or an agent that the command is right but for the flag. `namespace_not_found` says that something is
missing in the config, and `usage` that the command line is wrong in every folder. The exit status is 1.

The message for the example:

```
error[namespace_required]: this folder belongs to the namespace `web`, and not to the root namespace `root`; choose one with `--namespace web` or `--namespace root`
```

### 3. Where it is checked

In the place that gives the root namespace today, so that no command can go past it. It comes before a suspended environment is started,
and before the server is asked to replace a value, as with a namespace that does not exist.

### 4. Which folder belongs to an app

The real path of the current folder is compared with that of the folder of each namespace, part by part. So `apps/web-admin` is not in
`apps/web`, and a link on either side changes nothing. `validate` refuses a namespace whose folder is a link, but `attach` does not, and a
branch can move an app and leave a link while the config in force still has the old folder.

This looks at the disk, so it is in `src/cli` and not in `wtctl-config`. A namespace whose folder is not there holds nothing.

*Instead:* the path that git gives, with the paths of the config. Git resolves links, so an app behind one would get the root namespace
without a word.

### 5. Without a root namespace

The command fails with `namespace_not_found` in every folder, and lists the namespaces. That is as explicit, so it stays.

### 6. Platforms

Nothing here differs between Linux and macOS. Where the file system ignores case, as on most Macs, both paths come from the system in the
same way. This has not been tried on a Mac.

### 7. Tests

- **Through the binary:** `env` in several folders, with one app inside another, names that begin alike and a link; `exec` that does not
  run the program; and `rotate` that replaces nothing. The tests of today that expect the root namespace in the folder of an app change.

A step of a hook and the monorepo with real apps go through the same code, so neither gets a test of its own for this.

## Risks / Trade-offs

- [A script at the root of a monorepo goes into the folder of an app and wants the root namespace] → It fails at once, and the message
  says what to add.
- [Somebody adds an app on a branch, whose folder the config in force does not know yet, and gets the root namespace without a word] →
  Out of scope. The guide "Namespaces" says to commit the config on the base branch first.
