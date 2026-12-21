# Design

## Context

The table `generated_value` holds each value as text, together with the options
of its generator as JSON. `wtctl-registry` makes, replaces and deletes values
inside one transaction. The state directory is closed to other users, and holds
the database, the log and the lock of the server.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A secret is never on disk as plain text.
- The adapters and the values of developers can use the same vault without a
  change to it.
- A lost key never stops the server, and needs no command.

**Non-Goals:**

- Protection from a process of the same user. It can run `wtctl env`.

## Decisions

### 1. What the encryption is worth

It protects a copy of `wtctl.db` without the key, such as one that is attached to
a bug report. A copy of the whole state directory, as in a backup, holds the key
too. The documentation says both.

*Alternatives:*

- *The key in the Keychain or the secret service.* It would protect a backup as
  well. But such a store can be missing or locked, over SSH or when the server
  starts at login, and wtctl would need rules and errors for each case. The
  secrets are for development only, so that is not worth it.
- *The key in `~/.config`.* Many people keep that folder in a repository of
  dotfiles, and would commit the key.

### 2. The file

`vault.key` holds 32 random bytes as 64 lower-case hexadecimal digits and a
newline, so that a person can copy it.

The server reads it before it opens the database, while it holds the lock that
keeps out a second server. A new key is written to a file of another name, synced,
and renamed, so there is never half a key under the right name. The directory is
synced too. A file with a wider mode is closed to others, as the database is.

| The file | The server |
| --- | --- |
| is not there | makes a new key |
| holds a key | uses it, whether or not it fits the values |
| cannot be read, is a link that leads nowhere, or holds something else | does not start |

In the last case the key may still be somewhere, for example in a backup or in a
file that `sudo` left behind. Replacing it would destroy the chance to get it back.

### 3. A lost key needs no cleanup

A value is decrypted when somebody needs it. If that fails, it counts as missing,
and the rule for missing values makes a new one, which overwrites the old row.
Nothing is done when the server starts.

So a key that is put back still opens every value that was not overwritten. What
nobody asks for stays as bytes that nobody can read, until its environment is
removed.

*Alternative:* a fingerprint of the key in the database, and deleting everything
when it does not match. It is more code, and it destroys what a backup of the key
could still open.

### 4. The encryption

XChaCha20-Poly1305 from the crate `chacha20poly1305`. It is written in Rust,
needs no C compiler, and is fast without help from the processor. It also finds out
whether the bytes were changed, which is what decision 3 relies on.

Each value gets 24 random bytes as its nonce, which are stored before the
encrypted bytes. That many can be drawn at random without ever meeting twice, so
nothing has to count them.

*Alternatives:* AES-GCM has a nonce of 12 bytes, which is short for drawing at
random. SQLCipher encrypts the whole database, but takes the place of the SQLite
that is compiled in, and a lost key would then lose the ports and environments
too.

### 5. A module of the registry

```
 wtctl-registry
   vault              the key file, encrypting, decrypting
     ^                knows nothing of the database
     |
   generated_value    the table; stores the bytes that the vault gives
```

`Vault::load(path)` returns the vault or why it cannot be used. It has `seal`,
which gives `Sealed` bytes, and `unseal`, which gives the text, or nothing when it
cannot be decrypted. `Registry::open` takes the path of the key next to that of
the database, and opens the vault first. A key that cannot be used is one more
reason why it fails, so the server needs no code of its own for it.

The module is private. Nothing outside the crate sees the key or encrypted bytes.

*Alternative:* a crate `wtctl-vault`, which `docs/constitution/rust.md` plans. The
two share one database, and a value is made, encrypted and stored in one
transaction, so the registry would be the only user of the crate. A private module
keeps the two jobs apart as well. The plan for the crate is taken out of that
document.

### 6. The table

A step of the layout builds `generated_value` anew. `value` can then be empty,
and a new column `sealed` holds the encrypted bytes. A constraint says that a row
has exactly one of the two. In Rust, that is an enum, `Kept::Plain` or
`Kept::Sealed`, and only the module `store` knows the columns.

SQLite overwrites what is deleted with zeros (`secure_delete`). By default, it
would leave the encrypted bytes of a removed value in the file, and the key still
opens them.

The options of the generator, `secret` included, stay readable. The rule that a
changed option replaces the value then works without a change.

No plain text of a secret has ever been in the file, not even in a page that
SQLite has freed, because a text that becomes secret is replaced and not
encrypted.

### 7. What leaves the server

`make_values` sends a secret to the CLI over the socket, which only its owner can
use. `list_values`, which `status` uses, needs only the names of texts, so its
answer leaves out the value of a secret. In that answer, `value` is optional.

The type that carries a secret prints nothing of it in its `Debug` form, so that
it cannot get into a log by accident.

### 8. The option

`secret` takes `true` and `false` as YAML 1.2 writes them, also as `True` and
`TRUE`. `yes` is a text in YAML 1.2, and is refused, not taken for `false`. The
schema gains the option with an example.

A port with `secret` is an error, as it is today.

### 9. Platforms

`wtctl-platform` creates the file with its mode and replaces it by renaming, which
works the same on Linux and macOS. On native Windows, the mode would become an
access list, as for the database.

### 10. Tests

- **In the module `vault`:** a value that is sealed and opened, one that was changed,
  one of another key, two equal values, and the four states of the file: missing,
  good, half and unreadable.
- **In the rest of `wtctl-registry`:** a secret is stored without its text, is kept, is made
  again after a change of the key, and is replaced when `secret` changes.
- **In `wtctl-config`:** the table of configs grows by the option.
- **Through the binary:** a secret in `exec`, after the server is started again
  and without its key, and a server that does not start because of the file.

## Risks / Trade-offs

- [After a key is lost, data that was made with an old secret cannot be used, such
  as signed sessions] → The data of an environment is disposable. Putting the key
  back before the next command keeps it.
- [Nothing says that a value was made again] → The server writes to its log that
  it made a new key, and how many values it could not decrypt when that happens.
- [Somebody takes the vault for more than it is] → The documentation says what it
  protects, and that it is for development only.
