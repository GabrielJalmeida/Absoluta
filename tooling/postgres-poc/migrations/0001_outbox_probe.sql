-- Disposable transactional intent stub. No delivery, worker, recipient,
-- external system or payload. One intent per successful receipt.
CREATE SCHEMA abs_probe_outbox;
REVOKE ALL ON SCHEMA abs_probe_outbox FROM PUBLIC;
CREATE TABLE abs_probe_outbox.fixture_marker (
    version integer PRIMARY KEY CHECK (version > 0),
    migration_sha256 text NOT NULL CHECK (migration_sha256 ~ '^[0-9a-f]{64}$'),
    schema_sha256 text NOT NULL CHECK (schema_sha256 ~ '^[0-9a-f]{64}$')
);
CREATE TABLE abs_probe_outbox.intent (
    scope_id bigint NOT NULL CHECK (scope_id IN (1,2)),
    request_key bigint NOT NULL CHECK (request_key > 0),
    ordinal bigint NOT NULL CHECK (ordinal BETWEEN 0 AND 63),
    kind bigint NOT NULL CHECK (kind IN (1,2)),
    PRIMARY KEY (scope_id,request_key),
    UNIQUE (scope_id,ordinal),
    FOREIGN KEY (scope_id,request_key) REFERENCES abs_probe_idem.receipt(scope_id,request_key)
);
REVOKE ALL ON ALL TABLES IN SCHEMA abs_probe_outbox FROM PUBLIC;
GRANT USAGE ON SCHEMA abs_probe_outbox TO abs_probe_app;
GRANT SELECT ON abs_probe_outbox.fixture_marker TO abs_probe_app;
GRANT SELECT, INSERT ON abs_probe_outbox.intent TO abs_probe_app;
