---
title: Upgrade or uninstall
label: Upgrade, uninstall
description: Get a newer wtctl, or remove it from your machine.
group: Reference
order: 4
search:
  title: Upgrade or uninstall wtctl
  description: Upgrade wtctl to the newest version with one command, turn off the version check, or remove wtctl and its environments from your machine.
---

## See whether there is a newer version

`wtctl status` and `wtctl server status` tell you at the end of what they print:

```text
wtctl 0.2.0 is available, and this is 0.1.0.
Whether to upgrade is for the user to decide:
  curl -fsSL https://wtctl.dev/install.sh | sh
```

If there is no such message, no newer version is known. wtctl never upgrades itself.

Once a day, the server asks GitHub for the number of the newest version. It sends nothing about you, your projects or
your wtctl. GitHub sees the IP address of your machine, as with every request. A wtctl that you built from source never
asks.

### Turn this off

Write this into `~/.config/wtctl/settings.yaml`:

```yaml title="~/.config/wtctl/settings.yaml"
version_check: false
```

If you use `XDG_CONFIG_HOME`, the file [is in another folder](/docs/config-file/#your-own-settings).

## Upgrade

Run the command that installed wtctl once more:

```console
$ curl -fsSL https://wtctl.dev/install.sh | sh
```

If you have the newest version, it changes nothing. Otherwise it checks the download before it touches anything. Then it
stops a running server, replaces wtctl and starts the server again. That also brings the [skill](/docs/coding-agents/)
of your agents up to date.

Your databases and containers go on meanwhile, and your environments stay as they are. A `wtctl` command that runs at
that moment can fail. Run it again.

If wtctl is not in `~/.local/bin`, use the command from `wtctl status`. It names the right folder. If you built the
wtctl that is there from source, delete it first, because the script leaves one with the same version alone.

### Let your agent do it

A coding agent that has the skill mentions a newer version once, at the end of its task, and upgrades when you say yes.
If several agents are at work, each may mention it. Say yes to one of them. If a second one upgrades too, the script finds
the newest version there and changes nothing.

### Upgrade without the script

Download the archive for your system and the file `SHA256SUMS` into an empty folder. Both are with each
[release](https://github.com/wtctl-dev/wtctl/releases). Go to that folder, and compare the checksum:

```console
$ shasum -a 256 --ignore-missing --check SHA256SUMS
```

On Linux, you can use `sha256sum` in place of `shasum -a 256`. When it says `OK`, replace wtctl:

```console
$ tar -xzf wtctl-*.tar.gz
$ ./wtctl server stop
$ mv wtctl ~/.local/bin/wtctl
$ wtctl server start
```

On a Mac, see [below](#macos-says-that-wtctl-cannot-be-opened) if you downloaded it with a browser.

## After a restart of the machine

wtctl is still installed, but its server does not run by itself. Run this once, and it starts each time you log in:

```console
$ wtctl server auto-start on
```

It stays on when you upgrade.

## Choose a version or a folder

The script installs the newest release into `~/.local/bin`. Two variables change that:

```console
$ curl -fsSL https://wtctl.dev/install.sh | WTCTL_VERSION=v0.1.0 sh
$ curl -fsSL https://wtctl.dev/install.sh | WTCTL_INSTALL_DIR=~/tools sh
```

An older version cannot always read what a newer one has stored. The server then does not start, and its log says why.

If you move wtctl to another folder while auto-start is on, run `wtctl server auto-start on` again from there.

## macOS says that wtctl cannot be opened

This happens when you download a file of the release with a browser. Use the script, or take the mark of the browser off:

```console
$ xattr -d com.apple.quarantine wtctl
```

## Uninstall

Remove your environments first, because nothing else knows which databases and containers belong to them. This lists
those of all projects:

```console
$ wtctl server environments
```

Run `wtctl detach` in each worktree that is still there, and `wtctl cleanup` with the ID of each that is gone. Then take
wtctl off the machine:

```console
$ wtctl skill remove --all
$ wtctl server auto-start off
$ wtctl server stop
$ rm ~/.local/bin/wtctl
$ rm -r ~/.local/state/wtctl
```

The last command also deletes your secrets in the vault. If you wrote settings of your own, they are in
`~/.config/wtctl`.
