# Design

## Context

`cli/init.rs` looks for a config, finds the base branch, and then lets `wtctl-config` create the file. That is its last step, and a file that
cannot be written whole is removed again. The orchestrator has the type `Hook` with the name of each folder. Only steps count in such a folder, and
`README.md` is none.

See `proposal.md` for the motivation, and `specs/` for the behaviour.

## Goals / Non-Goals

**Goals:**

- Whoever opens the folder learns enough to write a first step.
- A failure never leaves a project that `init` takes for finished.

**Non-Goals:**

- Repairing or updating the files later. They belong to the project once they are there.

## Decisions

### 1. A `README.md` in each folder

Git keeps no empty folder, so without a file neither a teammate nor another worktree would get them. A `README.md` is shown where people look at
the folder, and can say what the hook is for.

*Alternative:* `.gitkeep`. It keeps the folder and explains nothing.

*Alternative:* a step as an example, such as `10-example.sh`. It would run at the first `attach`, or would have to be made not executable, which is a
mistake that `attach` refuses.

The text is short, so that it does not go out of date. For `after-create`:

```md
# after-create

`wtctl attach` and `wtctl lease` run the steps in this folder when a new environment is ready, and again when a resource was created or
rebuilt. This is the place to migrate and seed a database.

A step is a file whose name starts with two digits and a hyphen, such as `10-migrate.sh`, and it has to be executable. The steps run in the
order of their names, with the variables that `wtctl exec` gives a program. A name that starts with a digit in any other way is a mistake.
wtctl ignores other files, such as this one.

Each step has to be safe to run twice. When one fails, the next `wtctl attach` starts again from the first.

`wtctl validate` lists the steps and finds mistakes.
```

Only the first paragraph differs from hook to hook.

### 2. One folder for each hook that there is

`init` goes through `Hook::ALL`, and the paragraph comes from a `match` on `Hook`. So `add-destroy-hooks` gets the folders of its two hooks when it adds
them, and the compiler asks for their text. The two changes can come in either order. An `init` from before a hook never creates its folder,
because an unknown hook with a step in it is a mistake.

### 3. The folders come before the config

The config is what tells `init` that a project is set up. If it came first and a folder then failed, the next `init` would find the config and
create nothing. So the config stays the last thing to be written. Folders that are left behind by a failure do no harm, and the next `init` goes on
with them.

The checks, such as whether the base branch exists, still come before anything is created.

### 4. The error code

A folder that cannot be created fails with `config_write_failed`, and the message names the path. The cause and the remedy are those of a
config that cannot be written.

*Alternative:* a warning. `init` would then report success, and no later run would create the folders.

### 5. Where the code goes

Creating the folders goes in a file of its own beside the search for hooks, because finding steps and writing files are two jobs. The module `hooks`
becomes a folder for that. A file is created only when there is none, and removed again when it cannot be written whole, as for the config.

`.wtctl`, `hooks` and the folder of a hook are refused when they are links, as wtctl does for `.wtctl` elsewhere. A repository can come from
anybody, and wtctl must not write outside it.

### 6. Platforms

Creating folders and files is the same on Linux, macOS and native Windows. The files are not executable, and nothing here needs a facility of Unix.

## Risks / Trade-offs

- [A project has no use for hooks] → Two folders with a short text are there for nothing. They can be deleted, and wtctl works without them.
- [`.gitignore` holds `.wtctl/`] → The folders are not committed, and `init` does not say so. `wtctl validate` reports it as soon as there is a step.
- [The text and the behaviour drift apart] → It says only what the spec of the hooks fixes, and leaves the rest to `README.md` of wtctl and the skill.
