CREATE TABLE generated_value (
    -- Without `ON DELETE CASCADE`, an environment cannot be removed before its
    -- values are destroyed. They may have more to give back than their row.
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    variable TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- The options of the generator, as JSON.
    options TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (environment, namespace, variable)
) STRICT;

CREATE UNIQUE INDEX port_is_unique ON generated_value (value) WHERE kind = 'port';
