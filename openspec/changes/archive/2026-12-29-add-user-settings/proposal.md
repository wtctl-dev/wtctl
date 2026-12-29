# Proposal

## Why

Some choices belong to the machine and not to a project, such as how many worktrees fit on its disk. The project config is
committed and the same for everybody, so it is the wrong place for them. wtctl has no other place yet.

This change belongs to phase 4. It brings the user's own settings with the first of them, the maximum size of the pool.

## What Changes

```yaml
# ~/.config/wtctl/settings.yaml
pool:
  max_size: 5
```

- wtctl reads the user's settings from `settings.yaml`, in `$XDG_CONFIG_HOME/wtctl` or `~/.config/wtctl`. Without the file,
  every setting has its default.
- With `pool.max_size`, `wtctl lease` creates no further worktree when the pool of the repository has that many. It fails, and
  says how many are leased and how many hold unfinished work. Without the setting, there is no maximum, as today.
- The agent skill says that an agent stops at a full pool and asks the user, and does not get around it.

### Out of scope

- A command that shows or changes the settings. The file is written by hand.
- A JSON Schema for the file.
- A setting for one project alone, and one maximum for all pools of the machine.
- Removing worktrees when the pool is larger than the maximum.
- `settings.toml`. TOML for the project config is not built either.

### Requirements delivered

- **CFG-10**, for the maximum size of the pool.
- **POOL-3**, the rest of it.

This change also corrects `docs/prd.md`: CFG-10 names the file.

### Open questions settled

None.

## Capabilities

### New Capabilities

- `user-settings`: where the user's own settings are, and what happens when they cannot be used.

### Modified Capabilities

- `leasing`: a pool that is full, and when one `lease` waits for another.
- `agent-skill`: what an agent does when the pool is full.

## Impact

- **Code:** the path in `wtctl-platform`, reading and checking the file in `wtctl-config`, and `lease`.
- **Conventions:** `docs/constitution/rust.md` says that `wtctl-config` also owns the user's settings.
- **Public interface:** the file, and the error codes `settings_invalid` and `pool_full`.
- **Dependencies:** none are new.

## Depends on

None
