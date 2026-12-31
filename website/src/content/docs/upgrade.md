---
title: Upgrade or uninstall
label: Upgrade, uninstall
description: Get a newer wtctl, or remove it from your machine.
group: Reference
order: 4
---

## Upgrade

Run the command that installed wtctl once more:

```console
$ curl -fsSL https://wtctl.dev/install.sh | sh
```

It checks the download before it touches anything. Then it stops a running server, replaces wtctl and starts the server
again. Your databases and containers go on meanwhile, and your environments stay as they are.

A `wtctl` command that runs at that moment can fail. Run it again.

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
