# Proposal

## Why

A generated text can be a key, such as the one that signs an app's sessions, and
soon the password of a database. Today the server keeps it as plain text in its
database, so everybody who gets a copy of that file can read it. The Postgres
adapter needs a place for its passwords first.

This change belongs to phase 1.

## What Changes

- `SESSION_KEY: { generate: text, secret: true }` makes a text that the server
  stores encrypted.
- The server keeps the key for this in the file `vault.key`, next to its
  database, which only its owner can read. It reads the file when it starts, and
  creates it when there is none.
- When the key is lost, the server makes a new one. A secret that was encrypted
  with the old key counts as missing, so the next command that needs it makes a
  new value.
- When the file is there but cannot be used, the server does not start. It never
  replaces a key that may still be good.
- Adding `secret: true` to a text, or taking it away, makes a new value, as every
  other change to a generator does.

### Out of scope

- The macOS Keychain, the Linux secret service, and a password for the vault. The
  key is a file.
- Values that a developer supplies. `add-vault-values` adds them.
- Hiding a secret from who may use it. `wtctl env` prints it, as it prints every
  variable.
- Secret ports. Every program on the machine can see which ports are in use.
- Changing the key with a command, or encrypting again with another one.
- Encrypting the rest of the database, such as paths and ports.

### Requirements delivered

- **VLT-1**, in part: generated values that the config marks as secret. The
  credentials of resources come with the adapters.
- **VLT-3** and **VLT-4** for these values.
- **GEN-5**, the rest of it: marking a value as secret.

This change also edits VLT-4 in `docs/prd.md`, which named the Keychain and the
secret service, and takes "Vault encryption" out of the roadmap in `README.md`,
because it is part of phase 1.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `vault`: how secret values are kept: the key, the encryption, and what happens
  when the key is lost.

### Modified Capabilities

- `generators`: a secret value is made again when it cannot be decrypted.
- `project-config`: the generator `text` gains the option `secret`.

## Impact

- **Code:** `wtctl-registry` gains a module, `vault`, that holds the key and
  encrypts. `wtctl-model` and `wtctl-config` gain the option.
- **Documents:** `docs/constitution/rust.md` no longer plans a crate
  `wtctl-vault`, and says that `wtctl-registry` owns the vault.
- **Dependencies:** `chacha20poly1305`, for the encryption. `getrandom` is
  already used.
- **Database:** one step, which gives a value a place for its encrypted form.
- **Public interface:** the option `secret` and the file `vault.key` join the
  contract.

## Depends on

None.
