-- Lock the one host-owned parent scope before any business read.
SELECT id FROM abs_probe.scope WHERE id = $1 FOR UPDATE
