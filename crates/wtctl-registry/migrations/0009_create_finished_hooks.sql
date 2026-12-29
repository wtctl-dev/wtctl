-- The namespaces whose create hooks have succeeded in an environment. They are due in all
-- others.
CREATE TABLE finished_hooks (
    -- Without `ON DELETE CASCADE`, as for the generated values: whoever removes an
    -- environment has to say what becomes of all that it has.
    environment TEXT NOT NULL REFERENCES environment (id),
    namespace TEXT NOT NULL,
    PRIMARY KEY (environment, namespace)
) STRICT;

-- Whether the resource was created after the create hooks of its namespace last succeeded.
-- For one that was there before this column, no hook has ever run.
ALTER TABLE resource ADD COLUMN is_new INTEGER NOT NULL DEFAULT 1 CHECK (is_new IN (0, 1));
