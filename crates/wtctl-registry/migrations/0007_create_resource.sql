CREATE TABLE resource (
    -- Without `ON DELETE CASCADE`, as for the generated values: whoever removes an
    -- environment has to say what became of its resources.
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- What is needed to find the resource, as JSON. The server does not understand it.
    record TEXT NOT NULL,
    -- The resources and the generated values that it uses, as JSON. They are no foreign
    -- keys, because a resource can be rebuilt while another that uses it stays.
    uses TEXT NOT NULL,
    settings_form INTEGER NOT NULL,
    settings_hash TEXT NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY (environment, namespace, name)
) STRICT;

CREATE TABLE resource_secret (
    environment TEXT NOT NULL,
    namespace TEXT NOT NULL,
    resource TEXT NOT NULL,
    name TEXT NOT NULL,
    -- Encrypted with the key of the vault.
    sealed BLOB NOT NULL,
    PRIMARY KEY (environment, namespace, resource, name),
    FOREIGN KEY (environment, namespace, resource)
        REFERENCES resource (environment, namespace, name)
) STRICT;

-- SQLite cannot change a key, so the table is built anew. The values that it held are
-- made again.
DROP TABLE generated_value;

CREATE TABLE generated_value (
    -- Without `ON DELETE CASCADE`, an environment cannot be removed before its
    -- values are destroyed. They may have more to give back than their row.
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    -- The resource that the value belongs to. A value of a variable has none, and then
    -- the foreign key asks for nothing.
    resource TEXT,
    -- That of the variable, or that of the value among those of the resource.
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- The options of the generator, as JSON.
    options TEXT NOT NULL,
    value TEXT,
    -- A secret value, encrypted with the key of the vault.
    sealed BLOB,
    FOREIGN KEY (environment, namespace, resource)
        REFERENCES resource (environment, namespace, name),
    CHECK ((value IS NULL) <> (sealed IS NULL))
) STRICT;

-- To a primary key, no two empty columns are the same.
CREATE UNIQUE INDEX owner_is_unique
    ON generated_value (environment, namespace, ifnull(resource, ''), name);

CREATE UNIQUE INDEX port_is_unique ON generated_value (value) WHERE kind = 'port';
