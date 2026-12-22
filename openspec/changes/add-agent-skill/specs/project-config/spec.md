# Spec Delta

## ADDED Requirements

### Requirement: The skill after init
When the agent skill is installed for no agent on the machine, the human form of a successful `wtctl
init` SHALL name `wtctl skill install`, whether or not a config was there already. `init` SHALL NOT
install the skill, and SHALL NOT fail because it cannot tell whether it is installed.

#### Scenario: No agent has the skill
- **WHEN** `wtctl init` is run on a machine where the skill is not installed
- **THEN** the output names `wtctl skill install`
- **AND** nothing in the home folder was created or changed

#### Scenario: An agent has it
- **WHEN** `wtctl init` is run on a machine where the skill is installed for one agent
- **THEN** the output does not name `wtctl skill install`
