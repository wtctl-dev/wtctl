# project-config Specification Delta

## MODIFIED Requirements

### Requirement: References to outputs
`${resource.name.OUTPUT}` SHALL refer to an output of a resource of the same namespace, and
`${namespace.resource.name.OUTPUT}` to one of the namespace with that name. Variables and
the settings of resources MAY hold them. Which outputs there are SHALL depend on the kind.
The name of an output MAY have two parts with a dot between them, such as `ports.db`.

#### Scenario: A database of another namespace
- **WHEN** `worker` declares `DATABASE_URL: ${api.resource.dev.URL}`, and `api` declares
  the resource `dev`, whose kind has the output `URL`
- **THEN** the config is valid

#### Scenario: No output
- **WHEN** a variable holds `${resource.dev}`
- **THEN** the config is not valid

#### Scenario: An output with two parts
- **WHEN** `worker` holds `${api.resource.stack.ports.db}`, and the resource `stack` of `api` has the output
  `ports.db`
- **THEN** the config is valid

#### Scenario: A port that is not declared
- **WHEN** a variable holds `${resource.stack.ports.bd}`, and `stack` has only the output `ports.db`
- **THEN** the config is not valid, and the message names `ports.bd`
