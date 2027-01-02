# Proposal

## Why

The maintainer wants to know whether people find wtctl.dev, and which pages they read. Cloudflare, which hosts the site, can count that with its
Web Analytics. It is on since the site was published, but the spec of the website and the PRD rule it out: they say that the site collects no
usage data, and that a page contacts no other host.

This change belongs to phase 1.

## What Changes

- The site counts visits with Cloudflare Web Analytics. Cloudflare adds a script to each page that it sends to a browser. The maintainer sees
  page views, load times, and for each the page, the country, the browser, the system, the kind of device and the site that led there.
- The site still sets no cookies, and has no other analytics. Everything else that a page needs still comes from the site itself.

### Out of scope

- The program wtctl. It still collects and sends no usage data.
- Other tools for analytics, and following single visitors.
- A privacy page on the site.

### Requirements delivered

This change rewrites one in `docs/prd.md`:

- **WEB-2** (phase 1). The site counts visits with Cloudflare Web Analytics, and collects nothing else about its visitors. It sets no cookies,
  and loads nothing else from another host.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `website`: what the site collects about its visitors, and which other host a page contacts.

## Impact

- **Code:** none. Web Analytics is a setting at Cloudflare, and is on already.
- **Network:** a browser loads one script from `static.cloudflareinsights.com`. What it measures goes to `wtctl.dev/cdn-cgi/rum`.
- **Docs:** the PRD, and "Publishing the website" in `docs/maintaining.md`, which says to keep Web Analytics off.

## Depends on

None.
