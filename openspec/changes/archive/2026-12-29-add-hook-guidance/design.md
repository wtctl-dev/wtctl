# Design

## Context

The skill is one file that an agent loads as a whole, so every line costs room in each session. The README is for developers, and shows only what
works today. A test checks that each command and flag that the skill names exists.

See `proposal.md` for the motivation, and `specs/` for what the skill has to say.

## Goals / Non-Goals

**Goals:**

- Whoever writes a step learns the rule before the first failure, and not from it.
- Every example can be copied and keeps the rule.

**Non-Goals:**

- A tutorial on shell scripts.

## Decisions

### 1. The rule in three places

The README has the rule with its reason and the examples, the skill has the short form, and the error of a failed step repeats that the
next `attach` starts from the first step (`add-create-hooks`). Each reader sees one of them at the right moment: a developer when setting up a project, an
agent when writing a step, and both when something has gone wrong.

### 2. The examples

| What a step does | How it stays safe |
| --- | --- |
| Migrates | The tool records what it has run |
| Seeds | It inserts only what is missing, as with `ON CONFLICT (email) DO NOTHING` |
| Restores a dump | Only into an empty database, and in one transaction |
| Creates something | It looks first, or uses a command such as `mkdir -p` |
| Deletes something | It succeeds when that is gone already, as `rm -f` does |

The example for a dump is the one that is easiest to get wrong:

```sh
#!/bin/sh
set -eu
tables=$(psql "$DATABASE_URL" -XAtc \
  "select count(*) from pg_tables where schemaname = 'public'")
if [ "$tables" = 0 ]; then
  pg_restore --single-transaction --no-owner \
    -d "$DATABASE_URL" "$HOME/.cache/shop/golden.dump"
fi
```

A dump that is restored half-way would leave tables, and the next run would take the database for filled. With one transaction, there is
all or nothing. This was tried with Postgres 17: a second run changes nothing, also when rows were added in between, and a restore that
fails half-way leaves no table, where it leaves one without the option.

`set -u` and `-X` belong to it. Without a value for `DATABASE_URL`, `psql` would connect to the default database of the shell, and the dump would go
there. And a `~/.psqlrc` with `\timing` adds a line to the count, so that the dump would never be restored.

The example for a seed names the column of the conflict. Without a unique one, that is an error, where a bare `ON CONFLICT DO NOTHING` would insert
the rows again.

Looking at the tables is better than looking at `WTCTL_NEW_RESOURCES`: it also works by hand, and for a database that has data when the
project gets its first hook.

An app can keep its tables in another schema than `public`. The README says that the condition has to fit the project.

### 3. Trying a step

`wtctl exec .wtctl/hooks/after-create/20-seed.sh`, run twice, is the test. The skill says so, because an agent has everything that it
needs for it. To try `WTCTL_NEW_RESOURCES`, the variable is set before the command.

`wtctl exec` takes the root namespace unless it is told another one, whatever the folder, and also inside a step. So the README and the skill say that
an app other than the root one needs `--namespace`. Otherwise the test would pass on the database of another app.

### 4. `--no-hooks`

An agent that is told of a flag which makes the error go away will use it. So the skill names it only together with the user.

### 5. Platforms

The examples use what the shells and tools of Linux and macOS have in common.

## Risks / Trade-offs

- [The skill gets longer] → The section holds rules and one example of a command. The scripts are in the README.
- [An example in the README stops working] → Each is run twice against a real database before this change is done. No test repeats that later.
