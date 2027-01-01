-- Exact typed values, including byte-preserving UTF-8, bound by the host.
INSERT INTO abs_probe.item (scope_id, id, ordinal, name_utf8, quantity)
VALUES ($1, $2, $3, $4, $5)
