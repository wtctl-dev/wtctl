# Design

## Context

Variables need nothing but the config so far, and every command reads that
again. A generated value is the first thing that is not in the config: it
exists once the server has made it. The server knows environments and nothing
in them.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Nobody has to think of a step after a change to the config.
- Another kind of generator needs no new table and no new request.
- What a program gets when it is started matches the config.
- A port that an environment has stays, unless somebody changed its generator.

**Non-Goals:**

- Guaranteeing that a port is free when the app starts. Any program can take it
  in between.

## Decisions

### 1. A generator is the value of a variable

```yaml
namespaces:
  web:
    path: apps/web
    variables:
      LOG_LEVEL: debug
      PORT: { generate: port, range: web }
```

Each variable says where its value comes from, in one place.

*Alternative:* a list of named ports, to which variables refer. Nearly every
generated value is used by one variable, so each would be written twice. A
value that is only part of others becomes a variable of its own, which the app
also sees. That does no harm.

The setting is called `range` and not `pool`, because a pool is a set of
worktrees in wtctl.

### 2. The CLI says what it wants, and the server compares

```
 CLI                                    server, in one transaction
 environment k7m2x9qd    ---------->    no such environment   -> says so
 api.PORT   port                        api.PORT  is there    -> keeps it
 web.PORT   port, web                   web.PORT  is missing  -> makes it
 web.ADMIN  port, web                   web.ADMIN was made
                                        with other options    -> replaces it
                         <----------    the values of all three
```

| Request | Holds | The server |
| --- | --- | --- |
| `make_values` | environment, the wanted values | makes what is missing, replaces what was made by another generator, and answers with all that were asked for |
| `list_values` | environment | answers with everything the environment has |

Only variables with a generator are sent. A wanted value holds the namespace,
the variable and the generator. A value is known by the first two together with
its environment, so sending the request again finds what the first one made.
That makes it safe to repeat without an attempt number, and lets two commands
run at once.

`env`, `exec` and `shell` ask the server today whether it knows the
environment. `make_values` answers that too, so it takes the place of that
request, and these commands still need one. They send it also when the config
has no generator.

The wanted values are those of all namespaces. An environment holds every
namespace, and later a variable can refer to one in another namespace.

*Alternative:* only `attach` makes values. Then `exec` would fail after each
change to the config, until somebody attaches a worktree that is attached.

Values that the config no longer asks for stay, because a variable can be taken
out for a moment. They are not given to the app.

### 3. A generator that was changed

The server stores the generator with each value, and replaces the value when the
config has another one. So after a change, it is enough to start a program again.

*Alternative:* keeping the value until somebody rotates it. Whoever forgets that
starts everything again, gets the old value, and has nothing that explains why.

What is compared is what was asked for, and not what came of it. A port that came
from the common range because `web` was full stays. A name of a range that wtctl
does not know means the common range, so correcting `wbe` to `web` is a change,
and adding `wbe` is none.

A program that is running is left alone. wtctl is gone by then, and does not know
which programs use a value.

### 4. Attaching

In a worktree that is not attached:

1. Read the config, write the draft, and ask for the environment, as before.
2. Send `make_values` for the new environment.
3. Finish the draft.

When step 2 fails, `attach` asks the server to remove the environment and
discards the draft, as it does when step 3 fails. In an attached worktree, it
reads the config that will be used from now on, sends `make_values`, and only
then records a change of the config. So when making the values fails, nothing has
changed.

The file and the database cannot change in one step. When the draft cannot be
finished in an attached worktree, values that were replaced stay replaced, and the
next command makes them again for the config that is still in force. That is rare,
because creating the draft has shown that the worktree can be written to.

### 5. The table

```sql
CREATE TABLE generated_value (
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    variable TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- The options of the generator, as JSON.
    options TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (environment, namespace, variable)
) STRICT;

CREATE UNIQUE INDEX port_is_unique ON generated_value (value) WHERE kind = 'port';
```

This is step 2 of the layout. The index makes a port that is given out twice
impossible, whatever the code does. Each value is destroyed
before its environment is removed, in the same change. There is no
`ON DELETE CASCADE`, so that the database refuses to remove an environment whose
values were passed over.

*Alternative:* a table for ports with a number in it. The next kind would need
a table of its own, or a move of the data.

### 6. Choosing a port

The server picks a random number in the range and goes up from there, starting
again at the beginning, until it finds one that no environment has and no
program uses. Without one, it does the same in the common range. If that fails
too, the whole change is undone.

It starts at a random place because the lowest free number would often be one
that was given back a moment ago. An open browser tab would then show the app of
another worktree.

| Range | Numbers |
| --- | --- |
| `web` | 20000 to 23999 |
| `database` | 24000 to 25999 |
| common | 26000 to 29999 |

They lie above the ports that tools use by default, such as 3000, 5432 and 8080,
and below 32768 and 49152, where Linux and macOS begin to choose ports for
outgoing connections. 30000 to 32767 is left out because Kubernetes uses it.

The numbers are constants. A project cannot set them, because its config is
shared by people with different machines, and the server has no config. If a
later release changes them, environments keep their ports, because only the name
of the range is compared.

`wtctl-model` holds the names of the ranges as a type, because the config, the
protocol and the registry all use them. The numbers are in `wtctl-registry`.
`wtctl-config` turns a name it does not know into the common range, and keeps a
problem for `validate`. That is how it treats settings it does not know.

### 7. Finding out whether a port is in use

The server binds a TCP socket to the port on every address, once for IPv4 and
once for IPv6, and closes it. It does not listen, so no one can connect, and the
firewall of macOS has no reason to ask the user. It does not set `SO_REUSEADDR`,
because macOS would then allow the bind beside a program that uses one address.

This was tried on Linux. With a program on `127.0.0.1`, `0.0.0.0`, `::1` or
`::`, at least one of the two binds failed each time, and for `::1` it was only
the one for IPv6. Only "address in use" counts. Any other error, such as a
machine without IPv6, says nothing about the port.

Tokio has the socket for this, and `wtctl-platform` already uses Tokio's
networking. Both calls return at once, so they can run inside the transaction.

### 8. Changes that fail for a reason of their own

`Registry::change` undoes a change when its work fails with an error of SQLite.
"No free port" must undo it as well, because some values may have been made by
then. So the error of the work becomes a type that has both.

The protocol gains the error kind `no_free_port`, and the CLI has the words.

### 9. Reading a text or a generator

The parser gives a value either as the text that is written or as settings, and
wtctl has to know beforehand which to ask for. If it asks for anything, `1.10`
becomes a number and loses its form.

`wtctl-config` already reads each file twice, the first time to find out whether
it is YAML. This first reading now also notes which settings hold settings
themselves. The second one then asks each variable for the right thing. This was
tried with the parser wtctl uses: `1.10`, `1234e567` and a number with 47 digits
all kept their text beside a generator.

An option that a generator does not have is an error in every command, although
wtctl ignores other settings it does not know. A later option can say that a
value is secret, and a wtctl that ignored it would store a password as plain
text.

### 10. Where the code goes

- `wtctl-model`: the generator and the names of the ranges.
- `wtctl-config`: the value of a variable is a text or a generator. The options of
  a generator and the first reading of a file have modules of their own.
- `wtctl-registry`: a module for generated values, in three parts:

  | Part | Decides |
  | --- | --- |
  | `generated_value` | when a value is made, kept or replaced |
  | `store` | how it is kept. Its type `Store` has all SQL for the table, and is what a handler gets in place of the transaction. |
  | `handler` | how it is made, renewed and destroyed, with one file for each kind |

  A kind implements the trait `ValueHandler`: it makes a value, renews one that
  the same kind has made, and destroys one. Destroying deletes the row, which is all
  that a port needs to be free again. A kind that holds more gives that back there
  too. A `match` on the generator finds the right kind, so one that has no handler
  does not compile.
- `src/orchestrator/`: from a config and the values of the server to the
  variables of a namespace. The design of `add-namespaces` puts this here as
  soon as a value has to be worked out.

The generator itself stays an enum. It is sent, stored and compared, so it is data.
A text in the config has no handler, because it is complete without the server.

### 11. Platforms

Everything here works the same on Linux and macOS. That binding finds every
program on macOS is not confirmed. Native Windows has the same calls, but there
a socket needs `SO_EXCLUSIVEADDRUSE` for the same answer, so the check is in
`wtctl-platform`.

### 12. Tests

- **In `wtctl-registry`:** two environments never share a port; a range that is
  full falls back to the common one, and that one full undoes the change; a
  request that is sent again gives the same values; another range gives another
  port, and the same one does not. Filling a range goes through
  the table, and not through thousands of requests.
- **In `wtctl-platform`:** a port with a listener on each kind of address is in
  use.
- **In `wtctl-config`:** the table of configs grows by generators.
- **Through the binary:** two worktrees, a port that is added later, `status`,
  and a value after the server was started again.

## Risks / Trade-offs

- [Another program takes the port while the app is not running] → The app fails
  to start. `add-rotate` gives a way to get another port.
- [Two programs under wtctl start at the same moment as the check] → A bind that
  lasts an instant can make a program that starts just then fail, but only on a
  port that no environment has.
- [A change to a generator on the base branch gives every worktree a new value]
  → That is what the change asks for. It happens at the next command in each.
- [`api` still runs on its old port, and `web` is started with the new one] → Both
  have to be started again after such a change. The documentation says so.
- [`attach --config` tries a config with another generator, and going back makes
  yet another value] → Generated values are disposable.
- [An environment whose worktree was deleted keeps its ports] → Each range holds
  thousands. `wtctl cleanup` will remove such environments.
- [`env` writes to the database] → Only the first time after a change to a
  generator. After that, the request reads.
- [A container that publishes its port in another network namespace, or a
  program on another user's account] → Binding finds it when it uses an address
  of this machine, whoever runs it.
