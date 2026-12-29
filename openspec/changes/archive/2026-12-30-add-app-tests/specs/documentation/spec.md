# documentation Specification Delta

## ADDED Requirements

### Requirement: Frameworks with a test database of their own
The guide "Tests" SHALL say that a framework which creates and deletes its test database, under a name that it makes from that of the
app, needs no second database from wtctl. It SHALL name Django as one, and SHALL warn that such a framework deletes the database of
wtctl when it is pointed at it.

#### Scenario: Django
- **WHEN** a reader with a Django app opens the guide "Tests"
- **THEN** it says to run the tests with `wtctl exec`, without a variant for the database
- **AND** it says why the app must not use a database of wtctl for its tests
