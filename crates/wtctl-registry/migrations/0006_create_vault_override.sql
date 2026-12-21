CREATE TABLE vault_override (
    -- Without `ON DELETE CASCADE`, as for the generated values: whoever removes an
    -- environment has to say what becomes of all that it has.
    environment TEXT NOT NULL REFERENCES environment (id),
    -- That of the config, which can be another one than the environment was made
    -- for. The value of one project is nothing to another.
    project TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Encrypted with the key of the vault.
    sealed BLOB NOT NULL,
    PRIMARY KEY (environment, project, name)
) STRICT;
