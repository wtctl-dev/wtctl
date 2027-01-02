# Design

## Context

The site is plain files that Cloudflare serves. Web Analytics is on for `wtctl.dev`. When a browser asks for a page, Cloudflare adds a script to
it on the way. The files that we build do not have it, and `curl` does not see it.

## Goals / Non-Goals

**Goals:**

- The maintainer sees how many people come, from where, and what they read.
- The documents say what the site does.

**Non-Goals:**

- Recognising a visitor who comes again.

## Decisions

### 1. Cloudflare Web Analytics

It needs no code and no further company, because Cloudflare serves the site anyway. It sets no cookies, and Cloudflare says that it collects no
personal data.

- **Only the numbers that Cloudflare has as the host** would need no script. They count requests, and so also those of bots, and the plan of
  the site shows little of them.
- **Another service** would be one more company that sees the visitors.

### 2. Cloudflare adds the script, and not the build

The setting is on, and works. With the script in our own pages, a copy of the site that somebody runs locally would have it too.

The price is that nothing in the repository shows that the script is there. `docs/maintaining.md` says so.

## Risks / Trade-offs

- **Cloudflare can change what the script collects.** → The maintainer can turn it off at any time, without publishing the site.
- **Some browsers block the script.** → The numbers are too low. They are only meant to show a trend.
- **A reader takes this for usage data of the program wtctl.** → The PRD keeps its promise for the program, and WEB-2 is only about the site.
