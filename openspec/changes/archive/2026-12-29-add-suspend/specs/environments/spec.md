# environments Specification Delta

## ADDED Requirements

### Requirement: The last use of worktrees in status
In JSON, each worktree that `wtctl status --all` reports SHALL also hold `last_used`, as in `unmatched`. It SHALL be `null` for a
worktree that is not attached. The human form SHALL show how long ago the environment of each worktree was used.

#### Scenario: Another worktree
- **WHEN** a worktree was attached two hours ago, no command of wtctl was run there since, and `wtctl status --all` is run in
  another worktree of the project
- **THEN** the output says that its environment was used two hours ago
