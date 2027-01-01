# PostgreSQL driver proof — F6e.1a

This is an **isolated experiment**, not an installable Absoluta database adapter.
It does not change the root workspace or `Cargo.lock`, syntax, effects, public
API, CLI, or distributed binaries. It does not execute client-supplied SQL or
connect to an arbitrary database. Business rules remain in `.abs` in the real
application. The Rust fixtures here characterize the infrastructure only.

- Rust 1.100.1 (root toolchain), pinned `postgres` 0.19.15 with minimal features.
- Dedicated lockfile; `cargo fetch --locked`, `cargo fmt --all -- --check`,
  `cargo clippy --all-targets --locked --offline -- -D warnings`.
- CI creates and destroys a disposable PostgreSQL 18.7 container, reachable
  only by IPv4 loopback on a runner-selected port. Its image digest is pinned
  in `.github/workflows/backend-postgres-probe.yml`. `setup.sql` is fixture DDL,
  not a production migration. Admin and application roles are separate;
  ephemeral generated passwords are masked in runner logs.
- Six live tests require explicit `--ignored --test-threads=1` because they
  share one disposable database. CI runs both debug and release. Windows
  validates compilation/lint using the same isolated lock, not live PG.
- Never point this proof at an existing database. The tests reset fixture
  scopes 1 and 2. The client requires an opt-in marker, a fixed application
  role/database, a fixture marker row, and a loopback address. No TLS only for
  this disposable loopback experiment.

## Scope of evidence

Prepared/bound values, exact UTF-8 bytes including NUL, `i64` limits, ordered
rows, explicit rollback, constraint violations, reconnect, independent scope
locks, statement/lock timeout and recovery are characterized. A successful
reconnect isn't proof of crash recovery or backup/restore. Scope-qualified
queries are not proof of user authentication or RLS. Server-side timeout is
not a global deadline or proof of cancellation at the commit boundary.

The code is intentionally test-only. The actual host-side adapter, resource
ledger and bounded materialization, versioned migrations, scoped transactions,
commit outcomes, HTTP integration, lost-connection fault injection,
idempotency, production TLS and security still require their own gates.
