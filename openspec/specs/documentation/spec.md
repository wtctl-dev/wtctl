# documentation Specification

## Purpose

The docs at wtctl.dev/docs: what they cover, how a reader finds a page, and how the examples stay correct.

## Requirements

### Requirement: Get started
The page "Get started" SHALL lead from a machine without wtctl to an app that runs in a worktree of its own, and to removing the
environment again. Its commands SHALL work in the order in which they are shown. It SHALL say, before the step that depends on it,
that the config has to be committed on the base branch, and that `wtctl attach` replaces the whole env file.

#### Scenario: Following the page
- **WHEN** a reader with git, `psql` and a Postgres server follows the page in the repository of a Node app
- **THEN** the app runs in the new worktree with a port and a database of its own

#### Scenario: A worktree without dependencies
- **WHEN** a reader creates the worktree
- **THEN** the page has them install the dependencies before it starts the app

### Requirement: Commands and settings
The docs SHALL describe every command that `wtctl --help` lists and every setting of the project config. They SHALL name `--help`,
`wtctl schema` and `wtctl validate` as the way to the details of the installed version.

#### Scenario: Looking up a setting
- **WHEN** a reader looks for `worktree_folder`
- **THEN** the page "Config file" says what it does, what its default is, and where it belongs

### Requirement: Known risks
The docs SHALL state each risk under "Known risks" in `docs/prd.md` on one page, in plain words, with what the reader can do about
it. A risk of something that wtctl does not do yet SHALL be left out until it does.

#### Scenario: Secrets
- **WHEN** a reader opens the page "Safety"
- **THEN** it says that an agent can read the secrets of the environment that it works in

### Requirement: Finding a page
Every page of the docs SHALL show the list of all pages with the current one marked, and SHALL link to the next page. The list SHALL
have the groups "Start here", "Guides" and "Reference". Each heading of a section SHALL have an address of its own. `/docs` SHALL
lead to "Get started".

#### Scenario: A wide screen
- **WHEN** a page is opened on a wide screen
- **THEN** the list of pages is on its left, and the headings of the page on its right

#### Scenario: A narrow screen
- **WHEN** a page is opened on a phone
- **THEN** the list of pages is in a menu above the text, which names the current page

#### Scenario: After the first page
- **WHEN** a reader has finished "Get started"
- **THEN** the link at its end leads to "Coding agents"

### Requirement: Examples
Each example of the project config in the docs SHALL be one that `wtctl validate` accepts. Commands SHALL be copied without their
prompt and without their output.

#### Scenario: A setting is renamed
- **WHEN** wtctl no longer accepts a setting that an example uses, and the check of the website is run
- **THEN** it fails, and names the page and the problem

#### Scenario: Copying commands
- **WHEN** a reader copies a block with two commands and their output
- **THEN** the copied text is the two commands

### Requirement: Links
No link from one page of the site to another SHALL lead nowhere.

#### Scenario: A page is renamed
- **WHEN** a page is renamed, another page still links to its old address, and the check of the website is run
- **THEN** it fails, and names the page and the link

### Requirement: Guides
The docs SHALL have a guide for each kind of resource that wtctl can create, and for env files, tests, hooks, reusing worktrees and
coding agents. A guide SHALL start with what the reader gets, and SHALL show a config and the commands for it.

#### Scenario: A second database for the tests
- **WHEN** a reader opens the guide "Tests"
- **THEN** it shows a config with a variant that has a database of its own, and the command that runs the tests with it

#### Scenario: Seeding a database
- **WHEN** a reader opens the guide "Hooks"
- **THEN** it shows a step that seeds the database, and that does no harm when it runs again

### Requirement: Warnings in the guides
A guide SHALL warn before a step that can lose data or work: that `wtctl attach` replaces the whole env file, that `wtctl detach`
deletes the databases and volumes, that a changed Compose resource starts without its data, that steps of a hook can run again, and
that `git clean -ffdx` in the main checkout deletes leased worktrees.

#### Scenario: An env file that is there already
- **WHEN** a reader opens the guide "Env files"
- **THEN** it says to move the values that they need into the config or the vault, before it shows how to add `env_files`

### Requirement: Frameworks with a test database of their own
The guide "Tests" SHALL say that a framework which creates and deletes its test database, under a name that it makes from that of the
app, needs no second database from wtctl. It SHALL name Django as one, and SHALL warn that such a framework deletes the database of
wtctl when it is pointed at it.

#### Scenario: Django
- **WHEN** a reader with a Django app opens the guide "Tests"
- **THEN** it says to run the tests with `wtctl exec`, without a variant for the database
- **AND** it says why the app must not use a database of wtctl for its tests

### Requirement: Tests on the wrong database
The guide "Tests" SHALL warn that tests which are run without the variant use the database of the app, and can empty it. It SHALL say
how a project makes sure that this does not happen.

#### Scenario: The flag is forgotten
- **WHEN** a reader opens the guide "Tests"
- **THEN** it says what `wtctl exec` without `--variant test` does to the data of the app
- **AND** it shows a variable of its own for the test database, which needs no flag

### Requirement: Services that several apps share
The guide "Namespaces" SHALL show a repository whose apps have databases of their own on one server, which comes from a Compose file at
the root.

#### Scenario: One Postgres server for all apps
- **WHEN** a reader has a Compose file at the root of a monorepo and opens the guide "Namespaces"
- **THEN** it shows the config of the root namespace with the Compose file, and that of an app whose database is on its server
