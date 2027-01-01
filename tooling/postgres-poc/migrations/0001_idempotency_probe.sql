-- Immutable disposable receipt journal, in the same database transaction as
-- reservation stock; separate namespace so preceding schema digest stays fixed.
CREATE SCHEMA abs_probe_idem;
REVOKE ALL ON SCHEMA abs_probe_idem FROM PUBLIC;
CREATE TABLE abs_probe_idem.fixture_marker (
    version integer PRIMARY KEY CHECK (version > 0),
    migration_sha256 text NOT NULL CHECK (migration_sha256 ~ '^[0-9a-f]{64}$'),
    schema_sha256 text NOT NULL CHECK (schema_sha256 ~ '^[0-9a-f]{64}$')
);
CREATE TABLE abs_probe_idem.receipt (
    scope_id bigint NOT NULL CHECK (scope_id IN (1,2)),
    request_key bigint NOT NULL CHECK (request_key > 0),
    ordinal bigint NOT NULL CHECK (ordinal BETWEEN 0 AND 63),
    fingerprint bytea NOT NULL CHECK (pg_catalog.octet_length(fingerprint)=17),
    result bytea NOT NULL CHECK (pg_catalog.octet_length(result) BETWEEN 2 AND 828),
    PRIMARY KEY (scope_id,request_key),
    UNIQUE (scope_id,ordinal)
);
REVOKE ALL ON ALL TABLES IN SCHEMA abs_probe_idem FROM PUBLIC;
GRANT USAGE ON SCHEMA abs_probe_idem TO abs_probe_app;
GRANT SELECT ON abs_probe_idem.fixture_marker TO abs_probe_app;
GRANT SELECT, INSERT ON abs_probe_idem.receipt TO abs_probe_app;
