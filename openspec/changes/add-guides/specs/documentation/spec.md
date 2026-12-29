# documentation Specification Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
