# project-config Specification

## Purpose

The committed file that describes a project to wtctl. This capability covers
where the file is, how it is created, and what each setting in it means. How
a setting is put to use belongs to the capability that uses it.

## Requirements

### Requirement: The init command
`wtctl init` SHALL create the project config `wtctl.yaml` at the root of the
worktree, with a project ID, a base branch and one namespace, and a comment
that explains each. The namespace SHALL be called `root`, SHALL have the root of
the repository as its folder, and SHALL have no variables. `init` SHALL also create
the folders of the hooks, and SHALL add the instruction for coding agents. It SHALL
work without a server, and SHALL change nothing else in the repository.

#### Scenario: A project without a config
- **WHEN** `wtctl init` is run in a worktree that has no config
- **THEN** `wtctl.yaml` exists at the root of the worktree
- **AND** it holds the settings `project`, `base_branch` and `namespace`
- **AND** apart from the folders of the hooks and `AGENTS.md`, no other file was created or changed

#### Scenario: The new config is valid
- **WHEN** `wtctl init` has created a config and `wtctl validate` is run
- **THEN** the command succeeds

#### Scenario: No server is running
- **WHEN** `wtctl init` is run and no server is running
- **THEN** the command succeeds

### Requirement: The project ID
The setting `project` SHALL hold the project ID, which identifies the project
to wtctl. `init` SHALL make up a random one: eight lower-case letters and
digits, the first of which is a letter. Every worktree, clone or copy whose
config holds the same ID belongs to the same project.

#### Scenario: Two projects
- **WHEN** `wtctl init` is run in two repositories
- **THEN** each config holds a project ID of eight lower-case letters and
  digits that starts with a letter
- **AND** the two IDs differ

### Requirement: The base branch
The setting `base_branch` SHALL hold the name of the branch that new work
starts from. `init` SHALL take it from `--base-branch`. Without the flag, it
SHALL use the default branch of the remote `origin`, and `main` when git does
not know one. It SHALL report which branch it used and why.

#### Scenario: The flag is given
- **WHEN** `wtctl init --base-branch development` is run and the branch
  `development` exists
- **THEN** `base_branch` in the config is `development`

#### Scenario: The remote has a default branch
- **WHEN** `wtctl init` is run in a clone whose `origin` has the default
  branch `master`
- **THEN** `base_branch` in the config is `master`
- **AND** the output says that it is the default branch of `origin`

#### Scenario: Git knows no default branch
- **WHEN** `wtctl init` is run in a repository that has no remote and has a
  branch `main`
- **THEN** `base_branch` in the config is `main`

### Requirement: The base branch has to exist
When the base branch exists neither in the repository nor on `origin` as far
as git knows, `init` SHALL fail with the error code `base_branch_not_found`
and create nothing. The message SHALL name the branch and the flag that sets
another. In a repository without commits, the current branch counts as
existing.

#### Scenario: There is no such branch
- **WHEN** `wtctl init` is run in a repository that has no remote and whose
  only branch is `master`
- **THEN** the command fails with the error code `base_branch_not_found`
- **AND** the message names `main` and `--base-branch`
- **AND** no config was created

#### Scenario: A new repository
- **WHEN** `wtctl init` is run in a repository without commits whose current
  branch is `main`
- **THEN** the command succeeds

### Requirement: An existing config is left alone
When the root of the worktree holds `wtctl.yaml`, `wtctl.yml` or
`wtctl.toml`, `init` SHALL NOT create or change any file, apart from the
instruction for coding agents. Without `--base-branch` it SHALL succeed and
name the file it found. With it, the command SHALL change nothing and SHALL fail
with the error code `config_exists`, and the message SHALL say to edit the file.

#### Scenario: The command is run again
- **WHEN** `wtctl init` is run in a worktree that has a config
- **THEN** the command succeeds and names that config
- **AND** the file is unchanged

#### Scenario: A project from before the instruction
- **WHEN** `wtctl init` is run in a worktree that has a config and no `AGENTS.md`
- **THEN** `AGENTS.md` holds the instruction

#### Scenario: The config is only on the base branch
- **WHEN** `wtctl init` is run in a worktree without a config, and the base branch has one
- **THEN** the command succeeds and names that config, and no file was created or changed

#### Scenario: The command is run again with a base branch
- **WHEN** `wtctl init --base-branch development` is run in a worktree that
  has a config
- **THEN** the command fails with the error code `config_exists`
- **AND** no file was created or changed

### Requirement: A config that cannot be written
When the config, or a folder of a hook or the file in it, cannot be written, `init` SHALL fail with the
error code `config_write_failed`, and the message SHALL name what could not be created. It SHALL NOT
leave a part of a file behind, and SHALL NOT leave a config. The next `init` SHALL create what is
missing.

#### Scenario: The folder is read-only
- **WHEN** `wtctl init` is run in a worktree whose root cannot be written to
- **THEN** the command fails with the error code `config_write_failed`

#### Scenario: A file is in the way
- **WHEN** `.wtctl/hooks` is a file, and `wtctl init` is run in a worktree without a config
- **THEN** the command fails with the error code `config_write_failed`, and the message names `.wtctl/hooks`
- **AND** there is no config, and the file is unchanged

#### Scenario: The cause is gone
- **WHEN** the file is then deleted, and `wtctl init` is run again
- **THEN** the command creates the config and the folders of the hooks

### Requirement: The output of init
In JSON, `data` SHALL hold the path of the config as the string `config` and
the boolean `created`. When the config was created, it SHALL also hold the
strings `project` and `base_branch`, and `hook_folders`, the list of the paths of the folders of the
hooks, in the order in which the hooks run. In human form, `init` SHALL name these folders, and SHALL say that they and the
config have to be committed.

#### Scenario: A config is created
- **WHEN** `wtctl init --json` creates a config
- **THEN** `data.created` is `true`
- **AND** `data` holds `config`, `project`, `base_branch` and `hook_folders`

#### Scenario: There is a config already
- **WHEN** `wtctl init --json` is run in a worktree that has a config
- **THEN** `data.created` is `false`
- **AND** `data` holds none of `project`, `base_branch` and `hook_folders`

### Requirement: Finding the config
A command that needs the project config SHALL use the one that is in force.
That is the root config and the included ones as they are committed on the base
branch. When the base branch has no root config, it SHALL be the root config of
the current worktree, with the included ones there. When there is none either,
the command SHALL fail with the error code `config_not_found`, and the message
SHALL name `wtctl init`.

#### Scenario: There is no config
- **WHEN** `wtctl attach` is run in a worktree that has no config, and the base
  branch has none
- **THEN** the command fails with the error code `config_not_found`
- **AND** the message names `wtctl init`

#### Scenario: A branch changes the config
- **WHEN** a worktree is on a branch that changes a variable in `wtctl.yaml`,
  and `wtctl env` is run
- **THEN** it prints the value that is committed on the base branch

#### Scenario: A branch from before the config
- **WHEN** `main` has a config, and `wtctl attach` is run in a worktree on a
  branch that has none
- **THEN** the worktree is attached

#### Scenario: A new project
- **WHEN** `wtctl init` has created a config that is not committed, and
  `wtctl attach` is run
- **THEN** the worktree is attached

#### Scenario: The base branch changes
- **WHEN** a change to a variable is committed on the base branch and
  `wtctl env` is run in a worktree on another branch
- **THEN** it prints the new value

### Requirement: A config wtctl cannot use
A command that needs the config SHALL fail with the error code
`config_invalid` when the file cannot be understood, when `project` is missing
or is not a project ID, when `base_branch` is there and is not the name of a
branch, such as a list or nothing, when a rule for namespaces or variables is
broken, when the file is `wtctl.toml`, which is not supported yet, and when the
folder holds more than one config. The message SHALL name the file, or each of
the files.

#### Scenario: The file is not YAML
- **WHEN** `wtctl attach` is run and `wtctl.yaml` cannot be understood
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the file and the line

#### Scenario: The project ID is missing
- **WHEN** `wtctl attach` is run and `wtctl.yaml` has no `project`
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: There are two configs
- **WHEN** `wtctl attach` is run in a worktree that has `wtctl.yaml` and
  `wtctl.yml`
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names both files

#### Scenario: The base branch has no name
- **WHEN** `wtctl attach` is run and the config holds `base_branch:` with
  nothing after it
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: A namespace breaks a rule
- **WHEN** `wtctl attach` is run and a namespace in the config has no `path`
- **THEN** the command fails with the error code `config_invalid`
- **AND** the worktree is not attached

### Requirement: Commands that do not need the config
`wtctl detach`, and `wtctl status` without `--all`, SHALL work in a worktree
without a config.

#### Scenario: The branch has no config
- **WHEN** an attached worktree is switched to a branch without a config and
  `wtctl detach` is run
- **THEN** the command succeeds and the worktree is not attached

### Requirement: Namespaces
A project SHALL declare its namespaces in one of two forms, and SHALL have at
least one. With the setting `namespaces`, the root config SHALL hold them all by
name, each with its folder as `path` and, optionally, its `variables`. Without it,
each config SHALL describe the one namespace in its folder, and the root config
SHALL name the other folders as `include`. A setting for a variable outside a
namespace SHALL NOT exist. An environment has every namespace of the project.

#### Scenario: Two apps
- **WHEN** the config holds the namespaces `app` and `web`, each with a
  variable `LOG_LEVEL` of its own value
- **THEN** the config is valid
- **AND** each namespace has its own value

#### Scenario: No namespace
- **WHEN** a command that needs the config is run and the config has no
  `namespace`, no folder in `include`, and no `namespaces` or an empty one
- **THEN** it fails with the error code `config_invalid`

#### Scenario: The same project in both forms
- **WHEN** one project declares the namespaces `app` in `.` and `web` in
  `apps/web` in the root config, and another declares the same ones with
  `include`
- **THEN** `wtctl validate --json` gives the same `data.namespaces` in both

### Requirement: The name of a namespace
The name of a namespace SHALL consist of lower-case letters, digits and
hyphens, SHALL start with a letter, and SHALL be at most 32 characters long.
Only the namespace whose folder is `.` SHALL be called `root`, and it MAY have
any other name.

#### Scenario: A name with a capital
- **WHEN** a namespace is called `Web`
- **THEN** the config is not valid

#### Scenario: Another folder is called root
- **WHEN** the namespace `root` has the `path` `apps/web`, or the included config
  `apps/web/wtctl.yaml` holds `namespace: root`
- **THEN** the config is not valid
- **AND** the message says that the name is for the folder `.`

### Requirement: The folder of a namespace
`path` SHALL be the folder of the namespace, relative to the root of the
worktree, with `/` between its parts. `.` is the root. It SHALL NOT be absolute
or hold `..`, and SHALL NOT have `.git` or `.wtctl` as a part, in upper or lower
case. The same SHALL hold for a folder in `include`. Two namespaces SHALL NOT have
the same folder. One MAY be inside that of another.

#### Scenario: A folder outside the worktree
- **WHEN** the `path` of a namespace is `../other`
- **THEN** the config is not valid

#### Scenario: The folder of git
- **WHEN** the `path` of a namespace is `.git`, and it has `env_files: [config]`
- **THEN** the config is not valid

#### Scenario: The same folder twice
- **WHEN** one namespace has the `path` `apps/web` and another has
  `./apps/web/`
- **THEN** the config is not valid

#### Scenario: A folder that this branch does not have
- **WHEN** the folder of a namespace does not exist in the worktree and a
  command other than `validate` is run
- **THEN** the command does not fail because of it

### Requirement: The variables of a namespace
`variables` SHALL hold values by name. A name SHALL consist of letters, digits
and underscores, SHALL NOT start with a digit, and SHALL NOT start with
`WTCTL_`, which is kept for wtctl. A value SHALL be a single text, number or
boolean, or a generator. Its text SHALL be taken as it is written, apart from
references. A variable without a value SHALL be an error, and `""` is the empty
value. So SHALL a value that holds a NUL character, because no environment
variable can hold one.

#### Scenario: A number keeps its form
- **WHEN** the config holds `VERSION: 1.10`
- **THEN** the value of `VERSION` is `1.10`

#### Scenario: A hash that looks like a number
- **WHEN** the config holds `COMMIT: 1234e567`
- **THEN** the value of `COMMIT` is `1234e567`

#### Scenario: A NUL character
- **WHEN** the config holds `A: "a\0b"`
- **THEN** the config is not valid

#### Scenario: No value
- **WHEN** the config holds `TOKEN:` with nothing after it
- **THEN** the config is not valid

#### Scenario: A list
- **WHEN** the value of a variable is a list
- **THEN** the config is not valid

### Requirement: A name that is there twice
A config in which a setting, a namespace, a variable or a resource is written
twice in the same place SHALL NOT be valid.

#### Scenario: A variable is declared twice
- **WHEN** a namespace declares `LOG_LEVEL` twice
- **THEN** the config is not valid
- **AND** the message names the line of the second one

### Requirement: Settings wtctl does not know
A command other than `validate` SHALL ignore a setting it does not know,
because a branch can hold a config for another version of wtctl. `validate`
SHALL report it as a problem.

#### Scenario: A setting is misspelt
- **WHEN** a namespace holds `varaibles` in place of `variables`
- **THEN** `wtctl validate` fails and names `varaibles`
- **AND** `wtctl env` succeeds

### Requirement: The validate command
`wtctl validate` SHALL check the project config in the current worktree, and
change nothing. It SHALL fail with the error code `config_invalid` when the
config breaks a rule, holds a setting wtctl does not know, or names a folder
that does not exist. A folder whose name differs in upper and lower case SHALL
count as one that does not exist, on every file system. `validate` SHALL need
neither a server nor an environment.

#### Scenario: A valid config
- **WHEN** `wtctl validate` is run in a worktree with a valid config, without
  a server and without an environment
- **THEN** the command succeeds

#### Scenario: A folder does not exist
- **WHEN** the `path` of a namespace names a folder that is not there and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`

#### Scenario: A folder in another case
- **WHEN** the `path` of a namespace is `apps/Web`, the folder is called
  `apps/web`, and `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: A folder behind a symbolic link
`wtctl validate` SHALL fail with the error code `config_invalid` when the folder
of a namespace is a symbolic link or lies behind one, because wtctl tells folders
apart by their names, and such a folder has two. The message SHALL name the real
folder when that is in the worktree.

#### Scenario: A symbolic link
- **WHEN** the `path` of a namespace is `web`, which is a symbolic link to
  `apps/web`, and `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: Every problem at once
`validate` SHALL report every problem it finds. When a file is not YAML, when a
name is there twice or when a setting is of the wrong kind, such as a text in
place of a list, it MAY report that problem alone.

#### Scenario: Two problems
- **WHEN** the config holds a namespace `Web` and a variable `1ST`, and
  `wtctl validate` is run
- **THEN** both are reported

### Requirement: The form of a problem
In JSON, a failure with the code `config_invalid` SHALL hold `problems` in
`error`, a list of objects with `file`, `line`, `key` and `message`. `key` is
the setting with those it is in, joined by dots. `line` and `key` are `null`
when the problem has none. In human form, each problem SHALL be on a line of
its own that holds the same four, with a control character, such as a line
break in a key, written as an escape.

#### Scenario: A problem in a namespace
- **WHEN** the namespace `web` has an absolute `path` on line 9 and
  `wtctl validate --json` is run
- **THEN** `error.problems` holds one object whose `line` is `9` and whose
  `key` is `namespaces.web.path`

#### Scenario: Two configs
- **WHEN** the root of the worktree holds two configs and
  `wtctl validate --json` is run
- **THEN** `error.problems` holds an object whose `line` is `null`

### Requirement: The output of validate
When the config is valid, `data` SHALL hold its path as the string `config`,
and `namespaces`, a list of objects with the strings `name` and `path`, sorted
by name. `in_force` SHALL name the root config that is in force for the
worktree. The human form SHALL say the same, and SHALL say so when the config
that was checked differs from the one in force.

#### Scenario: A config with one namespace
- **WHEN** `wtctl validate --json` is run on a config that `wtctl init` created
- **THEN** `data.namespaces` is `[{"name":"root","path":"."}]`

#### Scenario: The config differs from the one in force
- **WHEN** a worktree has a changed `wtctl.yaml`, the base branch `main` has
  one too, and `wtctl validate` is run
- **THEN** the file in the worktree is checked
- **AND** the output says that `main:wtctl.yaml` is in force

### Requirement: Including configs
`include` SHALL be a list of folders, each relative to the root of the
worktree, under the same rules as `path`. It SHALL NOT hold the root or the
same folder twice. Each of the folders SHALL hold one config, under any name
that the root config can have.

#### Scenario: An app with its own config
- **WHEN** the root config includes `apps/web`, and `apps/web/wtctl.yaml` holds
  `namespace: web`
- **THEN** the project has the namespace `web` with the folder `apps/web`

#### Scenario: An included folder has no config
- **WHEN** the root config includes `apps/web`, which holds no config, and a
  command that needs the config is run
- **THEN** it fails with the error code `config_invalid`
- **AND** the message names `apps/web`

### Requirement: An included config
An included config SHALL describe one namespace, whose folder is the one it is
in. It SHALL hold the name of the namespace as `namespace`, and MAY hold its
`variables`. `project`, `base_branch`, `include`, `namespaces` and `path` SHALL
NOT be valid in it.

#### Scenario: A project ID in an included config
- **WHEN** an included config holds `project`
- **THEN** the config is not valid
- **AND** the message names that file and the line

### Requirement: A root config that includes others
With `include`, the root config MAY hold `namespace` and `variables` for an app
at the root of the repository. Its variables SHALL belong to that namespace
only. `variables` without `namespace` SHALL NOT be valid.

#### Scenario: An app at the root
- **WHEN** the root config holds `include`, `namespace: app` and a variable
- **THEN** the project has the namespace `app` with the folder `.`
- **AND** no other namespace has the variable

#### Scenario: No app at the root
- **WHEN** the root config holds `include` and no `namespace`
- **THEN** the config is valid

### Requirement: The two forms are not mixed
`namespaces` together with `include`, `namespace`, `variables`, `env_files`,
`variants`, `resources` or `copy` at the top level of a root config SHALL NOT be
valid. The message SHALL say which setting does not belong there.

#### Scenario: Both are there
- **WHEN** the root config holds `include` and `namespaces`
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Variables beside namespaces
- **WHEN** the root config holds `namespaces`, and `variables` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: A copy list beside namespaces
- **WHEN** the root config holds `namespaces`, and `copy` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Env files beside namespaces
- **WHEN** the root config holds `namespaces`, and `env_files` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

#### Scenario: Variants beside namespaces
- **WHEN** the root config holds `namespaces`, and `variants` at the top level
- **THEN** the config is not valid
- **AND** the message names both settings

### Requirement: Names across files
Two configs of a project SHALL NOT declare the same namespace. The message
SHALL name both files.

#### Scenario: A copied config
- **WHEN** `apps/web` and `apps/admin` are included and both of their configs
  hold `namespace: web`
- **THEN** the config is not valid
- **AND** the message names both files

### Requirement: Validating every file
`wtctl validate` SHALL check the root config and every included one, wherever
in the worktree it is run. A problem in one file SHALL NOT keep the others from
being checked, except that nothing is included while the root config cannot be
understood.

#### Scenario: Problems in two files
- **WHEN** two included configs each break a rule and `wtctl validate --json`
  is run
- **THEN** `error.problems` holds a problem for each, with its own `file`

### Requirement: Validating the included folders
`wtctl validate` SHALL check the folders in `include` as it checks the `path` of
a namespace. It SHALL also fail when one of them is, or lies in, a git
repository of its own, such as a submodule, because a command that is run there
would not find the project. The message SHALL name that repository and
`namespaces`.

#### Scenario: An included submodule
- **WHEN** the root config includes `vendor/web`, `vendor` is a submodule, and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `vendor` and `namespaces`

#### Scenario: A submodule in the other form
- **WHEN** the root config holds a namespace under `namespaces` whose `path` is
  a submodule, and `wtctl validate` is run
- **THEN** the command succeeds

### Requirement: No second config for a project
When the worktree has no config, but the base branch that wtctl asks or the
branch that `--base-branch` names has one, `init` SHALL do what it does when
the worktree has one, whether or not wtctl can use that config. It SHALL name
the file as git does, such as `main:wtctl.yaml`.

#### Scenario: A branch from before the config, and init
- **WHEN** `main` has a config, and `wtctl init` is run in a worktree on a
  branch that has none
- **THEN** the command succeeds and names `main:wtctl.yaml`
- **AND** no config was created

#### Scenario: Another base branch is given
- **WHEN** `wtctl init --base-branch development` is run in the same worktree
- **THEN** the command fails with the error code `config_exists`
- **AND** no config was created

### Requirement: The base branch that is asked
The base branch SHALL be the one that the root config in the current worktree
names. When the worktree has no config, or it names none, it SHALL be the one
that `wtctl init` would choose without a flag. wtctl SHALL use the branch of
that name in the repository, and the one of `origin` when there is no such
branch. When there is neither, the base branch counts as having no config.

#### Scenario: The branch is only on the remote
- **WHEN** the repository has no branch `main`, and `origin` has one with a
  config
- **THEN** the config of `origin` is in force

#### Scenario: The repository and the remote differ
- **WHEN** the repository and `origin` both have the branch `main`, with
  different configs
- **THEN** the config of the branch in the repository is in force

### Requirement: A base branch that cannot be told
When the root config in the worktree cannot be read far enough to tell which
base branch it names, the command SHALL fail with the error code
`config_invalid` and SHALL NOT use another branch in its place. Any other
problem of that config SHALL NOT matter here.

#### Scenario: A config that is being edited
- **WHEN** the config in the worktree is not valid YAML, `base_branch: develop`
  can still be read in it, and `wtctl env` is run
- **THEN** it prints the value that is committed on `develop`

#### Scenario: Nobody can tell the base branch
- **WHEN** the config in the worktree cannot be read up to its `base_branch` and
  `wtctl env` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the file in the worktree

### Requirement: No contact with a remote
wtctl SHALL NOT fetch in order to read the config.

#### Scenario: The remote cannot be reached
- **WHEN** `origin` cannot be reached and `wtctl env` is run in an attached
  worktree
- **THEN** the command succeeds

### Requirement: The name of a file on a branch
Where wtctl names a config that it read from a branch, it SHALL use git's form,
`<branch>:<path>`, such as `main:apps/web/wtctl.yaml` or
`origin/main:wtctl.yaml`.

#### Scenario: A problem on the base branch
- **WHEN** the config on `main` breaks a rule and `wtctl attach --json` is run
  in a worktree on another branch
- **THEN** `file` of the problem is `main:wtctl.yaml`

### Requirement: Another config for one worktree
In a worktree for which `wtctl attach --config <file>` was run, every command
that needs the config SHALL use that file, as it is on the disk, with the
configs it includes. Folders in it SHALL be relative to the root of the
worktree. Other worktrees SHALL NOT be affected.

#### Scenario: Trying a change
- **WHEN** a worktree has a changed `wtctl.yaml`,
  `wtctl attach --config wtctl.yaml` has been run at its root, and `wtctl env`
  is run
- **THEN** it prints the value from the worktree

#### Scenario: Another worktree
- **WHEN** one worktree uses a file of its own and `wtctl env` is run in
  another
- **THEN** it prints the value from the base branch

#### Scenario: The file is gone
- **WHEN** the file that a worktree uses was deleted and `wtctl env` is run
- **THEN** the command fails with the error code `config_not_found`
- **AND** the message names the file and `wtctl attach --default-config`

### Requirement: What validate checks
`wtctl validate` SHALL check files on the disk: the one chosen with `--config`,
or else the root config of the current worktree, and those it includes. It
SHALL NOT fail because of the config on the base branch, also when git cannot
read that one.

#### Scenario: The base branch has a broken config
- **WHEN** the config on the base branch breaks a rule, the worktree has a
  corrected one, and `wtctl validate` is run
- **THEN** the command succeeds

### Requirement: A config in force that cannot be used
When the config in force cannot be used, `wtctl validate` SHALL say why. In
JSON, `in_force_error` SHALL hold the same fields as the `error` of a command
that fails because of it, and SHALL be `null` otherwise. `in_force` SHALL be
`null` when the file cannot be told.

#### Scenario: The reason is shown
- **WHEN** the config on `main` breaks a rule, the worktree has a corrected one,
  and `wtctl validate --json` is run
- **THEN** `data.in_force` is `main:wtctl.yaml`
- **AND** `data.in_force_error.problems` holds the problem

### Requirement: A config that is a symbolic link
`wtctl validate` SHALL fail with the error code `config_invalid` when the root
config of the worktree or an included one is a symbolic link, because it could
not be read from the base branch. This SHALL NOT hold for a file that was chosen
with `--config`.

#### Scenario: A linked config
- **WHEN** `wtctl.yaml` is a symbolic link to a valid config and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `wtctl.yaml`

### Requirement: A variable with a generator
The value of a variable MAY be a generator in place of a text: settings that
hold the kind of the generator as `generate`, and the options of that kind. The
kind SHALL be `port`, whose one option is `range`, the name of a range, or
`text`, whose options are `length` and `secret`. A generator SHALL have the same
meaning in both forms of the config.

#### Scenario: A port
- **WHEN** a namespace declares `PORT: { generate: port }`
- **THEN** the config is valid

#### Scenario: A port in an included config
- **WHEN** an included config declares `PORT: { generate: port, range: web }`
- **THEN** the config is valid

#### Scenario: A text
- **WHEN** a namespace declares `SUBDOMAIN: { generate: text, length: 8 }`
- **THEN** the config is valid

### Requirement: A generator wtctl cannot use
A config SHALL NOT be valid when a generator has no `generate`, when wtctl does
not know the kind, or when it holds an option that the kind does not have. This
SHALL hold for every command that needs the config, and not only for
`validate`.

#### Scenario: A kind that does not exist
- **WHEN** a variable holds `{ generate: prot }` and `wtctl env` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `prot` and the line

#### Scenario: An option that does not exist
- **WHEN** a variable holds `{ generate: port, secret: true }` and
  `wtctl attach` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `secret`

#### Scenario: No kind
- **WHEN** a variable holds `{ range: web }`
- **THEN** the config is not valid

### Requirement: Validating the name of a range
`wtctl validate` SHALL report a `range` that wtctl does not know as a problem,
and SHALL name the ranges there are. Every other command SHALL accept it.

#### Scenario: A misspelt range
- **WHEN** a variable holds `{ generate: port, range: wbe }` and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `wbe`, `web` and `database`

### Requirement: References
The text of a variable MAY hold references, any number of them and anywhere in
it. `${NAME}` SHALL refer to a variable of the same namespace,
`${namespace.NAME}` to one of the namespace with that name, `${environment.id}`
to the ID of the environment, `${shell.NAME}` to a variable of the shell, and
`${vault.NAME}` to a value of the vault. Apart from outputs of resources and
variables of variants, every other text between `${` and `}`, and a `${` without a `}`, SHALL make the
config invalid.

#### Scenario: A reference to another namespace
- **WHEN** `web` declares `API_URL: http://localhost:${api.PORT}` and `api`
  declares `PORT`
- **THEN** the config is valid

#### Scenario: A default as in a shell
- **WHEN** a variable holds `${PORT:-3000}`
- **THEN** the config is not valid

#### Scenario: No end
- **WHEN** a variable holds `http://${HOST`
- **THEN** the config is not valid

### Requirement: A dollar sign that is no reference
`$${` SHALL stand for the text `${`. Any other `$` that is not followed by `{`
SHALL be taken as it is written.

#### Scenario: A password with dollar signs
- **WHEN** a variable holds `pa$$word$`
- **THEN** its value is `pa$$word$`

#### Scenario: The text of a reference
- **WHEN** a variable holds `$${PORT}`
- **THEN** its value is `${PORT}`

### Requirement: References to something that does not exist
A config SHALL NOT be valid when a variable or a resource refers to a
namespace, a variable or a resource that the config does not have, or to an
output that the kind of the resource does not have. The message SHALL name the
reference.

#### Scenario: A misspelt variable
- **WHEN** `web` holds `${api.PROT}` on line 12, `api` has no such variable, and
  `wtctl env --json` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the problem names `api.PROT`, and its `line` is `12`

#### Scenario: A variable that only the shell has
- **WHEN** a variable holds `${HOME}`, the namespace declares no `HOME`, and the
  shell has one
- **THEN** the config is not valid

#### Scenario: A misspelt output
- **WHEN** a variable holds `${resource.dev.ULR}`, and the kind of `dev` has the output
  `URL`
- **THEN** the config is not valid
- **AND** the message names `ULR` and the outputs there are

### Requirement: References in a circle
A config SHALL NOT be valid when a variable or a resource refers to itself,
directly or through others of both, in whichever namespaces and files they are.
The message SHALL name everything in the circle in order. This SHALL hold for
every command that needs the config.

#### Scenario: A circle through two namespaces
- **WHEN** `api.HOST` refers to `api.BASE_URL`, that to `web.API_URL`, and that
  to `api.HOST`, and `wtctl exec` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names the three variables in this order

#### Scenario: A variable refers to itself
- **WHEN** `PORT` holds `${PORT}`
- **THEN** the config is not valid

#### Scenario: Two ways to the same variable
- **WHEN** `A` refers to `B` and `C`, and both refer to `D`
- **THEN** the config is valid

#### Scenario: A circle through a resource
- **WHEN** a setting of the resource `dev` holds `${DB_HOST}`, and the variable `DB_HOST`
  holds `${resource.dev.HOST}`
- **THEN** the config is not valid
- **AND** the message names both

### Requirement: Names that no namespace can have
A namespace SHALL NOT have one of these names, which are kept for references:
`environment`, `env`, `shell`, `project`, `worktree`, `namespace`, `resource`,
`vault`, `secret` and `wtctl`. This SHALL hold in both forms of the config. The
message SHALL say that the name is kept, and that the folder can stay as it is.

#### Scenario: A namespace with such a name
- **WHEN** a namespace is called `shell` and has the folder `apps/shell`
- **THEN** the config is not valid
- **AND** the message names `shell`

#### Scenario: A name that holds one of them
- **WHEN** a namespace is called `shell-app`
- **THEN** the config is valid

### Requirement: References to the shell
`${shell.NAME}` SHALL refer to the variable `NAME` of the environment that the
command was started with. `NAME` SHALL follow the rules for the characters in
the name of a variable. The config SHALL be valid whether or not there is such a
variable, and `validate` SHALL say nothing about it.

#### Scenario: A variable that nobody has
- **WHEN** a variable holds `${shell.NO_SUCH_VARIABLE}` and `wtctl validate` is
  run
- **THEN** the command succeeds

#### Scenario: A variable that adds to its own
- **WHEN** `NODE_OPTIONS` holds `${shell.NODE_OPTIONS} --trace-warnings`
- **THEN** the config is valid, because this is not a circle

### Requirement: Advice for a variable of the shell
When a reference names a variable that the namespace does not have, and the
shell has one of that name, the message SHALL name the form with `shell.`.

#### Scenario: The prefix was forgotten
- **WHEN** a variable holds `${HOME}`, the namespace declares no `HOME`, and
  `wtctl validate` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the message names `${shell.HOME}`

### Requirement: The length of a text
`length` SHALL be a whole number from 1 to 1024, written in digits. Anything else
SHALL make the config invalid.

#### Scenario: A length of nothing
- **WHEN** a variable holds `{ generate: text, length: 0 }`
- **THEN** the config is not valid

#### Scenario: A word
- **WHEN** a variable holds `{ generate: text, length: long }`
- **THEN** the config is not valid
- **AND** the message names the line

### Requirement: An option of another kind
An option that one kind of generator has SHALL NOT be valid with another kind.

#### Scenario: A text with a range
- **WHEN** a variable holds `{ generate: text, range: web }`
- **THEN** the config is not valid

#### Scenario: A port with a length
- **WHEN** a variable holds `{ generate: port, length: 8 }`
- **THEN** the config is not valid

### Requirement: The schema command
`wtctl schema` SHALL print the JSON Schema of the config that belongs to the
installed version. It SHALL need neither a repository, nor a config, nor a
server, and SHALL change nothing.

#### Scenario: Outside a repository
- **WHEN** `wtctl schema` is run in a folder that is in no git repository, and no
  server is running
- **THEN** the command succeeds
- **AND** no server was started

### Requirement: The output of schema
In human form, standard output SHALL hold the schema and nothing else, so that it
can be written to a file as it is. In JSON, `data` SHALL hold the same schema as
the object `schema`.

#### Scenario: Into a file
- **WHEN** `wtctl schema > wtctl.schema.json` is run
- **THEN** the file is a valid JSON Schema

#### Scenario: Both forms
- **WHEN** `wtctl schema` and `wtctl schema --json` are run
- **THEN** `data.schema` of the second is the same value as the output of the
  first

### Requirement: What the schema describes
One schema SHALL describe the root config in both of its forms and an included
config. It SHALL describe every setting that wtctl knows, the kinds of generators
and their options included, each with what it means and at least one example. It
SHALL hold a whole config of each of the three as an example.

#### Scenario: A setting is looked up
- **WHEN** an agent reads `base_branch` in the schema
- **THEN** it finds what the setting means and an example

#### Scenario: An example is used
- **WHEN** the example of a root config with `namespaces` is written to
  `wtctl.yaml`, its folders exist, and `wtctl validate` is run
- **THEN** the command succeeds

### Requirement: The schema accepts what validate accepts
The schema SHALL accept every config that `wtctl validate` accepts, as far as the
config can be written as JSON.

#### Scenario: A new config
- **WHEN** the config that `wtctl init` created is checked with the schema
- **THEN** it is accepted

#### Scenario: A value that is not a text
- **WHEN** a config that holds `VERSION: 1.10` and `base_branch: 2.0` is checked
  with the schema
- **THEN** it is accepted

### Requirement: What the schema refuses
The schema SHALL refuse a config with a setting, a kind of generator, an option
or a range that wtctl does not know, without a setting that has to be there, with
one that does not belong to its form, with a value of the wrong kind, or with a
name or a folder that a namespace or a variable cannot have.

#### Scenario: A setting is misspelt
- **WHEN** a namespace holds `varaibles` in place of `variables`
- **THEN** the schema refuses the config

#### Scenario: The two forms are mixed
- **WHEN** a root config holds `include` and `namespaces`
- **THEN** the schema refuses it

#### Scenario: An option of another kind
- **WHEN** a variable holds `{ generate: port, length: 8 }`
- **THEN** the schema refuses the config

### Requirement: What is left to validate
Where the schema accepts a config that `wtctl validate` refuses, the reason SHALL
be one of these: a name, a folder or a file that is there twice, a text that is not YAML
or how a number is written, a text with references or a NUL character, or
something outside the file, such as where it is and which folders there are. The
schema SHALL say that `wtctl validate` checks the rest.

#### Scenario: A reference to nothing
- **WHEN** a variable holds `${api.PROT}` and `api` has no such variable
- **THEN** the schema accepts the config
- **AND** `wtctl validate` refuses it

#### Scenario: An included config at the root
- **WHEN** the config at the root of the worktree holds only `namespace: web`
- **THEN** the schema accepts it, as an included config
- **AND** `wtctl validate` refuses it, because it has no `project`

### Requirement: A project with one app
A root config MAY hold `namespace`, `variables`, `env_files`, `variants`,
`resources` and `copy`, without `include` and without `namespaces`. The project SHALL then have that one
namespace, whose folder is `.`.

#### Scenario: The only app
- **WHEN** the root config holds `project`, `namespace: root` and a variable
  `LOG_LEVEL`, and `wtctl env` is run in an attached worktree
- **THEN** it prints `LOG_LEVEL`

#### Scenario: The same as with namespaces
- **WHEN** one config holds `namespace: root`, and another holds the namespace
  `root` with the `path` `.` under `namespaces`
- **THEN** `wtctl validate --json` gives the same `data.namespaces` in both

#### Scenario: A second app is added
- **WHEN** `include: [apps/web]` is added to such a config, and
  `apps/web/wtctl.yaml` holds `namespace: web`
- **THEN** the project has both namespaces

### Requirement: The option secret
`secret` SHALL be `true` or `false`. Anything else SHALL make the config invalid.

#### Scenario: A secret text
- **WHEN** a variable holds `{ generate: text, length: 64, secret: true }`
- **THEN** the config is valid

#### Scenario: Another word
- **WHEN** a variable holds `{ generate: text, secret: yes }`
- **THEN** the config is not valid
- **AND** the message names the line, `true` and `false`

### Requirement: References to the vault
`${vault.NAME}` SHALL refer to the value `NAME` that the vault holds for the
project. `NAME` SHALL follow the rules for the characters in the name of a
variable. The config SHALL be valid whether or not there is such a value, and
`validate` SHALL say nothing about it.

#### Scenario: Nothing is stored
- **WHEN** a variable holds `${vault.STRIPE_KEY}`, the vault has no such value,
  and `wtctl validate` is run without a server
- **THEN** the command succeeds

#### Scenario: A part of a text
- **WHEN** a variable holds `https://user:${vault.TOKEN}@example.com`
- **THEN** the config is valid

#### Scenario: A name that no value can have
- **WHEN** a variable holds `${vault.stripe-key}`
- **THEN** the config is not valid

### Requirement: The resources of a namespace
A namespace MAY hold `resources`, which declares resources by name. In a config that
describes one namespace, `resources` SHALL stand beside `variables`, and in `namespaces`
inside of the namespace. A resource SHALL belong to that namespace.

#### Scenario: One app
- **WHEN** the root config holds `namespace: root` and declares the resource `dev`
- **THEN** `dev` belongs to the root namespace

#### Scenario: The same in both forms
- **WHEN** one project declares the resource `dev` of `web` under `namespaces`, and
  another in the included config of `web`
- **THEN** both declare the same resource

#### Scenario: The same name in two namespaces
- **WHEN** `api` and `web` each declare a resource `dev`
- **THEN** the config is valid

### Requirement: The name of a resource
The name of a resource SHALL consist of lower-case letters, digits and hyphens, SHALL
start with a letter, and SHALL be at most 32 characters long.

#### Scenario: A name with a capital
- **WHEN** a resource is called `Dev`
- **THEN** the config is not valid

### Requirement: The kind of a resource
A resource SHALL have the setting `kind`, which names what it is. A config with a kind
that wtctl does not know SHALL NOT be valid, and the message SHALL list the kinds there
are.

#### Scenario: A misspelt kind
- **WHEN** a resource holds `kind: postgress`
- **THEN** the config is not valid
- **AND** the message names `postgress` and the kinds that wtctl knows

#### Scenario: No kind
- **WHEN** a resource has no `kind`
- **THEN** the config is not valid

### Requirement: The settings of a resource
All other settings of a resource SHALL be those of its kind. They MAY be texts, lists and
maps, and a text SHALL be taken as it is written, apart from references. A setting that the
kind does not have, or cannot use, SHALL make the config invalid for every command. The
problem SHALL name the file, the line and the setting.

#### Scenario: A setting is misspelt
- **WHEN** a resource of the root config holds `sever` in place of `server` on line 8, and
  `wtctl attach --json` is run
- **THEN** the command fails with the error code `config_invalid`
- **AND** the problem has the `line` `8`, and its `key` ends with `sever`

#### Scenario: Two problems
- **WHEN** two resources each have a setting that their kind cannot use
- **THEN** `wtctl validate` reports both

### Requirement: References in the settings of a resource
A text in the settings of a resource MAY hold the same references as a variable. The
config SHALL be valid whether or not the shell and the vault have what they name. A value
of the vault that only a resource refers to SHALL count as one that the config refers to.

#### Scenario: A password of the vault
- **WHEN** only a resource holds `${vault.PG_ADMIN}`, and nothing is stored
- **THEN** `wtctl validate` succeeds
- **AND** `wtctl vault list` says that `PG_ADMIN` is missing

### Requirement: References to outputs
`${resource.name.OUTPUT}` SHALL refer to an output of a resource of the same namespace, and
`${namespace.resource.name.OUTPUT}` to one of the namespace with that name. Variables and
the settings of resources MAY hold them. Which outputs there are SHALL depend on the kind.
The name of an output MAY have two parts with a dot between them, such as `ports.db`.

#### Scenario: A database of another namespace
- **WHEN** `worker` declares `DATABASE_URL: ${api.resource.dev.URL}`, and `api` declares
  the resource `dev`, whose kind has the output `URL`
- **THEN** the config is valid

#### Scenario: No output
- **WHEN** a variable holds `${resource.dev}`
- **THEN** the config is not valid

#### Scenario: An output with two parts
- **WHEN** `worker` holds `${api.resource.stack.ports.db}`, and the resource `stack` of `api` has the output
  `ports.db`
- **THEN** the config is valid

#### Scenario: A port that is not declared
- **WHEN** a variable holds `${resource.stack.ports.bd}`, and `stack` has only the output `ports.db`
- **THEN** the config is not valid, and the message names `ports.bd`

### Requirement: Resources in the schema
The schema SHALL describe `resources`, and for each kind its settings, each with what it
means and an example. It SHALL refuse a kind and a setting that wtctl does not know.

#### Scenario: A kind is looked up
- **WHEN** an agent reads the schema
- **THEN** it finds every kind that `wtctl validate` accepts, with its settings

### Requirement: The copy list of a namespace
A namespace MAY hold `copy`, a list of texts. Each SHALL be one pattern with the syntax of a line
in `.gitignore`, and SHALL mean what it would mean in a `.gitignore` in the folder of the
namespace, apart from what is inside a folder that git ignores as a whole. So it cannot select anything outside that folder. References SHALL NOT exist in it. In
a root config without `namespaces`, `copy` SHALL belong to the namespace of the root, and SHALL NOT
be valid without `namespace`.

#### Scenario: A pattern in a namespace
- **WHEN** `web` in `apps/web` has `copy: [dist/, /.env]`
- **THEN** it selects `apps/web/dist`, `apps/web/lib/dist` and `apps/web/.env`
- **AND** it selects neither `dist` nor `apps/web/lib/.env`

#### Scenario: The same in both forms
- **WHEN** one project declares `copy: [dist/]` for `web` under `namespaces`, and another in the
  included config of `web`
- **THEN** both select the same

#### Scenario: One line for every app
- **WHEN** the root namespace has `copy: ["**/node_modules/"]`
- **THEN** it selects `node_modules` and `apps/web/node_modules`

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `copy`, and no `namespace`
- **THEN** the config is not valid

### Requirement: A pattern wtctl cannot use
A config SHALL NOT be valid when a pattern of `copy` is empty or a comment, is only `!` or `/`, has
`..` as a part, or holds a line break or a NUL character. The message SHALL say what is wrong with
it.

#### Scenario: A folder above
- **WHEN** `web` has `copy: [../../.env]`
- **THEN** the config is not valid
- **AND** the message says that a namespace above has to copy it

#### Scenario: A comment
- **WHEN** `copy` holds `"# caches"`
- **THEN** the config is not valid

#### Scenario: A single text
- **WHEN** a namespace has `copy: .env`
- **THEN** the config is not valid

### Requirement: The env files of a namespace
A namespace MAY hold `env_files`, a list of texts. Each SHALL be the path of a file, relative to the folder of
the namespace, with `/` between its parts. References SHALL NOT exist in it. In a root config without
`namespaces`, `env_files` SHALL belong to the namespace of the root, and SHALL NOT be valid without `namespace`.

#### Scenario: A file in the folder of an app
- **WHEN** `web` in `apps/web` has `env_files: [.env.local]`
- **THEN** it names `apps/web/.env.local`

#### Scenario: The same in both forms
- **WHEN** one project declares `env_files: [.env]` for `web` under `namespaces`, and another in the included
  config of `web`
- **THEN** both name the same file

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `env_files`, and no `namespace`
- **THEN** the config is not valid

### Requirement: An env file wtctl cannot use
A config SHALL NOT be valid when a path of `env_files` is empty, is absolute, names the folder of the namespace
itself, has `..`, `.git` or `.wtctl` as a part, or holds a line break or a NUL character. `.git` and `.wtctl`
SHALL be refused in upper and lower case. The message SHALL say what is wrong with it.

#### Scenario: A file outside the folder
- **WHEN** `web` has `env_files: [../../.env]`
- **THEN** the config is not valid

#### Scenario: A file of git
- **WHEN** the root namespace has `env_files: [.git/config]`
- **THEN** the config is not valid

#### Scenario: A file of git in another case
- **WHEN** the root namespace has `env_files: [.GIT/config]`
- **THEN** the config is not valid

#### Scenario: A single text
- **WHEN** a namespace has `env_files: .env`
- **THEN** the config is not valid
- **AND** the message says that it must be a list

### Requirement: One env file for one namespace
A config SHALL NOT be valid when `env_files` names the same file twice, in one namespace or in two, or in
a variant. Paths that differ only in case SHALL count as the same file, on every system. The message SHALL name the
file, and both namespaces or variants.

#### Scenario: A namespace above
- **WHEN** the root namespace has `env_files: [apps/web/.env]`, and `web` in `apps/web` has `env_files: [./.env]`
- **THEN** the config is not valid
- **AND** the message names `apps/web/.env`, `root` and `web`

#### Scenario: Another case
- **WHEN** a namespace has `env_files: [.env, .ENV]`
- **THEN** the config is not valid

#### Scenario: A variant and its namespace
- **WHEN** `web` and its variant `test` both have `env_files: [.env]`
- **THEN** the config is not valid
- **AND** the message names `web` and `web.test`

### Requirement: The variants of a namespace
A namespace MAY hold `variants`, settings by name. Each is a variant, and MAY hold `variables` and `env_files`,
with the same rules as those of the namespace, and nothing else. In a root config without `namespaces`,
`variants` SHALL belong to the namespace of the root, and SHALL NOT be valid without `namespace`.

#### Scenario: Other values for tests
- **WHEN** `web` has `variants: {test: {variables: {LOG_LEVEL: warn}, env_files: [.env.test]}}`
- **THEN** the config is valid

#### Scenario: The same in both forms
- **WHEN** one project declares `variants` for `web` under `namespaces`, and another in the included config of `web`
- **THEN** both have the same variants

#### Scenario: A resource in a variant
- **WHEN** a variant holds `resources`
- **THEN** the config is not valid

#### Scenario: No namespace at the root
- **WHEN** the root config holds `include` and `variants`, and no `namespace`
- **THEN** the config is not valid

### Requirement: The name of a variant
The name of a variant SHALL keep to the rules for the name of a namespace, and SHALL NOT be one that no namespace
can have.

#### Scenario: A name that a reference needs
- **WHEN** a variant is called `resource`
- **THEN** the config is not valid
- **AND** the message says that the name is kept

#### Scenario: Two apps with the same variant
- **WHEN** `api` and `web` each have a variant `test`
- **THEN** the config is valid

### Requirement: References to a variant
`${namespace.variant.NAME}` SHALL refer to a variable of that variant, also to one that the variant does not list.
Every text that can hold a reference MAY hold it. `${namespace.NAME}` SHALL refer to the default value, also in a
variant and also of its own namespace. `${NAME}` in the settings of a resource SHALL refer to the default value.

#### Scenario: The tests of one app need another app
- **WHEN** `web.test` declares `API_URL: http://localhost:${api.test.PORT}`, and `api` has the variant `test`
- **THEN** the config is valid

#### Scenario: A variable that the variant does not list
- **WHEN** a variable holds `${api.test.LOG_LEVEL}`, and only `api` itself lists `LOG_LEVEL`
- **THEN** the config is valid

#### Scenario: No such variant
- **WHEN** a variable holds `${api.tset.PORT}`, and `api` has no variant `tset`
- **THEN** the config is not valid
- **AND** the message names `api.tset.PORT`

### Requirement: A circle in a variant
A config SHALL NOT be valid when the references of a variant form a circle, also when those of the namespace do not.
A problem of the namespace itself SHALL NOT be reported again for each of its variants.

#### Scenario: Only the variant has the circle
- **WHEN** `web` declares `A: ${B}` and `B: 1`, and `web.test` declares `B: ${A}`
- **THEN** the config is not valid
- **AND** the message names `web.test.A` and `web.test.B`

#### Scenario: One mistake
- **WHEN** a variable of `web` refers to a variable that does not exist, and `web` has two variants that do not list it
- **THEN** there is one problem

### Requirement: The skill after init
When the agent skill is installed for no agent on the machine, the human form of a successful `wtctl
init` SHALL name `wtctl skill install`, whether or not a config was there already. `init` SHALL NOT
install the skill, and SHALL NOT fail because it cannot tell whether it is installed.

#### Scenario: No agent has the skill
- **WHEN** `wtctl init` is run on a machine where the skill is not installed
- **THEN** the output names `wtctl skill install`
- **AND** nothing in the home folder was created or changed

#### Scenario: An agent has it
- **WHEN** `wtctl init` is run on a machine where the skill is installed for one agent
- **THEN** the output does not name `wtctl skill install`

### Requirement: The folder for new worktrees
A root config of either form MAY hold `worktree_folder`, the folder in which `wtctl lease` creates worktrees. It SHALL be
relative to the root of the main checkout, with `/` between its parts, and MAY start with one or more `..`. An included config
SHALL NOT hold it.

#### Scenario: Beside the repository
- **WHEN** the root config holds `worktree_folder: ../worktrees`
- **THEN** the config is valid

#### Scenario: In an included config
- **WHEN** `apps/web/wtctl.yaml` is included and holds `worktree_folder`
- **THEN** `wtctl validate` fails and names the setting

### Requirement: A folder for worktrees that wtctl cannot use
A config SHALL NOT be valid when `worktree_folder` is empty, is absolute, starts with `~`, names the main checkout itself, has
`..` after another part, has `.git` or `.wtctl` as a part in upper or lower case, or holds a line break or a NUL character. The
message SHALL say what is wrong with it.

#### Scenario: The home folder
- **WHEN** the root config holds `worktree_folder: ~/worktrees`
- **THEN** the config is not valid, and the message says that the folder is relative to the main checkout

#### Scenario: A folder of wtctl
- **WHEN** the root config holds `worktree_folder: .wtctl/copies`
- **THEN** the config is not valid

### Requirement: The folders of the hooks
When `init` creates a config, it SHALL also create a folder for each hook that wtctl has, in `.wtctl/hooks` at the root of the
worktree, with a file `README.md` in it. The file SHALL say when the hook runs, how a step is named, that a step has to be
executable, and that it has to be safe to run twice. `init` SHALL NOT create a step.

#### Scenario: A new project
- **WHEN** `wtctl init` has created a config
- **THEN** `.wtctl/hooks/before-create/README.md` and `.wtctl/hooks/after-create/README.md` exist
- **AND** `wtctl validate` succeeds and lists no step

#### Scenario: A teammate
- **WHEN** what `init` has created is committed, and the repository is cloned
- **THEN** the clone has the folders of the hooks

#### Scenario: A project with a config
- **WHEN** `wtctl init` is run in a worktree that has a config and no folder of a hook
- **THEN** the command succeeds, and creates none

### Requirement: Hooks that are there before init
`init` SHALL NOT change a file that is there already in `.wtctl/hooks`, and SHALL create only what is missing. When `.wtctl`,
`.wtctl/hooks` or the folder of a hook is a symbolic link, `init` SHALL write nothing through it, and SHALL fail as when a file is in the
way.

#### Scenario: A hook is there already
- **WHEN** `.wtctl/hooks/after-create` holds `10-migrate.sh` and a `README.md` of the project, and `wtctl init` is run in a worktree
  without a config
- **THEN** both files are unchanged
- **AND** `.wtctl/hooks/before-create/README.md` exists

#### Scenario: A link
- **WHEN** `.wtctl/hooks` is a symbolic link to a folder outside the repository, and `wtctl init` is run in a worktree without a config
- **THEN** the command fails with the error code `config_write_failed`, and nothing was created in that folder
