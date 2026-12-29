# Proposal

## Why

wtctl.dev has only the empty page that Astro creates. Somebody who hears of wtctl finds no page that says what it does, why
worktrees alone are not enough, and how to install it. The first release needs one.

This change belongs to phase 1, as part of what is left before the first release. It brings the home page, with the frame that every
later page of the site shares.

## What Changes

- The home page, for wide and narrow screens, as designed in Paper on the page "Website". From top to bottom:
  - the headline, what wtctl does in one paragraph, and the drawing of three tangled lines that wtctl separates;
  - a quiet row of coding agents that work with it, which ends with "and more";
  - "The same app, three times": the port, database and containers of three worktrees side by side;
  - "Three commands": `attach`, `exec` and `detach`, each with its output, and the agent skill;
  - "Install wtctl": the command for macOS and Linux, Windows as "Coming soon", and the first three steps;
  - a closing block with links to GitHub and to the install section.
- The frame of the site: header, footer, colours, fonts, and the black tile as the icon in the browser tab.
- A page for addresses that do not exist.

### Out of scope

- The docs, and every link to them: `add-docs` and `add-guides`. Until then, the page links to the README on GitHub.
- Publishing the site, and the script behind `https://wtctl.dev/install.sh`. Both belong to the first release.
- A dark version, other languages, a blog, a search, and a picture for links shared on social media.

### Requirements delivered

`docs/prd.md` has no requirement for the website. This change adds a section "Website" with two, and delivers them:

- **WEB-1** (phase 1). The home page says what wtctl does, for whom, and how to install it on each platform.
- **WEB-2** (phase 1). The site collects no usage data, sets no cookies, and loads nothing from another host.

It also names the website in "The order of the work".

### Open questions settled

None from `docs/prd.md`. The review settled one more: the page says "Coming soon" for Windows. The constitution, the PRD and the
README still say that native Windows has no date yet, which stays true, and this change leaves them alone.

## Capabilities

### New Capabilities

- `website`: what the site tells a visitor, on which screens it works, and what it does not do with their data.

### Modified Capabilities

None.

## Impact

- **Code:** only `website/`. The Rust workspace does not change.
- **Documents:** `docs/prd.md` for the requirements, and `docs/maintaining.md` for when the site may be published.
- **Dependencies:** none are new. The build downloads two open-source fonts, Host Grotesk and Geist Mono.

## Depends on

None
