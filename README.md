# wtctl

wtctl (worktree control) gives every git worktree its own complete development
environment, so several coding agents or developers can work on one repository
in parallel without colliding.

> **Status: early development.** Nothing here is usable yet. The repository
> holds the project scaffold, and the first phase is being specified. This
> README describes what wtctl is being built to do.

Website: [wtctl.dev](https://wtctl.dev)

## Why

Git worktrees isolate code only. Ports, databases, env files, containers and
build caches still belong to the machine, so two worktrees of one project fight
over them. Two agents running the same test suite at the same time will write
to the same database and bind the same port.

wtctl manages everything that must differ between two environments, for any
stack.

## What it will do

- **Worktree environments.** Each worktree gets its own resources: databases,
  ports, env files, containers and cache directories. An environment can also
  be attached to a worktree another tool created, such as Claude Code or plain
  git.
- **One server per machine.** A background server keeps a registry of every
  project, worktree, environment and port, so ports and names are unique across
  projects. The CLI talks to it over a Unix socket and starts it when needed.
- **Built-in adapters.** Each kind of resource has an adapter that can create,
  clone, reset and remove it. Postgres comes first.
- **One project config.** A committed `wtctl.toml` or `wtctl.yaml` in the
  application root declares resources, environment values and hooks.
- **Hooks.** Your own scripts run before and after each lifecycle point:
  create, lease, return and destroy.
- **Pooling.** A set of worktrees is kept ready and reused, so dependencies and
  build caches stay warm.
- **Agent support.** Every command can print machine-readable output, and an
  agent skill ships with the CLI.

wtctl does not start or supervise your application. You start the app as you
would in any repository. wtctl does start backing services, such as a database,
when an environment needs its own.

## Roadmap

The order is planned and may change.

| Phase | What it delivers |
| --- | --- |
| 1. Core | Server and registry, worktrees and their environments, project config, ports and names, env files, cache copying, hooks, the CLI, the agent skill, and a Postgres adapter. |
| 2. Docker | Per-environment containers and Docker Compose projects. |
| 3. Pool | Ready worktrees, leases, reset on return, and reclaiming worktrees from crashed sessions. |
| 4. Reach | More adapters. |
| 5. Domains and secrets | Local hostnames through Caddy, local HTTPS, application secrets and encrypted storage. |

Linux and macOS are both supported from the first release. Windows support is
planned to follow soon after.

## Risks to know about

- **Hooks run automatically.** Hooks run with your permissions and no approval
  prompt. Running wtctl in an unfamiliar repository executes its scripts, and
  an agent that edits a hook can run code outside its own restrictions.
- **Secrets are not hidden from agents.** wtctl keeps secrets from being
  committed, leaking between environments, or being read by other users. It
  does not hide an environment's secrets from the agent working in that
  worktree, or from any process running as the same user.

wtctl's secrets handling is for local development only.

To report a security vulnerability, see [SECURITY.md](SECURITY.md).

## Related tools

Each of these covers part of the same problem:

- [Worktrunk](https://github.com/max-sixty/worktrunk) manages worktrees and
  runs hooks.
- [workz](https://github.com/rohansx/workz) and
  [Binky](https://github.com/andreisilva1/binky) add ports, env files and
  databases.
- [Treehouse](https://github.com/kunchenguid/treehouse) pools worktrees to keep
  caches warm.
- [Coasts](https://coasts.dev/) runs a whole Docker Compose environment per
  worktree.

wtctl combines pooled worktrees, built-in adapters and one server per machine.

## Building from source

wtctl is written in Rust and needs a recent stable toolchain.

```sh
git clone https://github.com/wtctl-dev/wtctl.git
cd wtctl
cargo build
cargo test
```

## Contributing

wtctl is open source, and
[issues](https://github.com/wtctl-dev/wtctl/issues) and
[discussions](https://github.com/wtctl-dev/wtctl/discussions) are welcome. Code
contributions and pull requests are not accepted at this time. See
[CONTRIBUTING.md](CONTRIBUTING.md).

The [constitution](docs/constitution/README.md) holds the principles the
project is run by.

## License

[MIT](LICENSE)
