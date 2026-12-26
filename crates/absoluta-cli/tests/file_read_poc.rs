//! Exercise the exact experimental adapter source with owned fixtures.
#![cfg(any(windows, unix))]
#![forbid(unsafe_code)]

#[path = "../src/file_adapter/mod.rs"]
mod file_adapter;
