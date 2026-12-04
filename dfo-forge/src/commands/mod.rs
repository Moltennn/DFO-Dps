//! One module per `dfo-forge` command: the handler `run` dispatches to, plus the private helpers only that handler
//! reads.
//!
//! `main.rs` keeps the argument parsing, the dispatch, the panic hook and the shared output helpers (the JSON encoder,
//! the ASCII table, the number formatters); a command's own card building, flag resolution and page write live here.
//! The pure renderers stay in their sibling top-level modules (`graph`, `report`, `theory`, `weapons`, ...), which are
//! compiled on their own by the tests in `dfo-forge/tests`.

pub mod build;
pub mod compare;
pub mod doctor;
pub mod enchant;
pub mod enchant_plan;
pub mod firmament;
pub mod graph;
pub mod imprints;
pub mod loadout;
pub mod objective;
pub mod rank;
pub mod report;
pub mod saves;
pub mod scale;
pub mod spell;
pub mod spells;
pub mod theory;
pub mod tradeoff;
pub mod weapons;
