# Tasks

## 1. The frame

- [ ] 1.1 Add the global styles with the colours, sizes and fonts of the design, and the layout of a page with its title and description. Verify that `pnpm run build` passes and that the built page names no other host for a file it loads.
- [ ] 1.2 Add the header with its menu for narrow screens, the footer and the logo. Verify in a browser that the menu opens with the keyboard and with JavaScript turned off.
- [ ] 1.3 Replace the icons in `public/` with the black tile, as SVG, ICO and Apple touch icon. Verify that the browser tab shows it.
- [ ] 1.4 Add the page for a wrong address. Verify that the build creates `404.html` with a link to the home page.

## 2. The home page

- [ ] 2.1 Add the headline, the introduction and the drawing, lying and upright. Verify with screenshots at 390, 1440 and 2200 pixels against the design.
- [ ] 2.2 Add the row of agents. Verify that `wtctl skill install --help` lists every agent in it.
- [ ] 2.3 Add "The same app, three times". Verify with screenshots at 390, 900 and 1440 pixels that no value is cut off.
- [ ] 2.4 Add "Three commands" and the skill. Verify each command and output against the real one.
- [ ] 2.5 Add the install section with the platforms and the button that copies. Verify that the copied text has no prompt, and that Windows shows no command for native Windows.
- [ ] 2.6 Add the closing block. Verify that every link on the page leads somewhere.

## 3. Documents

- [ ] 3.1 Add WEB-1 and WEB-2 to `docs/prd.md` and the website to its order of work, and say in `docs/maintaining.md` when the site may be published. Verify by reading both against the proposal.

## 4. Checks

- [ ] 4.1 Run `pnpm run build` and `openspec validate --all --strict`, and look at the page at 320, 390, 768, 1024, 1440 and 2200 pixels. Verify that both pass, that nothing scrolls sideways, and that the contrast is at least that of WCAG AA.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
