-- The environments whose resources were stopped and keep their data. The others are in use.
CREATE TABLE suspension (
    -- Without `ON DELETE CASCADE`, as for the generated values: whoever removes an
    -- environment has to say what becomes of all that it has.
    environment TEXT PRIMARY KEY REFERENCES environment (id),
    -- When it began, in seconds since 1970.
    since INTEGER NOT NULL,
    -- Whether everything has stopped, and nothing was started since.
    is_finished INTEGER NOT NULL CHECK (is_finished IN (0, 1))
) STRICT;
