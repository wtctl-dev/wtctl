# documentation Specification Delta

## ADDED Requirements

### Requirement: Tests on the wrong database
The guide "Tests" SHALL warn that tests which are run without the variant use the database of the app, and can empty it. It SHALL say
how a project makes sure that this does not happen.

#### Scenario: The flag is forgotten
- **WHEN** a reader opens the guide "Tests"
- **THEN** it says what `wtctl exec` without `--variant test` does to the data of the app
- **AND** it shows a variable of its own for the test database, which needs no flag
