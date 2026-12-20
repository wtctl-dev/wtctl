CREATE TABLE environment (
    id TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    -- Identifies the request that recorded the environment, so that the same
    -- request, sent again, does not record a second one.
    attempt TEXT NOT NULL UNIQUE
) STRICT;
