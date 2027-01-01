-- ReadProductSnapshot: fixed host-only named query. Candidate metadata contains
-- no payload; the one-statement budget gates the scoped payload join.
WITH candidates AS MATERIALIZED (
    SELECT id, ordinal, quantity, octet_length(name_utf8)::bigint AS name_bytes
    FROM abs_probe.item
    WHERE scope_id = $1
    ORDER BY ordinal
    LIMIT 1001
), budget AS (
    SELECT count(*) AS row_count,
           coalesce(sum(name_bytes), 0)::bigint AS total_bytes,
           coalesce(max(name_bytes), 0)::bigint AS max_bytes
    FROM candidates
)
SELECT b.row_count, b.total_bytes, b.max_bytes,
       c.id, c.ordinal, c.quantity, i.name_utf8
FROM budget b
LEFT JOIN candidates c
    ON b.row_count <= $2 AND b.max_bytes <= $3 AND b.total_bytes <= $4
LEFT JOIN abs_probe.item i ON i.scope_id = $1 AND i.id = c.id
ORDER BY c.ordinal
