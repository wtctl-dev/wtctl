# Design

## Context

Running the install script again is the way to upgrade. It always downloads the archive and restarts the server, also when there is nothing new.

The server answers requests, and does nothing on its own yet. It does not read the user's settings either; only `wtctl lease` does.

Most commands are run by coding agents. The skill has them start with `wtctl status`, without `--json`. It also tells them to do what the message
of a failed command says, and to restart the server without asking. So an agent could take a bare "To upgrade, run ..." for its own task.

Asked for `https://github.com/<repository>/releases/latest`, GitHub answers with a redirect to `.../releases/tag/v2.108.0`, and to `.../releases`
when there is no release. Drafts and pre-releases do not count there. This is not the API of GitHub, so its limit for each address does not
apply.

## Goals / Non-Goals

**Goals:**

- Whoever uses wtctl, also only through agents, hears of a new version within about a day.
- Nobody upgrades without the user having said so, and a second upgrade does no harm.

**Non-Goals:**

- Hearing of it at once, or exactly once.

## Decisions

### 1. The server asks, with `curl`

A task in the server looks every hour whether a day has passed since the last answer, by the clock of the system. A timer of 24 hours would stand
still while a laptop sleeps. It starts when the server listens, so that neither the start nor a request waits for it.

    curl --disable --silent --show-error --head --max-time 10 --proto =https --output /dev/null \
      --write-out '%{redirect_url}' https://github.com/wtctl-dev/wtctl/releases/latest

`curl` is there on macOS, and whoever has used the install script has it. It finds a proxy in the variables of the server. It sends its
own version, and nothing of wtctl. `--disable` keeps it from reading `~/.curlrc`, which can add the name and password that the user has for
GitHub. Whoever has set a proxy only there gets no notice.

*Alternatives:*

- *An HTTP client in wtctl.* It would bring TLS and many packages for one request a day.
- *The command asks when it is run.* It would have to wait for the network, or start something in the background.

### 2. What was found is a file

The server writes `newest-release.json` into the state directory, by renaming, with the version and the time of the answer. The commands read it.
So nothing changes in the protocol or the layout of the database, and the file can be lost without harm.

The file is no order to anybody: a command compares the version in it with its own. After an upgrade, the notice is gone at once.

Versions are compared as three numbers. A pre-release such as `0.2.0-rc.1` counts as older than `0.2.0`.

### 3. Only three numbers are believed

What the notice says is read by agents, so a text of somebody else has no place in it. The end of the address has to be `v`, and three numbers with
dots between them. Everything else is a failure, also the answer when there is no release.

### 4. Only a release asks

`release/package.sh` sets `WTCTL_RELEASE` while it builds, and the code looks at it with `option_env!`. Without it, the server never asks, and it
deletes the file when it starts. A command of such a wtctl still shows what the server of a release has found, which concerns only people who
work on wtctl, and lets tests check the notice. For a wtctl that was built from source, the command in the notice would be the wrong one. It also means that no
test reaches the network.

### 5. The setting

`version_check` is a new key of `settings.yaml`. The server reads it each time before it asks. The commands read it too, so that the notice is
gone at once.

The setting protects privacy, so a mistake must not turn the check on again. When the file cannot be used, the server does not ask. Under
auto-start, the server does not have the variables of the shell, and could look for the file in the wrong folder. So the registration carries
`XDG_CONFIG_HOME` as well. It does not belong to the parts that have to fit, so a registration from before stays valid. Someone who sets the
variable later has to run `wtctl server auto-start on` again, and the docs say so.

### 6. The notice

It is the end of what `wtctl status` and `wtctl server status` print on standard output, after an empty line:

```
wtctl 0.2.0 is available, and this is 0.1.0.
Whether to upgrade is for the user to decide:
  curl -fsSL https://wtctl.dev/install.sh | sh
```

It is there every time, as git says each time that a branch is behind. wtctl does not have to remember whom it has told. When the program is not in
`~/.local/bin`, the last line is `curl -fsSL https://wtctl.dev/install.sh | WTCTL_INSTALL_DIR=/opt/tools sh`. Otherwise there would be two of
them afterwards.

`wtctl server status` says it also when no server runs, as the file is still there.

### 7. The skill

It gets a few lines: mention it once, at the end, after another look at `wtctl status`, and never upgrade without a yes. Each of several agents may
mention it. Keeping track of who did would mean that the one whose answer nobody reads is the only one.

The server brings the installed skills up to date when it starts, so everyone gets these lines with this version.

### 8. The install script

1. It finds out the version with the same request, unless `WTCTL_VERSION` names one, and then downloads from the address of that version. So the
   archive and the checksums are always from the same release.
2. When `wtctl --version` in the folder gives the same version, it says so and ends.
3. After the download was checked, and before the server is stopped, it takes a lock: the link `.wtctl-install.lock`, whose target is its process
   ID. `ln -s` succeeds for only one, and the lock is never there without the ID. It then looks at the version again. The lock is gone when the script ends.

Without the lock, two runs at once disturb each other. Tried with auto-start on, the first pair already left one of them with an error. From the
code, they could even leave no server: when nothing is running, `wtctl server stop` has the service manager stop the server as well, and that can
be the one that the other run is just starting.

Whoever finds the lock looks whether its process is still there. If not, it was killed, and the lock is removed. The same goes for a lock that one
process has had for two minutes: its ID then belongs to another program.

*Alternatives:* `flock`, which macOS does not have as a command. A folder with the ID in a file, which a run that is killed between the two
steps would leave without an ID.

### 9. Platforms

It is the same on Linux and macOS. Windows has `curl` too, and needs an install script of its own and another command in the notice.

### 10. Tests

- **The request:** tests in the server, with a script in place of `curl`: a version, no release, another text, a failure, and when the next
  request is due.
- **The notice:** tests through the binary that write the file themselves, for both commands, the JSON, the setting, a broken settings file and
  a version that is not newer.
- **The script:** tests in `tests/install.rs` for a version that is there already, two runs at once and a lock that was left behind.
- **By hand:** a build of `release/package.sh` with a program in place of `curl`, from the server's start to the notice. On the first release
  after `v0.1.0`, the real thing.

## Risks / Trade-offs

- [GitHub sees the address of the machine once a day] → The docs say so, and how to turn it off.
- [GitHub changes the redirect] → There is no notice, and the install script fails at once with a clear message. `WTCTL_VERSION` still works.
- [Several agents mention it until the user upgrades] → Accepted. Each does so once in a task.
- [An agent upgrades although the skill says otherwise] → The notice says so as well. An upgrade loses nothing, and the others can go on after a
  moment.
- [The notice cannot be tried with a real release before there are two] → It is tried by hand with a program in place of `curl`.
