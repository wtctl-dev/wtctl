# What users can rely on

## Platforms

- Linux and macOS are supported and tested.
- WSL2 is supported as Linux. Native Windows has no date yet.

## Releases

- The latest release is the supported one. A fix ships in a new release.
- While wtctl is on `0.x`, a release may change the project config format, the
  CLI or the agent-facing output. Every breaking change is called out in the
  release notes, with what to do about it.
- From 1.0, the JSON output and error codes of the agent-facing commands are a
  stable contract.

## Security

- Vulnerabilities are reported privately and fixed in a new release. See
  [SECURITY.md](../../SECURITY.md).
