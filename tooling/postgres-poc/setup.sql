-- Bootstrap ONLY a newly created disposable PostgreSQL fixture.
-- Admin provisions roles/database privileges; the separate migrator owns schema.
-- Secrets are ephemeral psql variables supplied by the CI operator.
\set ON_ERROR_STOP on
BEGIN;
CREATE ROLE abs_probe_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS PASSWORD :'migration_password';
CREATE ROLE abs_probe_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS PASSWORD :'app_password';
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
REVOKE CONNECT, TEMPORARY ON DATABASE abs_probe FROM PUBLIC;
GRANT CONNECT, CREATE ON DATABASE abs_probe TO abs_probe_migrator;
GRANT CONNECT ON DATABASE abs_probe TO abs_probe_app;
COMMIT;
