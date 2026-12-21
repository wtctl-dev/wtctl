CREATE TABLE vault_value (
    -- No table holds the projects. A value is there before the first environment
    -- of its project, and stays after the last one.
    project TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Encrypted with the key of the vault.
    sealed BLOB NOT NULL,
    PRIMARY KEY (project, name)
) STRICT;
