# Tasks

## 1. Documents

- [ ] 1.1 Rewrite WEB-2 in `docs/prd.md`, and add the visits to wtctl.dev to what success is judged from. Verify that the promise for the program stays as it is.
- [ ] 1.2 Say in `docs/maintaining.md` that Web Analytics is on, that Cloudflare adds its script, and that nothing else may add one. Verify that no other document says that the site collects nothing.

## 2. Checks

- [ ] 2.1 Open the home page and a page of the docs on wtctl.dev in a browser with an empty profile. Verify that it contacts only the site and the host of the script, and that no cookie is stored.
- [ ] 2.2 Open both with the script blocked. Verify that they look and work the same.
- [ ] 2.3 Run `openspec validate --all --strict`. Verify that it passes.
