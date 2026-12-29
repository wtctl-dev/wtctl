# website Specification Delta

## ADDED Requirements

### Requirement: The docs on the home page
The home page SHALL have a section that leads to "Get started" first, and then to the other pages of the docs, each with what it is
about.

#### Scenario: From the home page
- **WHEN** a visitor reaches the docs section
- **THEN** "Get started" stands out, and every page named there exists

## MODIFIED Requirements

### Requirement: Getting around
Every page SHALL have a header that leads to the home page, to how wtctl works, to the install section, to the docs and to GitHub,
and a footer that leads to the docs, GitHub and the license. An address that does not exist SHALL show a page that leads back to the
home page.

#### Scenario: A narrow screen
- **WHEN** the site is opened on a phone
- **THEN** the links of the header are in a menu that opens with a tap

#### Scenario: In the docs
- **WHEN** a visitor is on a page of the docs
- **THEN** the header marks the docs as the current part of the site

#### Scenario: A wrong address
- **WHEN** a visitor opens an address that does not exist
- **THEN** they see a page of the site that says so, with a link to the home page
