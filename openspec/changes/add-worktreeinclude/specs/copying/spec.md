# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
