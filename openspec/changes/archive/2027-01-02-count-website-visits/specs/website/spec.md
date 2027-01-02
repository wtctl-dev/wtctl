# website Delta

## MODIFIED Requirements

### Requirement: Privacy of visitors
The site SHALL count visits with Cloudflare Web Analytics, and SHALL collect nothing else about its visitors. It SHALL set no cookies. Except
for the script of Web Analytics, a page SHALL load everything it needs, fonts included, from the site itself.

#### Scenario: Requests of a page
- **WHEN** a visitor opens a page
- **THEN** the browser loads the script of Cloudflare Web Analytics, and contacts no other host than that of the script and the site

#### Scenario: Cookies
- **WHEN** a visitor opens a page
- **THEN** the site has stored no cookie in the browser

#### Scenario: The script is blocked
- **WHEN** the browser of a visitor blocks the script of Web Analytics
- **THEN** every page looks and works the same
