-- Canonical catalog signature for the pinned disposable PostgreSQL version.
-- No business rows, secrets, OIDs or caller-controlled SQL are included
-- (policy role OIDs would be included if a policy were added; no policies now).
WITH namespace AS (
    SELECT oid, nspname, nspowner, nspacl
    FROM pg_catalog.pg_namespace WHERE nspname = 'abs_probe'
), relations AS (
    SELECT c.* FROM pg_catalog.pg_class c JOIN namespace n ON n.oid = c.relnamespace
), parts AS (
    SELECT pg_catalog.jsonb_build_array('schema', n.nspname,
        pg_catalog.pg_get_userbyid(n.nspowner), n.nspacl::text)::text AS part
    FROM namespace n
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('relation', c.relname, c.relkind::text,
        pg_catalog.pg_get_userbyid(c.relowner), c.relacl::text, c.relpersistence::text,
        c.relrowsecurity, c.relforcerowsecurity)::text FROM relations c
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('attribute', c.relname, a.attnum, a.attname,
        pg_catalog.format_type(a.atttypid, a.atttypmod), a.attnotnull,
        a.attidentity::text, a.attgenerated::text, a.attacl::text,
        pg_catalog.pg_get_expr(d.adbin, d.adrelid))::text
    FROM relations c
    JOIN pg_catalog.pg_attribute a ON a.attrelid = c.oid
    LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid = c.oid AND d.adnum = a.attnum
    WHERE a.attnum > 0 AND NOT a.attisdropped
      AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('constraint', c.relname, k.conname,
        k.contype::text, k.convalidated, k.condeferrable, k.condeferred,
        pg_catalog.pg_get_constraintdef(k.oid, false))::text
    FROM relations c JOIN pg_catalog.pg_constraint k ON k.conrelid = c.oid
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('index', c.relname, idx.relname,
        i.indisvalid, i.indisready, i.indisunique,
        pg_catalog.pg_get_indexdef(i.indexrelid))::text
    FROM relations c JOIN pg_catalog.pg_index i ON i.indrelid = c.oid
    JOIN relations idx ON idx.oid = i.indexrelid
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('trigger', c.relname, t.tgname, t.tgenabled::text,
        pg_catalog.pg_get_triggerdef(t.oid, false))::text
    FROM relations c JOIN pg_catalog.pg_trigger t ON t.tgrelid = c.oid
    WHERE NOT t.tgisinternal
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('policy', c.relname, p.polname, p.polcmd::text,
        p.polpermissive, p.polroles::text, pg_catalog.pg_get_expr(p.polqual, p.polrelid),
        pg_catalog.pg_get_expr(p.polwithcheck, p.polrelid))::text
    FROM relations c JOIN pg_catalog.pg_policy p ON p.polrelid = c.oid
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('type', t.typname, t.typtype::text,
        pg_catalog.pg_get_userbyid(t.typowner), t.typacl::text)::text
    FROM namespace n JOIN pg_catalog.pg_type t ON t.typnamespace = n.oid
    UNION ALL
    SELECT pg_catalog.jsonb_build_array('function', p.proname,
        pg_catalog.pg_get_function_identity_arguments(p.oid), p.prokind::text,
        pg_catalog.pg_get_userbyid(p.proowner), p.proacl::text)::text
    FROM namespace n JOIN pg_catalog.pg_proc p ON p.pronamespace = n.oid
)
SELECT pg_catalog.encode(pg_catalog.sha256(pg_catalog.convert_to(
    COALESCE(pg_catalog.string_agg(part, E'\n' ORDER BY part COLLATE pg_catalog."C"), ''),
    'UTF8')), 'hex') FROM parts
