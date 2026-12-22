# Design

## Context

`wtctl-skill`, from `add-agent-skill`, knows the text, the folders of the agents, and what is in each.
See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Nobody has to know that the skill needs refreshing.

**Non-Goals:**

- Telling an agent that is already running about the new text.

## Decisions

### 1. The server does it, when it starts

A request from another version is refused, so every upgrade leads to a new server. That is the one
moment that every way of upgrading has in common, also when the system starts the server at login.

The server never creates resources, and this is no exception: it changes a file that a person had
wtctl install, and never adds one.

*Alternative:* `wtctl attach` compares the texts. It would be asked far more often than there is an
answer, and in a new session the agent has loaded the old text before it runs `attach`.

*Alternative:* `wtctl server start` and `restart` do it. A server that the system starts at login
would leave the skill as it is.

*Alternative:* a command that people run after an upgrade, as `openspec update`. It is easy to forget,
and nothing says so.

### 2. The text decides, not the version

The server compares the file with its own text. No version is written into the skill, so a release
that does not change the text changes no file. After going back to an older wtctl, the skill goes back
too, which is right, because it has to match the installed one.

### 3. Before the first answer

The socket is there first, so that a caller waits and does not conclude that no server is running.
Then the server opens its database and refreshes the skills, and only then does it answer. When `wtctl
server restart` returns, the skill is new. It takes four small files at most, on a blocking thread.

### 4. Failures are only logged

A read-only home folder is no reason to leave every worktree without a server. A home folder that is
not known is logged in the same way.

### 5. Together with a command

`wtctl skill install` can run at the same moment. Both write the same text, and each file is replaced
as a whole, so the result is the same. This needs no lock.

### 6. Platforms

There is nothing here that differs between Linux, macOS and Windows. A server that launchd or systemd
starts has `HOME`.

## Risks / Trade-offs

- [The server changes files in the home folder without being asked at that moment] → Only files with
  the mark of wtctl, which a person had it install. The file itself says that it is replaced.
- [Somebody has edited the skill and loses it] → The file says how to keep a version of one's own.
