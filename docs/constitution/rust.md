# Rust conventions

wtctl is written in Rust. These conventions exist so that every change, by a
person or a coding agent, is laid out, tested and documented the same way.

Where a rule can be checked by a tool, the tool checks it, and this document
only says that the rule exists. The lint configuration in `Cargo.toml` and
`clippy.toml` is the full list.

## Layout

wtctl is one Cargo workspace.

- **The application lives in `src`.** It is the `wtctl` binary: the CLI, the
  server, and the logic that ties everything together.
- **Separable pieces live in `crates/`.** A piece becomes a crate when it has
  a clear job of its own and does not need to know about the CLI or the
  server.

```
Cargo.toml              the workspace, and the wtctl binary package
src/
  main.rs               starts the runtime, then runs the CLI or the server
  cli/                  commands, and human and JSON output
  server/               the socket listener and unattended jobs
  orchestrator/         lifecycle operations: order, hooks, variables, cleanup
  protocol/             the private messages between the CLI and the server
tests/                  integration tests, which drive the compiled binary
crates/
  wtctl-model/
  wtctl-config/
  wtctl-platform/
  wtctl-exec/
  wtctl-adapters/
  wtctl-registry/
  wtctl-skill/
```

### The application

- `main.rs` creates the async runtime and hands over. It holds no logic.
- `cli` and `server` never use each other. What they share is in
  `orchestrator` and `protocol`.
- Printing happens only in the CLI's output code, because every command has a
  human form and a JSON form. The server writes its log through its own log
  code, on standard error.

### The crates

| Crate | Owns | May depend on |
| --- | --- | --- |
| `wtctl-model` | The project vocabulary as types, the error codes, and pure rules such as how names are built. It does no I/O and does not use the async runtime. | nothing |
| `wtctl-config` | Reading and validating the project config, and its JSON Schema, apart from the settings of each kind of resource. Reading the user's own settings. | model |
| `wtctl-platform` | Everything that differs between operating systems. | model |
| `wtctl-exec` | Running external programs. It is the only place a process is started. | model, platform |
| `wtctl-adapters` | The adapter trait and the built-in adapters. Each brings the JSON Schema for the settings of its kind. | model, exec |
| `wtctl-registry` | Durable state, the allocation of ports and IDs, and the vault: the key and the encryption of secret values. | model, platform |
| `wtctl-skill` | The skill that teaches coding agents to use wtctl: its text, the agents it can be installed for, and its files in the home folder. | nothing |

- A crate never depends on the application, and never on a crate outside its
  "may depend on" column.
- Code that is specific to an operating system goes in `wtctl-platform` and
  nowhere else.
- All built-in adapters share `wtctl-adapters`, one private module each. An
  adapter's module exposes a single type that implements the adapter trait,
  and everything else in it is private, so one adapter cannot reach into
  another.
- A crate is created by the first change that needs it. Empty crates are not
  added ahead of time.
- Adding a crate that is not in the table, or changing what one may depend
  on, means changing this document in the same pull request.

### Each crate

- It is named `wtctl-<name>` and lives in `crates/wtctl-<name>/`.
- It takes the workspace lints, with `[lints] workspace = true`.
- It takes its dependency versions from `[workspace.dependencies]` in the
  root `Cargo.toml`, where each version is written once.
- It is not published on its own.

### Modules

- A module with submodules is a folder with a `mod.rs`. A module without
  submodules is a single file.
- Everything is private unless it has to be seen. Use `pub(crate)` inside a
  crate, and `pub` only for what a crate offers to its users.

## Design

Decide on the types and the modules before writing the code. The code follows
the SOLID principles, which mean this in wtctl:

- **Single responsibility.** A module, a type or a function has one reason to
  change. Deciding what happens, storing it and carrying it out are separate. A
  file that is about to take on a second job is split first.
- **Open for extension, closed for change.** Where wtctl supports several kinds
  of a thing, such as adapters or generated values, each kind is a type of its
  own, in a file of its own, behind a trait. Adding one touches a single lookup,
  and not the code that all kinds share.
- **Substitution.** Code that uses a trait never asks which implementation it
  has, and every implementation keeps what the trait promises.
- **Small interfaces.** A trait has only the methods that its callers need. It
  is added when kinds differ in what they do. What is only sent, stored or
  compared is data, and stays an enum or a struct.
- **Dependency inversion.** Logic does not know about SQL, sockets or file
  formats. A table, a file or a message has one module that knows its form. What
  an implementation needs is handed to it, in a context struct where that can
  grow.

A type owns the whole life of what it makes: it creates it, renews it and
destroys it. No other code removes it behind the back of that type, and where the
compiler or the database can enforce this, it does.

## Writing Rust

Rust is not written like a scripting language, with strings, flags and loose
functions. The types say what is true, and the compiler checks it.

- **Types in place of strings.** A closed set of things is an enum, and an ID or
  a name with rules has a type. Text is parsed where it comes in, and everything
  after that works with the parsed type.
- **No invalid states.** Several `bool`s or `Option`s that have to agree with
  each other are one enum that holds its data. A tuple that goes further than the
  next few lines is a struct with named fields.
- **Exhaustive matches.** A `match` on an enum of wtctl names every variant and
  has no `_`, so that the compiler points at each place a new one concerns.
- **Behaviour belongs to its type.** It is a method, or a standard trait such as
  `From`, `TryFrom`, `FromStr`, `Display` or `Iterator`. A free function is for
  what belongs to no type.
- **Borrow first.** A function takes `&str`, `&Path` or `&[T]`, and takes
  ownership only of what it keeps. A `clone` that is there to please the borrow
  checker is a sign that the wrong part owns the value.
- **Static dispatch first.** Generics and `impl Trait` are the default.
  `Box<dyn Trait>` is for a kind that is known only at run time.
- **Cleanup by ownership.** A lock, a temporary file or a socket is released by
  `Drop`. Cleanup that can fail or has to wait is a method that returns an error.
- **Iterators for turning data into other data.** A loop is for work with side
  effects.

## Async

- wtctl is async, on Tokio. `main.rs` is the only place a runtime is created.
- Nothing blocks the runtime. Work that must block runs on the runtime's
  blocking threads.
- External programs are started through `wtctl-exec`, never directly.

## Errors

- A failure that can be expected is returned as an error, never raised as a
  panic. `unwrap`, `expect` and `panic!` are for tests only.
- Errors are typed. Every error that can reach the user maps to one of the
  error codes in `wtctl-model`.
- There is no `unsafe` code.

## Dependencies

- A new dependency is justified in the pull request that adds it: what it is
  for, and why wtctl should not do the job itself.

## Tests

[Engineering principles](engineering-principles.md) says when a test earns
its place. This section says where tests go and how they run.

- **Unit tests** sit at the bottom of the file they test, in a `tests` module.
- **Integration tests** live in the root `tests/` folder and drive the
  compiled `wtctl` binary, because the CLI is the only public interface.
- **JSON output** is compared against saved snapshots, because it is a
  contract.
- **`cargo test` needs nothing installed.** A test that needs a real service
  is never part of the plain run.
- **Tests that need a service are tagged.** Each service has its own test
  file and its own Cargo feature, and the file is built only when the feature
  is on:

  | Feature | Needs | Run with |
  | --- | --- | --- |
  | `test-postgres` | A Postgres server and `psql` | `scripts/test-postgres.sh`, which starts a server in Docker, or `cargo test --features test-postgres` |
  | `test-compose` | Docker with Docker Compose | `cargo test --features test-compose` |
  | `test-apps` | A Postgres server, `psql`, and the toolchain of each app: `uv` for Django, Elixir with Hex and Rebar for Phoenix, and Docker Compose with Node 22 (from 22.18) or Node 24 and newer for Express. `monorepo` needs what Django and Express need | `scripts/test-apps.sh`, which starts a server in Docker, or `cargo test --features test-apps --test apps`. The name of an app runs only that one: `scripts/test-apps.sh django`. Without Docker, `django` and `phoenix` run with `cargo test` on a server of your own. |

  Features combine, so Postgres tests can run without Compose tests and the
  other way round. A test that needs both services is built only when both
  features are on: `cargo test --features test-compose,test-postgres --test compose`.
- **Real apps are tested in one scenario.** `tests/apps.rs` runs it in two
  worktrees at once, and each folder in `tests/apps` is a small app for it. An app
  is added for what its framework does differently, and has only what the scenario
  needs. `monorepo` is no app: it has what two of the others need to share a
  repository.
- **A tagged test never skips.** If its feature is on and its service cannot
  be reached, it fails.
- A test cleans up what it creates, and does not depend on another test or on
  the order tests run in.

## Documentation

The code is the documentation. A comment is added when it tells the reader
something the code cannot, and never to fill a gap or satisfy a tool.

- A crate, and each top-level module of the application, opens with a short
  comment saying what it owns and what it must not do.
- A function or type gets a doc comment only when its name and signature do
  not say enough. Being public is not a reason on its own.
- A comment explains why, not what. It never restates the code.
- **Code does not refer to this repository's documents.** No comment points
  at the product requirements, an OpenSpec change, the constitution or a
  requirement ID. If a rule matters, the comment states the rule.
- A link to something outside the repository is welcome where the code
  depends on it, such as the bug report behind a workaround.

## Lints and formatting

- The Rust version is pinned in `rust-toolchain.toml`. It is raised in a pull
  request of its own, which also fixes whatever the new version's lints flag.
- Code is formatted with `rustfmt` and its default settings.
- An exception to a lint is written as `#[expect(..., reason = "...")]` on
  the smallest piece of code it applies to. `#[allow]` is not used.
- A lint is not switched off for the workspace without changing this
  document.

### What the tools check

| Rule | Checked by |
| --- | --- |
| No `unsafe` | compiler |
| No `unwrap`, `expect`, `panic!`, `todo!` or `dbg!` outside tests | Clippy |
| No printing outside the output code, and no exiting outside `main` | Clippy |
| No process started outside `wtctl-exec`, and no blocking sleep | Clippy |
| `mod.rs` for a module with submodules | Clippy |
| Every lint exception states its reason | Clippy |
| What a crate may depend on | the crate's own `Cargo.toml` |
| Formatting | `rustfmt` |

Everything else in this document is checked in review.
