//! Shared CLI-test plumbing. A module under `tests/`, not a test target of its own, so `cargo test` compiles it into
//! each CLI test binary that says `mod common;`.
//!
//! `oracle.rs` holds the differential calls and their committed-answer store. With `DFO_ORACLE` unset the committed
//! snapshots answer every call (no Node); `record`/`record-rust` write a fresh stage, and the Rust binary is the only
//! recorder.
//!
//! `snapshot.rs` holds the committed answers (`tests/snapshots/`), replayed without Node.
#![allow(dead_code)]

mod oracle;
mod snapshot;

pub use oracle::*;
