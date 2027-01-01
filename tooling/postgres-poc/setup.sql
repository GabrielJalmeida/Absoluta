-- ONLY for a new disposable PostgreSQL fixture, executed by its migration/admin role.
-- app_password is an ephemeral psql variable provided by the runner (never a source secret).
\set ON_ERROR_STOP on
CREATE ROLE abs_probe_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT PASSWORD :'app_password';
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
CREATE SCHEMA abs_probe;
CREATE TABLE abs_probe.fixture_marker (
    version integer PRIMARY KEY CHECK (version = 1)
);
INSERT INTO abs_probe.fixture_marker VALUES (1);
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
REVOKE ALL ON SCHEMA abs_probe FROM PUBLIC;
GRANT USAGE ON SCHEMA abs_probe TO abs_probe_app;
GRANT SELECT ON abs_probe.fixture_marker TO abs_probe_app;
-- SELECT FOR UPDATE requires UPDATE on a column; id has no writable business data.
GRANT SELECT, UPDATE (id) ON abs_probe.scope TO abs_probe_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON abs_probe.item TO abs_probe_app;
