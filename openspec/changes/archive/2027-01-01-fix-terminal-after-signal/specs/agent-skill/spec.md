# agent-skill Specification Delta

## MODIFIED Requirements

### Requirement: Leaving the list
When the user leaves the list with the escape key, the command SHALL change nothing and fail with the
error code `not_confirmed`. When a signal ends it, as with Ctrl-C, it SHALL change nothing, and the
terminal SHALL be as it was before, also when the signal comes while the list is being drawn. The
command SHALL end by the signal that it was sent.

#### Scenario: The escape key
- **WHEN** the user unticks an entry and presses the escape key
- **THEN** the command fails with the error code `not_confirmed`, and the skill is still installed

#### Scenario: Ctrl-C
- **WHEN** the user presses Ctrl-C while the list is shown
- **THEN** no file has changed, and the terminal shows its cursor and what is typed

#### Scenario: A signal while the list appears
- **WHEN** another program sends `SIGTERM` to the command just as the list appears
- **THEN** the command ends by `SIGTERM`, and the terminal shows its cursor and what is typed
