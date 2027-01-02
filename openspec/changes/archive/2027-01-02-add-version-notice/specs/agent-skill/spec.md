# agent-skill Specification Delta

## ADDED Requirements

### Requirement: What the skill says about a newer version
When `wtctl status` tells of a newer version, the skill SHALL tell the agent to mention it to the user once, at the end of the task, and to offer
the upgrade. Before that, the agent SHALL look at `wtctl status` again, because another one may have upgraded meanwhile. The skill SHALL tell it
to upgrade only when the user says so, and SHALL say why: for a moment, no agent on the machine has a server.

#### Scenario: A newer version
- **WHEN** `wtctl status` has told an agent of a newer version at the start of its work
- **THEN** the skill has told it to do the work first, and not to run the install script by itself

#### Scenario: Another agent was faster
- **WHEN** wtctl was upgraded while the agent worked
- **THEN** the skill has told it to look again, and it has nothing to mention
