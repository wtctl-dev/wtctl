# documentation Specification Delta

## Purpose

The docs at wtctl.dev/docs: what they cover, how a reader finds a page, and how the examples stay correct.

## ADDED Requirements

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
Every page of the docs SHALL show the list of all pages with the current one marked, and SHALL link to the next page. Each heading
of a section SHALL have an address of its own. `/docs` SHALL lead to "Get started".

#### Scenario: A wide screen
- **WHEN** a page is opened on a wide screen
- **THEN** the list of pages is on its left, and the headings of the page on its right

#### Scenario: A narrow screen
- **WHEN** a page is opened on a phone
- **THEN** the list of pages is in a menu above the text, which names the current page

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
