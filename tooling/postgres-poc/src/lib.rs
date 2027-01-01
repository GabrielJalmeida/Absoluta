//! Host-only connection port for the disposable PostgreSQL proof.
//! No SQL, network or database capability is exposed to `.abs`.

pub mod connection;
pub mod idempotency_schema;
pub mod idempotency_transaction;
pub mod migration;
pub mod outbox_schema;
pub mod reservation_schema;
pub mod reservation_transaction;
pub mod schema;
pub mod snapshot;
pub mod transaction;
