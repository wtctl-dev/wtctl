# Design

## Context

The orchestrator does everything around a resource. An adapter says what it needs, and creates, renews
and removes one thing. It gets settings, and later its record and the values that the record names. It
may start programs only through `wtctl-exec`, whose functions give a program no input so far.

The behaviour below was tried with Postgres 17: what `psql` says about a socket, dropping a database
with a connection, dropping a role that owns another database, and what ends up in the log of the
server.

## Goals / Non-Goals

**Goals:**

- `psql` finds the server exactly as it does for the developer.
- Each operation can be repeated, from any point at which it was cut short.

**Non-Goals:**

- Working without `psql`, such as with a client library. Only this module would change for that.

## Decisions

### 1. Running psql

```
psql -X -w -q -At -v ON_ERROR_STOP=1 -d postgres [-h host] [-p port] [-U user]
```

- `-X` leaves out the `.psqlrc` of the developer, whose settings could change the output. `-w` never asks
  for a password.
- `-q` leaves out the name of each statement that was run.
- The statements go in on standard input. A password in them is then not in the list of processes.
- The password of the user goes in as `PGPASSWORD`, in the environment of that one process.
- `PGCONNECT_TIMEOUT` is set to 10 seconds unless the shell has it, so that a wrong host does not hang.
- It connects to the database `postgres`. Without a name, `psql` takes that of the user, which often
  does not exist.

For `psql`, an address counts more than a host, whether it is in `PGHOSTADDR` or in a service. So whenever
wtctl gives a host, it also gives an empty `hostaddr`, which leaves both out. The password of a service
counts more than `PGPASSWORD`, so `PGSERVICE` is taken away when the host, the port, the user and the
password are all known.

`-h`, `-p` and `-U` are given only for what the settings or the record have. The rest is up to `psql`:
its variables, its service file and its password file.

`wtctl-exec` gains a function that runs a program with input and returns its output.

### 2. What the record holds

`plan` asks `psql` where it is. Its variables `HOST`, `PORT` and `USER` hold what it used, and for a
socket, `HOST` is the folder of the socket. The record has these three, the name, and whether there was a
password in the settings. From then on, all three are given to `psql`.

With `PGHOSTADDR` in the shell and no `host` in the settings, the address becomes the host. `psql` goes there,
and `HOST` would hold only the name that belongs to it, which can lead to another server.

The password that `psql` found by itself, in `PGPASSWORD` or in a file, is not recorded, because wtctl
cannot see which one was used. `cleanup` in a shell without it then fails to connect, and warns. Whoever
wants to avoid this stores the password in the vault and refers to it.

### 3. The steps

`check`, for each resource:

1. Is there a `psql`?
2. Does it connect?
3. Is the version 13 or newer, and the user a superuser?

When `server` refers to an output of another resource, only the first step is done.

`create`:

1. If there is no role, create it. If there is, set its password and rights.
2. If there is no database, create it, with the role as its owner. It is a copy of `template0`, which is always
   empty. `template1` can have tables in it, and cannot be copied while somebody is connected to it.
3. Connect as the role, with the address from the outputs.

`renew` does the first and the third step. `remove`:

1. `DROP DATABASE IF EXISTS ... WITH (FORCE)`, which ends the connections of others.
2. Read which databases the role still owns. If there are some, name them, and leave the role.
3. Otherwise drop the role. If the server refuses, because the role has something in another database, it
   is left too, with the words of the server.

`WITH (FORCE)` is why the version has to be 13. Every version that the Postgres project still supports
has it.

*Alternative:* deleting everything that the role owns. A developer can have made it by hand, and wtctl
removes only what it created.

### 4. Superuser

Creating databases needs less, but many extensions can be installed only by a superuser, and a framework
that runs its migrations in a new database has to install them. Only a superuser can make another one, so
`check` looks at the user.

The price is that an app can reach the databases of other worktrees. It does so only when somebody writes
that, because its variables name only its own. `README.md` says it plainly.

*Alternative:* a role that may only create databases. Then the first project with PostGIS fails in its
migrations, with an error that nobody expects.

### 5. Names

The core gives the name, and the role and the database both have it. It can hold hyphens, so it is always
quoted in statements. In a URL, a hyphen needs nothing.

### 6. What the app gets

For a socket, `HOST` is `localhost`. Some drivers cannot use a socket, and many servers let a user in there
only by the name on the machine, which the role does not have. The third step of `create` finds out whether
the address works, so a server without a port on `localhost` is an error of `attach` and not a riddle in
the app.

An IPv6 address is in brackets in the URL. The user and the password hold only letters, digits, hyphens and
underscores, so nothing has to be escaped. The scheme is `postgresql`, which every library accepts that we
know of. `postgres` is refused by some.

The password is a generated text of 32 characters, and secret.

### 7. The log of the server

A server writes a statement that failed to its log, and some write every statement. With a password in it,
this would leave the password there. So each run that sets one first turns off `log_statement`,
`log_min_error_statement`, `log_min_duration_statement` and the two settings that log a sample of the
statements, for its own session, which a superuser may do.

What `psql` says on standard error becomes the reason in the message. It repeats a statement only for a
mistake in its syntax, and the adapter takes the password out of the text all the same.

### 8. The settings

`server` is a map with four texts. All are optional, and so is `server`. `port` has to be a number from 1 to
65535 once it is filled in. The JSON Schema for this is in the folder of the adapter, with examples for no
server, a port, and a password from the vault.

### 9. Platforms

`psql` behaves the same on Linux and macOS. Homebrew does not put it on the `PATH` for every way to install
it, so the message for a missing `psql` says that it has to be there. On Windows there are no sockets by
default, and nothing else would change.

### 10. Tests

- **In the plain run:** the settings, the schema, the outputs with a socket, an IPv6 address and a name, the
  statements for a name with a hyphen, and through the binary, a missing `psql`.
- **With `test-postgres`:** one test for each scenario that needs a server. They check what wtctl does
  through `psql`, and not how `psql` connects. The server is the one that `psql` reaches, and the tests need
  a superuser there. They know nothing of Docker.
- The whole way is tested once: `attach` in two worktrees, a table in one, `rotate`, a changed setting, and
  `detach`.
- A user with few rights is a role that the test creates. A server that cannot be reached is a port where
  nothing listens.

`scripts/test-postgres.sh` gives the tests a server, so that only Docker and `psql` have to be installed. It
starts a `postgres:17` container with a name of its own, on a free port of `127.0.0.1` and without a lasting
volume. It waits for the server, sets `PGHOST`, `PGPORT`, `PGUSER` and `PGPASSWORD`, runs the tests, and
removes the container, also when they fail. Whoever has a server runs the tests without the script.

One test connects through a socket, for a server that `psql` reaches and the app does not. The script shares
the folder of the container's socket and names it in `WTCTL_TEST_POSTGRES_SOCKET`. The test gives this folder
to `psql` as its host, with port 5432, where the container does not listen on `localhost`. Whoever runs the
tests without the script sets the variable too. Docker on macOS cannot share a socket like this, so the test
needs another way there.

A test removes its databases and roles, also when it fails.

## Risks / Trade-offs

- [An app can delete the databases of other worktrees] → The documentation says so. Its variables lead only
  to its own.
- [`WITH (FORCE)` cuts off a running app] → The environment is being removed, and the command has asked.
- [A role that stays keeps its rights and its password] → The warning names it, so that it can be deleted by
  hand.
- [Connection poolers such as PgBouncer] → The settings of a session and `DROP DATABASE` may not work through
  one. The developer names the server itself.
