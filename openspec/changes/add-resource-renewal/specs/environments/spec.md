# Spec Delta

## MODIFIED Requirements

### Requirement: Resources in the output of attach
In JSON, `data` of `wtctl attach` SHALL also hold `resources`, a list of
objects with the strings `namespace`, `name`, `kind` and `action`, sorted by
the first two. `action` is `kept`, `created`, `finished`, `renewed`, `rebuilt`
or `removed`. The human form SHALL name every one that was not kept.

#### Scenario: One is new and one is gone
- **WHEN** `test` was added to the config and `dev` taken out, both of `api`, and
  `wtctl attach --json` is run
- **THEN** the `action` of `dev` is `removed`, and that of `test` is `created`

#### Scenario: A rebuilt database
- **WHEN** a setting of `dev` was changed and `wtctl attach` is run
- **THEN** the output names `api.dev` and says that it is new, without what it held before

#### Scenario: A generator was changed
- **WHEN** the resource `dev` uses a generated value, its generator is changed in the config,
  and `wtctl attach --json` is run
- **THEN** the `action` of `dev` is `renewed`
