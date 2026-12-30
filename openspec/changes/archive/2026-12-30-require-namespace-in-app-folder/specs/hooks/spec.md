# hooks Specification Delta

## MODIFIED Requirements

### Requirement: Commands inside a step
When `WTCTL_HOOK` is set and not empty, `attach`, `lease` and `detach` SHALL change nothing and fail with the error code
`inside_hook`. The message SHALL name the variable.

#### Scenario: Attach in a step
- **WHEN** a step of `after-create` runs `wtctl attach`
- **THEN** that command fails with the error code `inside_hook`, and no step is started again

#### Scenario: Exec in a step
- **WHEN** a step of the root namespace runs `wtctl exec --variant test npm run migrate`
- **THEN** the program runs with the variables of the variant
