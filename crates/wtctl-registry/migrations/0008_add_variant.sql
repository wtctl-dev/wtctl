-- The variant of the namespace that the variable belongs to. A default value has none, and
-- neither has a value of a resource, because resources belong to the namespace itself.
ALTER TABLE generated_value
    ADD COLUMN variant TEXT CHECK (variant IS NULL OR resource IS NULL);

DROP INDEX owner_is_unique;

CREATE UNIQUE INDEX owner_is_unique
    ON generated_value (environment, namespace, ifnull(variant, ''), ifnull(resource, ''), name);
