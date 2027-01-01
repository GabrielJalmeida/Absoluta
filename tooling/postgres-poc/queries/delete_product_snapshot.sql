-- Atomic replacement, restricted to the already locked scope.
DELETE FROM abs_probe.item WHERE scope_id = $1
