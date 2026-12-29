# Design

## Context

`website/` is an Astro 7 project with one empty page. The design is in Paper, for screens of 1440 and 390 pixels. It uses true black
for what matters most, greys for the rest, and rust for what should step forward.

## Goals / Non-Goals

**Goals:**

- The page looks like the design at both widths, and well at every width between and beyond them.
- Colours and sizes are named once, so that the docs can use them.

**Non-Goals:**

- A general component library.

## Decisions

### 1. Plain Astro components and CSS

Each section of the page is one Astro component with its own styles. Colours, fonts and spacing are CSS variables in one global
file. The project has the Vue integration, and nothing on this page needs it, so it stays unused.

*Alternative:* Tailwind. The site is small, and it would be a second way to write styles beside those of Astro.

### 2. Fonts from the site itself

Astro's Fonts API downloads Host Grotesk and Geist Mono when the site is built, and serves them with the site. It also makes
fallback fonts of the same size, so the text does not jump while they load.

*Alternative:* a link to Google Fonts. It tells another company about every visitor.

### 3. The drawing is computed

The three lines are SVG paths. Code computes them at build time from a few control points, once lying for wide screens and once
upright for narrow ones. On screens wider than the design, the lines go on to the left edge. The drawing is decoration for a screen
reader, and the text beside it says the same.

*Alternative:* two exported SVG files. Nobody could change a line by hand.

### 4. One structure for both widths

"The same app" is a table on a wide screen and three lists on a narrow one. It is one piece of HTML that CSS lays out, and not two
of which one is hidden, so that the text is there once.

### 5. Platforms are radio buttons

The choice of a platform is a group of radio buttons that CSS reacts to. It works with the keyboard and without scripts. A small
script selects Linux for a visitor on Linux, and Windows for one on Windows. macOS and Linux show the same command.

### 6. The logos of the agents

They are SVG files in one grey, from an open-source icon set. The names and logos belong to other companies. The row says only that
wtctl works with them.

### 7. When the site may go live

The page is written as if wtctl were released, and its install command does nothing yet. `docs/maintaining.md` gets the rule that
the site is published only once `https://wtctl.dev/install.sh` works. The workflow of the website only builds, and is started by
hand.

## Risks / Trade-offs

- [The output on the page differs from what wtctl prints after a later change] → The page shows only a few lines, taken from the
  real commands. A change to that output has to look here.
- [A company objects to its logo] → Each logo is one file and one line, and the row works with names alone. Their rules are read
  before the site goes live.
- [The build needs the network for the fonts] → Installing the packages needs it as well, and Astro keeps the fonts in its cache.
