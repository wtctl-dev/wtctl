-- SQLite cannot make a column optional, so the table is built anew. The values that
-- it held are made again.
DROP TABLE generated_value;

CREATE TABLE generated_value (
    -- Without `ON DELETE CASCADE`, an environment cannot be removed before its
    -- values are destroyed. They may have more to give back than their row.
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    variable TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- The options of the generator, as JSON.
    options TEXT NOT NULL,
    value TEXT,
    -- A secret value, encrypted with the key of the vault.
    sealed BLOB,
    PRIMARY KEY (environment, namespace, variable),
    CHECK ((value IS NULL) <> (sealed IS NULL))
) STRICT;

CREATE UNIQUE INDEX port_is_unique ON generated_value (value) WHERE kind = 'port';
