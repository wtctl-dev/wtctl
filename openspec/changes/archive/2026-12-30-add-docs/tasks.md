# Tasks

## 1. The docs section

- [x] 1.1 Add `@astrojs/mdx` and the collection for the pages, with a check of the front matter. Verify that the build fails for a page without a title.
- [x] 1.2 Add the layout with the list of pages, the headings and the next page, also for narrow screens, and lead `/docs` to "Get started". Verify with screenshots at 390 and 1440 pixels against the design.
- [x] 1.3 Add the styles of the text, the tables and the notes, the colours of code, and the button that copies. Verify that a block with output copies only its commands.
- [x] 1.4 Add `pnpm run check` for links and examples. Verify that it fails for a wrong link and for an example with an unknown setting, and names the page of each.

## 2. The pages

- [x] 2.1 Write "Get started". Verify by following it in a new Node repository, with a server and folders of its own, up to `wtctl detach`.
- [x] 2.2 Write "How it works". Verify each statement against the code or `openspec/specs/`.
- [x] 2.3 Write "Commands". Verify that every command of `wtctl --help` is there.
- [x] 2.4 Write "Config file". Verify that every setting of `wtctl schema` is there.
- [x] 2.5 Write "Safety". Verify that every risk under "Known risks" in `docs/prd.md` is there, except for what is not built yet.

## 3. The rest of the site

- [x] 3.1 Lead to the docs from the header, the footer and the first screen, and add the docs section to the home page. Verify with screenshots at 390 and 1440 pixels against the design.

## 4. Documents and checks

- [x] 4.1 Add WEB-3 to `docs/prd.md`, and the checks of the website to `AGENTS.md`. Verify by running them as written there.
- [x] 4.2 Run `pnpm run build`, `pnpm run check` and `openspec validate --all --strict`. Verify that all three pass.

## Workflow follow-up

- Archive this change once the maintainer has reviewed the implementation.
