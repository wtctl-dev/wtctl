# Product principles

Every design and every change must keep these.

## Safe by default

- wtctl only modifies or removes resources it created, and it records every
  one. There are two exceptions. An env file that the config names is replaced,
  whoever wrote it. And `wtctl init` adds a marked block to the instruction
  files of coding agents, and changes nothing else in them.
- After a crash, the recorded state is enough to find and remove what was left
  behind.
- Commands are safe to re-run. A repeated command either completes the work or
  does nothing.
- A destructive operation needs a confirmation or an explicit flag. The one
  exception is `wtctl attach`, which removes a resource that the config no
  longer has, and creates one whose settings changed from scratch. It says so.
- wtctl never deletes a worktree it did not create.

## Easy to install and run

- wtctl ships as a single binary with no runtime to install.
- Linux and macOS are supported from the first release, and WSL2 is supported
  as Linux. Native Windows has no date yet, and no design may rule it out.

## For any stack

- The core stays generic. Adding support for a new kind of resource means
  adding an adapter, not changing the core.

## Built for agents as well as people

- Every command can print machine-readable output.
- The JSON output and error codes of the agent-facing commands are a contract.
  They are declared stable at 1.0.

## Honest about risk

- The documentation states plainly what wtctl does not protect against,
  including that hooks run automatically and that an environment's secrets are
  visible to the agent working in it.
