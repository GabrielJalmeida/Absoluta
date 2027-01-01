-- Immutable, separately provisioned reservation proof; NOT an upgrade of
-- abs_probe 0001 and NOT the product catalog used by the HTTP fixture.
CREATE SCHEMA abs_probe_reservation;
REVOKE ALL ON SCHEMA abs_probe_reservation FROM PUBLIC;
CREATE TABLE abs_probe_reservation.fixture_marker (
    version integer PRIMARY KEY CHECK (version > 0),
    migration_sha256 text NOT NULL CHECK (migration_sha256 ~ '^[0-9a-f]{64}$'),
    schema_sha256 text NOT NULL CHECK (schema_sha256 ~ '^[0-9a-f]{64}$')
);
CREATE TABLE abs_probe_reservation.stock (
    scope_id bigint NOT NULL CHECK (scope_id IN (1, 2)),
    product_id bigint NOT NULL CHECK (product_id = 1),
    total bigint NOT NULL CHECK (total >= 0),
    PRIMARY KEY (scope_id, product_id)
);
INSERT INTO abs_probe_reservation.stock (scope_id, product_id, total)
VALUES (1, 1, 10), (2, 1, 20);
CREATE TABLE abs_probe_reservation.hold (
    scope_id bigint NOT NULL,
    product_id bigint NOT NULL,
    id bigint NOT NULL CHECK (id > 0),
    ordinal bigint NOT NULL CHECK (ordinal BETWEEN 0 AND 31),
    quantity bigint NOT NULL CHECK (quantity > 0),
    active boolean NOT NULL,
    PRIMARY KEY (scope_id, product_id, id),
    UNIQUE (scope_id, product_id, ordinal),
    FOREIGN KEY (scope_id, product_id)
        REFERENCES abs_probe_reservation.stock(scope_id, product_id)
);
REVOKE ALL ON ALL TABLES IN SCHEMA abs_probe_reservation FROM PUBLIC;
GRANT USAGE ON SCHEMA abs_probe_reservation TO abs_probe_app;
GRANT SELECT ON abs_probe_reservation.fixture_marker TO abs_probe_app;
-- The fixed product_id can only equal 1; a column UPDATE grant permits
-- cooperating writers to lock this row without modifying total or scope.
GRANT SELECT, UPDATE (product_id) ON abs_probe_reservation.stock TO abs_probe_app;
-- The application can append holds and mark active state; no removal or
-- mutation of historical identity, quantity or order. Lifecycle and aggregate
-- arithmetic require checked host revalidation under the stock row lock.
GRANT SELECT, INSERT, UPDATE (active) ON abs_probe_reservation.hold TO abs_probe_app;
