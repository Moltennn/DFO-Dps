//! `dfo-forge enchant`: the equipped weapon's enchantment procs, text or `--json` (`src/cli.js:1449-1477`). The
//! card and `--json` document are [`crate::enchant::text`]/[`crate::enchant::document`]; this owns the target/scenario
//! the JS branch rebuilds and the Cast When Strikes payload's spellbook.
//!
//! The branch resolves `enchantTarget` (a raw `--target armoured` is the gate), rebuilds `r` at that target with the
//! branch's `potency`/`pierce`, and uses `strikeEnchantments` with `{ level, potencyPct, pierce }` - no `standard`, so
//! the JS default `standardSpells()` (the launcher's `SPELLS.STD`) prices the procs, exactly as
//! [`crate::saves::load_spellbook`] does here. A save with no weapon prints the JS line and exits 0.

use dfo_core::analyze::{analyze, gate_target};
use dfo_core::model_blow::synthetic_weapon;
use dfo_core::value::Value::*;

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

pub(crate) fn enchant_command(values: &Values) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    if !ch.get("weapon").truthy() {
        return Ok("No weapon equipped. Pass --weapon or load a save with a weapon.\n".to_owned());
    }
    let target = target_of(
        &ch,
        values,
        &values.traits,
        values.nums.get("health").copied(),
    )?;
    // `const enchantTarget = values.target === 'armoured' ? gateTarget(n(values.level, ch.level), { traits }) : target`
    // (`src/cli.js:1455`). The test is the RAW flag, not the resolved target, so a save's `--target armoured` is the
    // gate here too even though `target_of` priced its reference foe. `traits` is the array itself (`traitsOf` gives
    // `[]`), which `gateTarget`'s `traits ?? relayTraitsFor('breach')` does NOT replace - only null/undefined does.
    let enchant_target = if values.target == "armoured" {
        let mut opts = Obj(vec![]);
        opts.set(
            "traits",
            Arr(values.traits.iter().map(|t| Str(t.clone())).collect()),
        );
        gate_target(
            &Num(values.num("level", ch.get("level").to_number())),
            &opts,
        )
    } else {
        target.clone()
    };
    let opts = obj([
        (
            "level",
            Num(values.num("level", ch.get("level").to_number())),
        ),
        ("potencyPct", Num(values.num("potency", 0.0))),
        ("pierce", Num(values.num("pierce", 0.0))),
    ]);
    let strike = dfo_core::enchants::strike_enchantments(
        ch.get("weapon"),
        &ch,
        &enchant_target,
        &opts,
        &book,
    );
    // `analyze(ch, { ...scenario, target: enchantTarget, health: ... , potencyPct, pierce })` (`:1460`).
    let mut scenario = scenario_of(&ch, values, &values.traits, &target);
    // `scenarioOf` carries `weapon: values.theory ? undefined : weaponOverride(values)`; the branch overwrites only the
    // target, health, potency and pierce, so a save's `--weapon` still prices the weapon DPS line (`:559`).
    if !values.theory {
        if let Some((tpl, mat)) = values.weapon {
            scenario.set("weapon", synthetic_weapon(&Num(tpl), &Num(mat), values.rri));
        }
    }
    scenario.set("target", enchant_target.clone());
    scenario.set(
        "health",
        Num(if enchant_target.get("isBoss").truthy() {
            enchant_target.get("maxHealth").to_number()
        } else {
            0.0
        }),
    );
    scenario.set("potencyPct", Num(values.num("potency", 0.0)));
    scenario.set("pierce", Num(values.num("pierce", 0.0)));
    let card = analyze(&ch, &scenario, &book).to_value();
    let item = ch.get("weapon");
    if values.json {
        return Ok(format!(
            "{}\n",
            json(&enchant::document(item, &strike, &card))
        ));
    }
    Ok(enchant::text(&ch, item, &strike, &card))
}
