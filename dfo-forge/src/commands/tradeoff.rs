//! `dfo-forge tradeoff`: speed vs damage over the Breach gate and five Curbing pools, text or `--json`
//! (`src/cli.js:2204-2252`). The pools, the verdict text and the crossover are [`crate::tradeoff`]'s; this owns the
//! character, the base scenario and the two flags the gate carries.
//!
//! The branch never calls `targetOf`: it builds `scenarioOf(ch, values, traits, t)` per pool with that pool's own
//! target, then overwrites `target`, `health` and `traits` (`src/cli.js:2218`). So `--target`, `--health` and `--armor`
//! do not reach the pools (they are overridden), and `--level` only moves the theory character; the fields that do reach
//! them are the shared scenario options and a save's `--weapon`. The gate's level is `ch.level`, not
//! `n(values.level, ch.level)` (`src/cli.js:2207`).

use dfo_core::analyze::gate_target;
use dfo_core::model_blow::synthetic_weapon;
use dfo_core::value::Value::*;

use crate::scenario::{character, scenario_of};
use crate::*;

/// `dfo-forge tradeoff` (`src/cli.js:2204-2252`): speed vs damage over the Breach gate and five Curbing pools, text or
/// `--json`. The pools, the verdict text and the crossover are [`tradeoff`]'s; this owns the character, the base
/// scenario and the two flags the gate carries.
///
/// The branch never calls `targetOf`: it builds `scenarioOf(ch, values, traits, t)` per pool with that pool's own
/// target, then overwrites `target`, `health` and `traits` (`src/cli.js:2218`). So `--target`, `--health` and
/// `--armor` do not reach the pools (they are overridden), and `--level` only moves the theory character; the fields
/// that do reach them are the shared scenario options and a save's `--weapon`. The gate's level is `ch.level`, not
/// `n(values.level, ch.level)` (`src/cli.js:2207`).
pub(crate) fn tradeoff_command(values: &Values) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let players = values.num("players", 1.0);
    let blow_x = values.num("blow-x", 1.0);
    let gate = gate_target(
        ch.get("level"),
        &obj([("players", Num(players)), ("blowX", Num(blow_x))]),
    );
    // The per-pool spread replaces `target`, `health` and `traits`, so any target prices the same shared options; the
    // gate body is the one the branch names. A save's `--weapon` still rides the scenario (`src/cli.js:559`).
    let mut scenario = scenario_of(&ch, values, &values.traits, &gate);
    if !values.theory {
        if let Some((tpl, mat)) = values.weapon {
            scenario.set("weapon", synthetic_weapon(&Num(tpl), &Num(mat), values.rri));
        }
    }
    if values.json {
        return Ok(format!(
            "{}\n",
            json(&tradeoff::document(&ch, &scenario, players, blow_x, &book))
        ));
    }
    Ok(tradeoff::text(
        &ch,
        &scenario,
        &values.core,
        players,
        blow_x,
        &book,
    ))
}
