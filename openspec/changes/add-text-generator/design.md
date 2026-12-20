# Design

## Context

`add-ports` adds generators with one kind. The table of the server and its
requests hold the kind of a value, and nothing in them is made for ports alone.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- A text that works wherever it is put: in a domain name, the name of a database
  or a container, a URL or a shell.

**Non-Goals:**

- Protecting the text. That is the job of the vault.

## Decisions

### 1. The characters

Lower-case letters and digits work in each of those places. Domain names and some
file systems ignore case, so capitals could make two texts the same. Each
character is worth a little more than 5 bits, so the 32 characters of the default
have about 165 bits, which is enough for a key.

The text can start with a digit, or hold nothing else. Where that matters, a
variable can put a letter before it, as in `s${SUBDOMAIN}`.

Some frameworks want a key of a certain length or in Base64. `length` covers the
first. The second needs another option, which comes with the first app that has to
have it.

*Alternative:* the characters as an option. Everybody would have to think about
something for which one answer is nearly always right.

### 2. The environment ID is often enough

`shop-${environment.id}`, from `add-references`, is unique as well and needs no
generator. The documentation names it first for names, and the generator for a
text that nobody should guess, or that should change when it is rotated.

### 3. Making it

The server makes the text in the transaction that stores it, from the random
bytes of the system. A byte from 252 up is thrown away, because 256 is not a
multiple of 36 and some characters would come up more often.

Two equal texts are possible and not prevented. With the default length this does
not happen. With a `length` of 1 it does, and whoever writes that has chosen it.

### 4. A changed length

The rule of `add-ports` covers it: another length is another generator, and the
value is replaced. What counts is the length that is meant, so writing
`length: 32` where there was none changes nothing.

The price is that data made with an old key can become unreadable after somebody
changes the length. The data of an environment is disposable.

### 5. Plain text

The database is a file that only its owner can read. Whoever can read it can also
run `wtctl env`. So a text for development is as safe there as in an env file,
which is where such keys are today. A value that must not be kept like this waits
for the vault. `secret: true` is an error until then, and is not ignored.

The server does not write values to its log.

### 6. Platforms

Nothing here differs between systems.

### 7. Tests

- **In `wtctl-registry`:** the characters and the length of a text, and a value
  that is replaced when its kind or its length changes.
- **In `wtctl-config`:** the table of configs grows by lengths and by options of
  another kind.
- **Through the binary:** one text in two worktrees.

## Risks / Trade-offs

- [Somebody takes the text for a password of something that matters] → The
  documentation says that wtctl is for development only and that the value is not
  encrypted.
