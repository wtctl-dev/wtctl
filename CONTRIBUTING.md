# Contributing to wtctl

Thank you for your interest in wtctl. Ideas, bug reports and code are all
welcome.

## How to contribute

- **[Open an issue](https://github.com/wtctl-dev/wtctl/issues/new/choose)**
  for a bug, a feature request, or a request for a new adapter.
- **[Start a discussion](https://github.com/wtctl-dev/wtctl/discussions)** for
  an idea, a use case, a question, or feedback on the design.
- **[Open a pull request](#pull-requests)** for a fix or an improvement.

Everyone taking part is expected to follow the
[code of conduct](CODE_OF_CONDUCT.md).

To report a security vulnerability, do not open an issue. Follow the
[security policy](SECURITY.md).

## Pull requests

What to do first depends on the change:

- **A bug fix, documentation or a typo:** open a pull request right away.
- **A change to what wtctl does, or support for a new kind of resource:** open
  an issue first, and wait until the maintainer agrees with the idea. Then
  write an [OpenSpec](https://github.com/Fission-AI/OpenSpec) change under
  `openspec/changes/`, and open a draft pull request with it. Write the code in
  the same pull request once the maintainer has approved the change.

Before you open it:

1. Work on a branch of your fork, and keep the change small. One pull request
   does one thing.
2. Read the [Rust conventions](docs/constitution/rust.md) if you change code.
   The [README](README.md#building-from-source) says how to build and test.
3. Run these checks, because they do not run on GitHub by themselves yet:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   openspec validate --all --strict
   ```

   For a change in `website/`, also run `pnpm install` and `pnpm run check`
   there.
4. Give the pull request a title in the style of
   [Conventional Commits](https://www.conventionalcommits.org/), such as
   `fix: release the port after detach`.

You may use a coding agent. You are responsible for what it writes, so read and
test it before you ask for a review.

The maintainer reviews every pull request, and may decline one that does not
fit wtctl. Your contribution is published under the [MIT license](LICENSE) of
the project.

## How the project is run

The [constitution](docs/constitution/README.md) holds the principles wtctl is
managed by, including what contributions are accepted and how branching and
releases work.

Every change to what wtctl does is specified with
[OpenSpec](https://github.com/Fission-AI/OpenSpec) before it is implemented.
Changes in progress are under `openspec/changes/`, and `openspec/specs/`
describes how wtctl behaves today.
