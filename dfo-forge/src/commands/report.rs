//! `dfo-forge report`: the single-file page from [`crate::report::build_report`] at the shared scenario, written
//! through `probe`'s create-only writer (`src/cli.js:2263-2275`).

use dfo_core::model_blow::synthetic_weapon;
use dfo_core::value::Value::*;

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// `dfo-forge report` (`src/cli.js:2263-2275`): the single-file page from [`report::build_report`] at the scenario the
/// other page commands share, written through `probe`'s create-only writer. The JS `writeFileSync` truncates an
/// existing path; this refuses it with exit 2 and leaves it untouched (the same deliberate deviation `probe`/`graph`
/// pin). stdout is the JS `report written: <file>` line in both modes - `report` has no `--json` branch.
pub(crate) fn report_command(values: &Values, out_flag: Option<&str>) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let target = target_of(
        &ch,
        values,
        &values.traits,
        values.nums.get("health").copied(),
    )?;
    let mut scenario = scenario_of(&ch, values, &values.traits, &target);
    // `scenarioOf` (`src/cli.js:559`): a save's `--weapon` override lives on the scenario; the theory character already
    // applied it when it was built.
    if !values.theory {
        if let Some((tpl, mat)) = values.weapon {
            scenario.set("weapon", synthetic_weapon(&Num(tpl), &Num(mat), values.rri));
        }
    }
    // The JS passes `traitsOf(values)`, not the scenario's nullish fallback: an empty `--traits` stays a list, so the
    // target's own traits do not replace it (`buildReport`'s `traits ?? target?.bossTraits ?? []`).
    let opts = obj([
        ("target", target),
        ("core", scenario.get("core").clone()),
        (
            "traits",
            Arr(values.traits.iter().map(|t| Str(t.clone())).collect()),
        ),
        ("health", scenario.get("health").clone()),
        ("swing", scenario.get("swing").clone()),
        ("passiveOn", scenario.get("passiveOn").clone()),
        ("stacks", scenario.get("stacks").clone()),
        ("rhythm", scenario.get("rhythm").clone()),
        ("unaware", scenario.get("unaware").clone()),
        ("firstBlow", scenario.get("firstBlow").clone()),
        ("healthShare", scenario.get("healthShare").clone()),
        (
            "attackerHealthShare",
            scenario.get("attackerHealthShare").clone(),
        ),
        ("backstabUptime", scenario.get("backstabUptime").clone()),
        ("players", Num(values.num("players", 1.0))),
        ("blowX", Num(values.num("blow-x", 1.0))),
        ("rri", Bool(values.rri)),
        ("pair", Bool(values.pair)),
        ("bowSpam", Bool(values.spam)),
        ("potencyPct", Num(values.num("potency", 0.0))),
        ("pierce", Num(values.num("pierce", 0.0))),
        ("weapon", scenario.get("weapon").clone()),
        ("gameBuild", scenario.get("gameBuild").clone()),
    ]);
    let html = report::build_report(&ch, &opts, &book);
    // `path.resolve(values.out)`: the JS default name, with no per-command rename (unlike probe/graph).
    let out = probe::normalized(out_flag.unwrap_or("dfo-dps-report.html"));
    probe::write_page(&out, &html)?;
    Ok(format!("report written: {}\n", out.display()))
}
