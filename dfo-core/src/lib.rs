//! `dfo-core`: the pure rules of the DFO Forge DPS model.
//!
//! Only pure rule modules live here (plain data in, numbers out; no I/O, no clock, no ambient
//! randomness). Every function cites the JS it ports; those citations resolve at the `last-js` tag
//! and in the pinned upstream (`docs/SOURCES.md`). `tests/` proves each module bit-exact against
//! golden vectors written by `tools/rust-vectors.mjs` (at `last-js`), replayed from the committed
//! sample in the repository's `tests/frozen/`.

pub mod adapters;
pub mod allowance;
pub mod analyze;
pub mod blow_outcomes;
pub mod boot;
pub mod boss_traits;
pub mod build;
pub mod catalog;
pub mod cws;
pub mod damage;
pub mod dual_wield;
pub mod durability;
pub mod edit;
pub mod enchant_plan;
pub mod enchants;
pub mod encounters;
pub mod evaluate;
pub mod fault;
pub mod fight;
pub mod firmament;
pub mod firmament_law;
pub mod flow_state;
pub mod forge;
pub mod forge_gear;
pub mod gear;
pub mod gear_lines;
pub mod gear_profile;
pub mod generated;
pub mod import;
pub mod imprints;
pub mod loadout_shortlist;
pub mod loot;
pub mod maxprofile;
pub mod mint;
pub mod model_blow;
pub mod objectives;
pub mod probe;
pub mod purse;
pub mod real_build;
pub mod relay_claim;
pub mod relay_fight;
pub mod rng;
pub mod rolls;
pub mod round;
pub mod save;
pub mod scenario;
pub mod share;
mod share_tables;
pub mod sidebar;
pub mod simulate_fight;
pub mod sockets;
pub mod spells;
pub mod swing;
pub mod target;
pub mod theory;
pub mod value;
pub mod vectors_canon;
pub mod vendored;
