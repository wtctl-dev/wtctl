# Proposal

## Why

wtctl calls the scripts of a project, and leaves the rest to whoever writes them. That works only when developers and agents
know one rule: every step has to be safe to run twice. A step that breaks it fails after the first failure of another one, or
deletes data that somebody has worked with. wtctl cannot check this, so it has to teach it.

This change belongs to phase 2.

## What Changes

- `README.md` gets a section on hooks: the four hooks with what each is for, the variables, the rule with its reason, and
  examples that keep it.
- The agent skill teaches the same in short: how to write a step, which hook to use, to run each new step twice before it is committed,
  and what to do when one fails.
- The skill no longer tells the agent to migrate each new database by hand when the project has a hook for it.

The rule has two parts. The second run succeeds, and it does not destroy data that somebody has worked with. The second part
is easy to miss: a database that is rebuilt also runs the steps for the other databases of the same app.

### Out of scope

- Changes to what the hooks do.
- Scripts that wtctl brings or creates, such as by `wtctl init`.
- A page on wtctl.dev. The website has no documentation yet.
- Examples for each framework. They come with the example apps, before the first release.

### Requirements delivered

- **HK-9** and **AGT-7**.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-skill`: what the skill says about hooks, and about a new database.

## Impact

- **Code:** the text of the skill in `wtctl-skill`. The server brings installed copies up to date when it starts.
- **Documents:** `README.md`.
- **Public interface:** none. No command, flag or error code is new.

## Depends on

- `add-create-hooks`
- `add-destroy-hooks`
