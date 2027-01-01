-- Immutable migration 0001; executed only within a migrator-owned transaction.
-- The runner writes the version and digests after checking this complete DDL.
CREATE SCHEMA abs_probe;
REVOKE ALL ON SCHEMA abs_probe FROM PUBLIC;
CREATE TABLE abs_probe.fixture_marker (
    version integer PRIMARY KEY CHECK (version > 0),
    migration_sha256 text NOT NULL CHECK (migration_sha256 ~ '^[0-9a-f]{64}$'),
    schema_sha256 text NOT NULL CHECK (schema_sha256 ~ '^[0-9a-f]{64}$')
);
CREATE TABLE abs_probe.scope (
    id bigint PRIMARY KEY CHECK (id IN (1, 2))
);
INSERT INTO abs_probe.scope VALUES (1), (2);
CREATE TABLE abs_probe.item (
    scope_id bigint NOT NULL REFERENCES abs_probe.scope(id),
    id bigint NOT NULL CHECK (id > 0),
    ordinal bigint NOT NULL CHECK (ordinal BETWEEN 0 AND 999),
    name_utf8 bytea NOT NULL CHECK (octet_length(name_utf8) BETWEEN 1 AND 1048576),
    quantity bigint NOT NULL CHECK (quantity >= 0),
    PRIMARY KEY (scope_id, id),
    UNIQUE (scope_id, ordinal)
);
REVOKE ALL ON ALL TABLES IN SCHEMA abs_probe FROM PUBLIC;
GRANT USAGE ON SCHEMA abs_probe TO abs_probe_app;
GRANT SELECT ON abs_probe.fixture_marker TO abs_probe_app;
-- SELECT FOR UPDATE requires UPDATE on a column; id has no writable business data.
GRANT SELECT, UPDATE (id) ON abs_probe.scope TO abs_probe_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON abs_probe.item TO abs_probe_app;
