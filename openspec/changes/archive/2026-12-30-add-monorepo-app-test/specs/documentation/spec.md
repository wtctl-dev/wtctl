# documentation Specification Delta

## ADDED Requirements

### Requirement: Services that several apps share
The guide "Namespaces" SHALL show a repository whose apps have databases of their own on one server, which comes from a Compose file at
the root.

#### Scenario: One Postgres server for all apps
- **WHEN** a reader has a Compose file at the root of a monorepo and opens the guide "Namespaces"
- **THEN** it shows the config of the root namespace with the Compose file, and that of an app whose database is on its server
