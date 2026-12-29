# wtctl

wtctl (worktree control) gives every git worktree its own development
environment, so several coding agents or developers can work on one repository
in parallel without colliding. It is a single Rust binary that runs as either
the CLI or a per-user server.

wtctl supports Linux and macOS, and WSL2 as Linux. Native Windows has no date
yet. Keep platform-specific code isolated, so it can be added without
reworking the core.

`website/` holds the Astro site for wtctl.dev. It uses pnpm, and is separate
from the Rust workspace.

The code is the documentation: read it to learn how wtctl works. This file
holds only what the code cannot tell you. Keep it short, and do not record
design decisions here.

## Workflow

- `docs/constitution/` holds the principles the project is run by:
  contributions, branching and releases. Follow it.
- `docs/constitution/rust.md` holds the Rust conventions: where code goes, how
  it is designed along the SOLID principles, how Rust is written, how tests are
  organised and tagged, and when to write a comment. Read it before writing
  Rust, and do not invent a layout or convention of your own. Before calling
  work done, check it against "Design" and "Writing Rust" there.
- **Never commit, push or open a pull request until the maintainer tells you
  to.** When the work is done, leave it uncommitted, say it is ready, and
  stop, so that the maintainer can review it first. Being told to do one of
  these is not permission for the next, and permission for one piece of work
  does not carry over to another.
- Never push to `main`, and never merge a pull request. Every change goes on a
  short-lived branch, and reaches `main` through a pull request that the
  maintainer reviews and merges.
- Title pull requests with Conventional Commits, such as
  `feat: add port allocation`.
- A change to what wtctl does follows OpenSpec, in one pull request. Write
  the change under `openspec/changes/` (proposal, spec changes, design,
  tasks), then stop. Do not write any code until the maintainer approves it.
  Approval is also the instruction to commit the change, on its own, and
  nothing more. Then implement it on the same branch, and stop again with the
  work uncommitted. Archive the change only once the maintainer has reviewed
  the implementation.
- If the work shows the change must differ from what was approved, correct
  its artifacts in a later commit. Never rewrite the approved commit.
- Keep OpenSpec changes small. When a discussion needs more than one, agree
  the list and what each depends on with the maintainer first, then create
  each as its own change. Never write one big change. A pull request may hold
  more than one change.
- A change that does not alter behaviour, such as documentation, CI, a
  dependency bump or a refactor, is one pull request with no OpenSpec change.
- `docs/prd.md` holds the product requirements: who wtctl is for, what it must
  do, and the roadmap. Every OpenSpec proposal cites the requirement IDs it
  delivers.
- `openspec/specs/` describes agreed behaviour, and `openspec/config.yaml`
  holds the constraints every change must respect.

## Checks

CI is manual-only for now, so run these before calling a change done:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
openspec validate --all --strict
```

After a change to `website/`, or to a command or setting that its docs describe, also
run these there. The check builds the site, and needs the `wtctl` of `cargo build`:

```sh
pnpm install
pnpm run check
```

## Tests

Too many tests do not make a product good. Before writing a test, decide
whether it makes wtctl more correct, or easier to understand and maintain. Add
it only if it does.

- Test behaviour that can break in ways that matter.
- Do not test trivial code, such as a pure function that adds two values, and
  do not add several tests that exercise the same path.
- Never write a test only to raise coverage.
