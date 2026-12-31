# copying Specification

## Purpose

The files and folders that git does not track and that a worktree still needs, such as local
settings and caches: how `wtctl attach` finds them in the main checkout, copies them, and
reports on it.

## Requirements

### Requirement: What is copied
`wtctl attach` SHALL copy a file from the main checkout to the same place in the worktree when
the `copy` of any namespace of the config in force selects it and git ignores it in the main
checkout. It SHALL NOT copy a file that git tracks or does not ignore. A pattern that selects
nothing SHALL cause no warning, unless it leads into another repository.

#### Scenario: A local file and a cache
- **WHEN** the root namespace has `copy: [.env, node_modules/]`, git ignores both, the main
  checkout has both, and `wtctl attach` is run in a linked worktree
- **THEN** the worktree has `.env` and `node_modules` with the same content

#### Scenario: A file that git does not ignore
- **WHEN** `copy` selects `notes.txt`, which git neither tracks nor ignores, and `wtctl attach`
  is run
- **THEN** the worktree has no `notes.txt`

#### Scenario: The main checkout does not have it
- **WHEN** `copy` selects `node_modules/`, the main checkout has none, and `wtctl attach` is run
- **THEN** the command succeeds, and prints nothing about it

#### Scenario: Two namespaces select the same file
- **WHEN** the root namespace and `web` both select `apps/web/.env`, and `wtctl attach --json` is
  run
- **THEN** `data.copies` holds the file once

### Requirement: Inside a folder that git ignores
A pattern that looks for a single name at every depth, such as `dist/` or `apps/**/dist/`, SHALL
select nothing inside a folder that git ignores as a whole. A pattern that names more than that, such
as `node_modules/pkg/dist/` or `**/node_modules/.cache/`, SHALL also select there. A pattern for the
content of such a name, such as `**/dist/**` or `**/dist/*`, SHALL select inside an ignored folder
only when that folder is the one it names.

#### Scenario: A package that was built
- **WHEN** git ignores `dist/` and `node_modules/`, the main checkout has `dist` and
  `node_modules/pkg/dist`, `copy` holds only `dist/`, and `wtctl attach` is run
- **THEN** the worktree has `dist`, and no `node_modules`

#### Scenario: The content of a folder at every depth
- **WHEN** git ignores `dist/` and `node_modules/`, the main checkout has `dist/app.js` and
  `node_modules/pkg/dist/a.js`, `copy` holds only `**/dist/**`, and `wtctl attach` is run
- **THEN** the worktree has `dist/app.js`, and no `node_modules`

#### Scenario: A file in an ignored folder
- **WHEN** git ignores `.claude/`, `copy` holds `.claude/settings.local.json`, and `wtctl attach` is
  run
- **THEN** the worktree has `.claude/settings.local.json`, and nothing else of `.claude`

### Requirement: Inside another repository
A pattern SHALL select nothing inside a folder that is a repository of its own, such as a dependency
that was cloned with git. When a pattern spells out the path of such a folder and goes on below it,
`attach` SHALL warn, and SHALL name the pattern and the folder. A folder that is only matched by a
wildcard SHALL cause no warning.

#### Scenario: A build folder in a clone
- **WHEN** git ignores `deps/`, `deps/plug` is a clone with a `.git` folder, `copy` holds
  `deps/plug/build/`, and `wtctl attach` is run
- **THEN** the command succeeds, and the worktree has no `deps`
- **AND** a warning names `deps/plug/build/` and `deps/plug`

### Requirement: Each namespace selects on its own
A pattern that starts with `!` SHALL only take back what earlier patterns of the same `copy`
have selected.

#### Scenario: An exception in another namespace
- **WHEN** the root namespace has `copy: [.env]`, `web` in `apps/web` has `copy: ["!.env"]`, and
  `wtctl attach` is run
- **THEN** the worktree has `apps/web/.env`

### Requirement: What the worktree has is kept
Copying SHALL NOT change, replace or remove anything that is in the worktree. A folder that a
pattern selects as a whole, and that git ignores as a whole, SHALL be one item: when the worktree
has it, the pattern SHALL copy nothing into it. This SHALL also hold for a folder that git ignores as
a whole and that is inside a selected folder. A folder whose own `.gitignore` makes git ignore
everything in it counts as ignored as a whole. Any other selected file SHALL be an item of its own.

#### Scenario: A file that was changed
- **WHEN** the worktree has a `.env` that differs from that of the main checkout, `copy` selects
  it, and `wtctl attach` is run
- **THEN** the `.env` of the worktree is as before

#### Scenario: A folder with other content
- **WHEN** the worktree has a `node_modules` with one package, that of the main checkout has two,
  `copy` holds `node_modules/`, and `wtctl attach` is run
- **THEN** the `node_modules` of the worktree still has one package

#### Scenario: A cache that ignores itself
- **WHEN** `.ruff_cache` holds a `.gitignore` with `*`, the worktree has a `.ruff_cache` with other
  content, `copy` holds `.ruff_cache/`, and `wtctl attach` is run
- **THEN** the `.ruff_cache` of the worktree is as before

#### Scenario: A folder that git tracks in part
- **WHEN** git tracks `config/app.json` and ignores `config/secret.json`, `copy` holds `config/`,
  and `wtctl attach` is run
- **THEN** the worktree has `config/secret.json`

#### Scenario: Attach is run again
- **WHEN** `node_modules` was deleted in an attached worktree, `copy` selects it, and
  `wtctl attach` is run
- **THEN** the worktree has it again

### Requirement: No unfinished copy
An item SHALL appear in its place only once it is complete. What an interrupted `attach` leaves
behind SHALL be inside `.wtctl`, and the next `attach` SHALL remove it.

#### Scenario: Attach is interrupted
- **WHEN** `wtctl attach` is killed while it copies `node_modules`
- **THEN** the worktree has no `node_modules`
- **AND** the next `wtctl attach` copies all of it

### Requirement: Cloning
Where the filesystem can share the data of a file between two copies, `attach` SHALL clone the
file. Where it cannot, or the worktree is on another filesystem, `attach` SHALL copy it in full.

#### Scenario: A filesystem that cannot clone
- **WHEN** the worktree is on ext4, and `wtctl attach` is run
- **THEN** the selected items are copied in full
- **AND** the output calls them copied, and not cloned

#### Scenario: A copy is changed
- **WHEN** a cloned file is changed in the worktree
- **THEN** the file in the main checkout is as before

### Requirement: A faithful copy
A copy SHALL keep the permissions and the modification time of each file and folder. A symbolic
link SHALL be copied as a link that leads to the same path. A socket, a pipe or a device SHALL be
left out. A file that disappears from the main checkout while its folder is copied SHALL be left
out, without a warning.

#### Scenario: A build tool compares times
- **WHEN** `target` was copied
- **THEN** each file in it has the modification time that it has in the main checkout

#### Scenario: A link in a folder
- **WHEN** `node_modules/.bin/tsc` is a link to `../typescript/bin/tsc`, and `node_modules` was
  copied
- **THEN** it is a link to `../typescript/bin/tsc` in the worktree too

### Requirement: What is never copied
`attach` SHALL NOT copy the `.wtctl` folder of the main checkout, nor another worktree that is
inside it, whichever pattern selects them, also when the repository of that worktree is gone. A
repository of its own that is inside a selected folder,
such as a dependency that was cloned with git, SHALL be copied with the folder and with its
submodules.

#### Scenario: Worktrees in the main checkout
- **WHEN** git ignores `.claude/`, which holds `settings.local.json` and the worktree
  `worktrees/a`, `copy` holds `.claude/`, and `wtctl attach` is run in another worktree
- **THEN** the worktree has `.claude/settings.local.json`
- **AND** it has nothing of `.claude/worktrees/a`

#### Scenario: A worktree that has lost its repository
- **WHEN** the `.git` file of `.claude/worktrees/a` names a path that is gone, `copy` holds
  `.claude/worktrees/*/.env`, and `wtctl attach` is run in another worktree
- **THEN** the worktree has nothing of `.claude/worktrees/a`

#### Scenario: A dependency from git
- **WHEN** `deps/plug` is a clone with a `.git` folder, `copy` holds `deps/`, and `wtctl attach` is
  run
- **THEN** the worktree has `deps/plug` with its `.git` folder

### Requirement: Nothing outside the worktree is written
When a folder on the way to an item is a symbolic link or a file in the worktree, `attach` SHALL
NOT copy the item, and SHALL warn about it. It SHALL create a folder that is missing, and SHALL NOT
let other users do more in it than in that of the main checkout.

#### Scenario: A link on the way
- **WHEN** `config` is a link to a folder outside the worktree, `copy` selects
  `config/secret.json`, and `wtctl attach` is run
- **THEN** the command succeeds with a warning that names `config/secret.json`
- **AND** nothing is created in the other folder

### Requirement: The main checkout
In the main checkout, `attach` SHALL copy nothing. Where the repository has no main checkout,
such as with a bare repository, `attach` SHALL copy nothing, and SHALL warn once if any namespace
has a pattern or there is a `.worktreeinclude`.

#### Scenario: Attach in the main checkout
- **WHEN** `copy` selects `.env`, and `wtctl attach --json` is run in the main checkout
- **THEN** `data.copies` and `data.warnings` are empty

#### Scenario: A bare repository
- **WHEN** `copy` selects `.env`, and `wtctl attach` is run in a worktree of a bare repository
- **THEN** the command succeeds with a warning that says that there is no main checkout to copy
  from

### Requirement: Something that cannot be copied
When an item cannot be copied, `attach` SHALL leave nothing of it in its place, SHALL warn with its
path and the reason, and SHALL go on with the others. When it cannot be told what to copy, `attach`
SHALL warn about that. In both cases it SHALL succeed.

#### Scenario: The disk is full
- **WHEN** there is no space left for `target`, `copy` selects `target/` and `.env`, and
  `wtctl attach` is run
- **THEN** the worktree is attached, and has no `target`
- **AND** a warning names `target` and the reason
- **AND** the space that was taken for `target` is free again

### Requirement: Copying comes before the resources
`attach` SHALL copy after it has checked the resources, and before it creates, renews or removes one.
When a check fails, it SHALL copy nothing. When it fails after that, what was copied SHALL stay, unless
`lease` gives the worktree back to the pool, and the warnings about copying SHALL be shown.

#### Scenario: A check fails
- **WHEN** a resource needs a program that is missing, `copy` selects `.env`, and `wtctl attach` is run
- **THEN** the command fails, and the worktree has no `.env`

#### Scenario: A resource cannot be created
- **WHEN** the check of a resource succeeds, the resource cannot be created, `copy` selects `.env`, and
  `wtctl attach` is run
- **THEN** the command fails, and the worktree has the `.env`

#### Scenario: A resource reads a copied file
- **WHEN** creating a resource needs `.env`, `copy` selects it, and `wtctl attach` is run in a new worktree
- **THEN** the command succeeds

#### Scenario: Something was not copied
- **WHEN** a file that `copy` selects cannot be copied, and then a resource cannot be created
- **THEN** the command fails for the resource, and a line on standard error names the file

### Requirement: Copies in the JSON of attach
In JSON, `data` of `wtctl attach` SHALL also hold `copies`, a list of objects with the strings
`path`, `action` and `from`, sorted by `path`, which starts at the root of the worktree. `action` is
`cloned`, `copied` or `kept`, and `copied` if any file of the item was copied in full. An item that
could not be copied SHALL only be in `warnings`.

#### Scenario: One is new and one is there
- **WHEN** `web` selects `.env` and `dist/` in `apps/web`, the worktree has `apps/web/.env` only,
  and `wtctl attach --json` is run on ext4
- **THEN** `data.copies` holds `apps/web/.env` with the action `kept`, and `apps/web/dist` with the
  action `copied`

### Requirement: Where a copy comes from
`from` SHALL be `.worktreeinclude` if that file selected the item. Otherwise it SHALL be the name of
the namespace that did, and the first by name if there are several.

#### Scenario: Two namespaces
- **WHEN** `root` and `api` both select `apps/api/.env`, and `wtctl attach --json` is run
- **THEN** its `from` is `api`

#### Scenario: Both sources select it
- **WHEN** `.worktreeinclude` and the root namespace both select `.env`, and `wtctl attach --json` is
  run
- **THEN** `data.copies` holds `.env` once, from `.worktreeinclude`

### Requirement: Copies in the human form of attach
The human form SHALL name every item that was not kept, with where it comes from, and SHALL say
whether it was cloned or copied. Before `attach` copies a folder, it SHALL name the folder on
standard error.

#### Scenario: A large folder
- **WHEN** `wtctl attach` begins to copy `target`
- **THEN** a line on standard error names `target` before the copy is complete

#### Scenario: Nothing is new
- **WHEN** the worktree has everything that is selected, and `wtctl attach` is run
- **THEN** the output names no copy

### Requirement: Copies after detach
`wtctl detach` and `wtctl cleanup` SHALL leave the copied files and folders in the worktree.

#### Scenario: Detach
- **WHEN** `node_modules` was copied and `wtctl detach --yes` is run
- **THEN** the worktree still has `node_modules`

### Requirement: The file .worktreeinclude
`attach` SHALL also copy what the file `.worktreeinclude` at the root of the repository selects. Its
patterns SHALL have the syntax of `.gitignore` and start at the root. It SHALL follow the same rules
as the `copy` of a namespace, and SHALL be added to them: neither SHALL take back what the other
selects. A project MAY have either, both or none.

#### Scenario: Only the file
- **WHEN** `.worktreeinclude` holds `.env`, git ignores `.env`, no namespace has `copy`, and
  `wtctl attach` is run in a linked worktree
- **THEN** the worktree has the `.env` of the main checkout

#### Scenario: Both
- **WHEN** `.worktreeinclude` holds `.env`, the root namespace has `copy: [node_modules/]`, and
  `wtctl attach` is run
- **THEN** the worktree has `.env` and `node_modules`

#### Scenario: An exception in the file
- **WHEN** `.worktreeinclude` holds `.env*` and `!.env.local`, the root namespace has
  `copy: [.env.local]`, and `wtctl attach` is run
- **THEN** the worktree has `.env.local`

#### Scenario: Another tool was faster
- **WHEN** the tool that created the worktree has copied `.env`, and `wtctl attach` is run
- **THEN** the `.env` of the worktree is as before

### Requirement: Which .worktreeinclude counts
When the config in force comes from the base branch, `.worktreeinclude` SHALL be read from there too.
When it comes from a file on the disk, `.worktreeinclude` SHALL be read from the root of the worktree.

#### Scenario: A change that is not merged
- **WHEN** the config in force is that of `main`, a worktree adds `.env.local` to its
  `.worktreeinclude`, and `wtctl attach` is run in it
- **THEN** `.env.local` is not copied

#### Scenario: Trying a change
- **WHEN** `wtctl attach --config wtctl.yaml` is run in the same worktree
- **THEN** `.env.local` is copied

### Requirement: A .worktreeinclude that cannot be read
When `.worktreeinclude` is there and cannot be read, or is a symbolic link, `attach` SHALL succeed and
SHALL warn. The `name` of the warning SHALL be `.worktreeinclude`. What the namespaces select SHALL be
copied all the same.

#### Scenario: A link
- **WHEN** `.worktreeinclude` is a symbolic link, the root namespace has `copy: [.env]`, and
  `wtctl attach` is run
- **THEN** the worktree has `.env`
- **AND** a warning says that `.worktreeinclude` is a symbolic link

### Requirement: Inside a folder that another list selects
What a namespace or `.worktreeinclude` selects inside a folder that another one selects as a whole
SHALL be an item of its own when the worktree has the folder already. Otherwise it SHALL be a part of
the folder, also when the folder cannot be copied.

#### Scenario: Another list names a file in the folder
- **WHEN** git ignores `.claude/`, the root namespace has `copy: [.claude/]`, `.worktreeinclude` holds
  `.claude/settings.local.json`, the worktree has a `.claude` without that file, and `wtctl attach` is
  run
- **THEN** the worktree has `.claude/settings.local.json`, and nothing else is new in `.claude`

#### Scenario: The folder around it cannot be copied
- **WHEN** the worktree has no `.claude` in the same project, and `.claude` cannot be copied
- **THEN** the worktree has no `.claude`, so that the next `wtctl attach` copies all of it

### Requirement: A locked file
On macOS, a file that is locked, or that can only be appended to, SHALL be copied in full. The copy SHALL have its content, its
permissions and its modification time, and SHALL NOT be locked.

#### Scenario: A locked file in a folder
- **WHEN** a file in `node_modules` is locked in the Finder, `copy` selects `node_modules/`, and `wtctl attach` is run in a linked worktree
- **THEN** the worktree has all of `node_modules`, without a warning
- **AND** `git worktree remove --force` can delete the worktree
