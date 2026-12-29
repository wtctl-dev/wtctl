# Design

## Context

`add-home-page` brings the frame, the colours and the install box. The README holds most of what the pages say, and `docs/prd.md`
the known risks. `wtctl --help` and `wtctl schema` describe every command and setting of the installed version.

## Goals / Non-Goals

**Goals:**

- Adding a page means adding one file.
- An example that is wrong is found by a command, and not by a reader.

**Non-Goals:**

- A framework for docs with themes and plugins.

## Decisions

### 1. Astro's own content collections

Each page is a Markdown file in `website/src/content/docs`. Its front matter holds the title, the description, the group in the list
and the place in it. The list, the link to the next page and the section on the home page all come from there.

*Alternative:* Starlight, the docs theme of Astro. It brings a search and more, but its look is its own, and matching the design
would mean replacing most of it.

### 2. MDX only where a page needs a component

"Get started" holds the install box of the home page, with its choice of platforms. MDX lets a page use it. The other pages stay
plain Markdown, which everybody can edit.

*Alternative:* the command once more as plain text. The two would differ sooner or later.

### 3. Colours of code

A small Shiki theme follows the rule of the design: names are black, punctuation and comments are grey, and the values that a reader
would change are rust. Colours are set at build time, without a script in the browser.

Blocks of commands are written with `$ ` before each command. That tells the button which lines to copy.

### 4. The check

`pnpm run check` builds the site and runs a small Node script without dependencies. The script works on the built site and the
Markdown files, and does two things:

- It looks for each link to a page or heading of the site.
- It writes each YAML example with `project:` into a temporary repository and runs `wtctl validate` there. An example without
  `project:` is a part of a config, and gets the lines that `wtctl init` writes. `WTCTL` names the binary. Without it, the script
  takes the one in `target/debug`, and fails when there is none.

*Alternative:* a test in the Rust workspace. It would make the tests of wtctl depend on the website.

### 5. Commands and settings are written by hand

The pages say in a line or two what each is for, and `--help` and `wtctl schema` have the details. Generated pages would repeat
these word for word, and could not say what to use when.

### 6. Platforms

The pages are the same for Linux and macOS. Where the two differ, as with copying on ext4, the text says so.

## Risks / Trade-offs

- [The docs and the README say the same in two places] → For now, a change to wtctl has to update both. Once the site is published,
  the README can become shorter and link to it.
- [The docs describe the newest wtctl, and a reader has an older one] → They name `--help` and `wtctl schema`, which match what is
  installed.
- [Nobody runs the check] → `AGENTS.md` names it for every change to `website/`. The workflow of the website is manual-only and does
  not run it, because it has no wtctl.
