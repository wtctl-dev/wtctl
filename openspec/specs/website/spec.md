# website Specification

## Purpose

The site at wtctl.dev: what it tells a visitor, on which screens it works, and what it does not do with their data. The content of
the docs belongs to a capability of its own.

## Requirements

### Requirement: What the home page says
The home page SHALL say what wtctl does, what git worktrees leave shared, and which commands give a worktree its environment and
take it away again. Every command and every kind of output that it shows SHALL be one that wtctl has.

#### Scenario: A first visit
- **WHEN** a visitor opens the home page
- **THEN** the first screen says that every worktree gets its own environment, and leads to the install section

#### Scenario: The commands
- **WHEN** a visitor reads "Three commands"
- **THEN** it shows `wtctl attach`, `wtctl exec` and `wtctl detach`, each with what it does and what it prints

### Requirement: Install instructions for each platform
The home page SHALL show one command that installs wtctl on macOS and Linux. For Windows, it SHALL say that support is coming and
that wtctl works in WSL2 today, and SHALL NOT offer a command for native Windows. A visitor on Linux or macOS SHALL see their own
system selected.

#### Scenario: Linux
- **WHEN** a visitor on Linux opens the install section
- **THEN** Linux is selected, and the command is shown

#### Scenario: Windows
- **WHEN** a visitor selects Windows
- **THEN** the page says "Coming soon", and names WSL2 as the way to use wtctl today

### Requirement: Copying a command
The install command SHALL have a button that copies it without the prompt, and that says when it is copied.

#### Scenario: Copied
- **WHEN** a visitor presses the button and pastes into a terminal
- **THEN** the pasted text is the command alone, without `$`

### Requirement: Works with coding agents
The home page SHALL name some of the coding agents that wtctl can install its skill for, and SHALL say that there are more. It SHALL
NOT name one that `wtctl skill install` does not list.

#### Scenario: The row of agents
- **WHEN** a visitor reaches the end of the first section
- **THEN** it names agents such as Claude Code and Codex, and ends with "and more"

### Requirement: Getting around
Every page SHALL have a header that leads to the home page, to how wtctl works, to the install section, to the docs and to GitHub,
and a footer that leads to the docs, GitHub and the license. An address that does not exist SHALL show a page that leads back to the
home page.

#### Scenario: A narrow screen
- **WHEN** the site is opened on a phone
- **THEN** the links of the header are in a menu that opens with a tap

#### Scenario: In the docs
- **WHEN** a visitor is on a page of the docs
- **THEN** the header marks the docs as the current part of the site

#### Scenario: A wrong address
- **WHEN** a visitor opens an address that does not exist
- **THEN** they see a page of the site that says so, with a link to the home page

### Requirement: Screens and readers
Every page SHALL work on screens from 320 pixels wide, without scrolling sideways. Text SHALL have the contrast that WCAG 2.2 asks
for at level AA. Everything that can be clicked SHALL be reachable with the keyboard, and show when it has the focus.

#### Scenario: A small phone
- **WHEN** the home page is opened on a screen that is 320 pixels wide
- **THEN** no text is cut off, and the page does not scroll sideways

#### Scenario: Without a mouse
- **WHEN** a visitor uses only the keyboard
- **THEN** they can open the menu, select a platform, copy the command and follow every link

### Requirement: Without scripts
All text and all links SHALL be there when the browser runs no scripts. Only copying with a button and selecting the visitor's own
system MAY need them.

#### Scenario: Scripts are off
- **WHEN** the home page is opened with JavaScript turned off
- **THEN** the whole page can be read, and the platforms and the menu still open

### Requirement: Privacy of visitors
The site SHALL count visits with Cloudflare Web Analytics, and SHALL collect nothing else about its visitors. It SHALL set no cookies. Except
for the script of Web Analytics, a page SHALL load everything it needs, fonts included, from the site itself.

#### Scenario: Requests of a page
- **WHEN** a visitor opens a page
- **THEN** the browser loads the script of Cloudflare Web Analytics, and contacts no other host than that of the script and the site

#### Scenario: Cookies
- **WHEN** a visitor opens a page
- **THEN** the site has stored no cookie in the browser

#### Scenario: The script is blocked
- **WHEN** the browser of a visitor blocks the script of Web Analytics
- **THEN** every page looks and works the same

### Requirement: The docs on the home page
The home page SHALL have a section that leads to "Get started" first, and then to every guide and to "Safety", each with what it is
about.

#### Scenario: From the home page
- **WHEN** a visitor reaches the docs section
- **THEN** "Get started" stands out, and every page named there exists

#### Scenario: Looking for a task
- **WHEN** a visitor wants to know whether wtctl works with their Compose file
- **THEN** the section names the guide "Docker Compose", and leads to it
