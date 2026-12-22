# Spec Delta

## MODIFIED Requirements

### Requirement: What the worktree has is kept
Copying SHALL NOT change, replace or remove anything that is in the worktree. A folder that a
pattern selects as a whole, and that git ignores as a whole, SHALL be one item: when the worktree
has it, the pattern SHALL copy nothing into it. This SHALL also hold for a folder that git ignores as
a whole and that is inside a selected folder. A folder whose own `.gitignore` makes git ignore
everything in it counts as ignored as a whole. Any other selected file SHALL be an item of its own.

#### Scenario: A file that was changed
- **WHEN** the worktree has a `.env` that differs from that of the main checkout, `copy` selects
  it, and `wtctl attach` is run
- **THEN** the `.env` of the worktree is as before

#### Scenario: A folder with other content
- **WHEN** the worktree has a `node_modules` with one package, that of the main checkout has two,
  `copy` holds `node_modules/`, and `wtctl attach` is run
- **THEN** the `node_modules` of the worktree still has one package

#### Scenario: A cache that ignores itself
- **WHEN** `.ruff_cache` holds a `.gitignore` with `*`, the worktree has a `.ruff_cache` with other
  content, `copy` holds `.ruff_cache/`, and `wtctl attach` is run
- **THEN** the `.ruff_cache` of the worktree is as before

#### Scenario: A folder that git tracks in part
- **WHEN** git tracks `config/app.json` and ignores `config/secret.json`, `copy` holds `config/`,
  and `wtctl attach` is run
- **THEN** the worktree has `config/secret.json`

#### Scenario: Attach is run again
- **WHEN** `node_modules` was deleted in an attached worktree, `copy` selects it, and
  `wtctl attach` is run
- **THEN** the worktree has it again
