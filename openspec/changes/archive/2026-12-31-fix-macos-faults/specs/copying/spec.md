# copying Specification Delta

## ADDED Requirements

### Requirement: A locked file
On macOS, a file that is locked, or that can only be appended to, SHALL be copied in full. The copy SHALL have its content, its
permissions and its modification time, and SHALL NOT be locked.

#### Scenario: A locked file in a folder
- **WHEN** a file in `node_modules` is locked in the Finder, `copy` selects `node_modules/`, and `wtctl attach` is run in a linked worktree
- **THEN** the worktree has all of `node_modules`, without a warning
- **AND** `git worktree remove --force` can delete the worktree
