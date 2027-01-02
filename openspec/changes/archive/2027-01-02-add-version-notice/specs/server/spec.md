# server Specification Delta

## ADDED Requirements

### Requirement: The registered server finds the user's settings
When `XDG_CONFIG_HOME` holds an absolute path while `wtctl server auto-start on` is run, the registration SHALL carry it, so that the server
that the service manager starts reads the same settings as the CLI. A registration without it, or with another one, SHALL still count as one for
this server.

#### Scenario: Another folder for settings
- **WHEN** `XDG_CONFIG_HOME` is `/data/config`, `/data/config/wtctl/settings.yaml` holds `version_check: false`, and auto-start is turned on
- **THEN** the server that the service manager starts does not ask GitHub for a newer version
