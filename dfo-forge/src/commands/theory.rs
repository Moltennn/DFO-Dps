//! `dfo-forge theory [options]` (`src/cli.js:1806-2054`): the renderer is [`crate::theory::render`]; this command
//! resolves the theory character, its target and the base scenario exactly as the shared load does, and prints the JS
//! `>38%` stderr warning.

use dfo_core::generated::theory::{DEFAULT_BLADE, THEORY_LEVEL};

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// `theory [options]` (`src/cli.js:1806-2054`): the renderer is [`theory::render`]; this command resolves the theory
/// character, its target and the base scenario exactly as the shared load does, and prints the JS `>38%` stderr warning.
pub(crate) fn theory_command(values: &Values) -> Result<String, CliError> {
    // `src/cli.js:1814-1816`: the obsolete-pair note, on stderr before the damage warning and the card.
    if values.obsolete_gear_note {
        eprintln!(
            "note: --gear-lines / --line-points are obsolete; a line is not a budget. Use --gear-lb / --gear-cs in points (the legal maximum is shown below)."
        );
    }
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let target = target_of(
        &ch,
        values,
        &values.traits,
        values.nums.get("health").copied(),
    )?;
    let scenario = scenario_of(&ch, values, &values.traits, &target);
    let blade = ch.get("weapon").get("templateIndex");
    let material = ch.get("weapon").get("material");
    let input = crate::theory::Input {
        level: values.num("level", THEORY_LEVEL),
        race: values.race.clone().unwrap_or_else(|| "darkelf".into()),
        blade: if blade.is_nullish() {
            DEFAULT_BLADE
        } else {
            blade.to_number()
        },
        material: if material.is_nullish() {
            9.0
        } else {
            material.to_number()
        },
        star_stats: values.star_stats.clone(),
        star_skills: values.star_skills.clone(),
        vampire: values.vampire,
        gear: crate::theory::GearFlags {
            lb: values.nums.get("gear-lb").copied(),
            cs: values.nums.get("gear-cs").copied(),
            damage_pct: values.nums.get("damage-pct").copied(),
            star_damage: values
                .star_damage
                .unwrap_or(if values.firmament { 30.0 } else { 0.0 }),
        },
        // `src/cli.js:1918`: the raw typed preset, remapped only for the exact `armoured` spelling.
        target_name: if values.theory && values.target == "armoured" {
            "gate".to_owned()
        } else {
            values.target.clone()
        },
        rri: values.rri,
        game_build: values.game_build.clone(),
        json: values.json,
    };
    let rendered = crate::theory::render(&input, &scenario, &book).map_err(usage)?;
    // `src/cli.js:1817-1819`: the hypothetical damage line's warning, on stderr before the card.
    let damage = input
        .gear
        .damage_pct
        .unwrap_or_else(|| rendered_damage(&rendered));
    if damage > 38.0 {
        eprintln!(
            "WARNING: {}% damage is above every Legendary record's fixed line (the best record carries 38%); this is a hypothetical build.",
            number_to_string(damage)
        );
    }
    if values.json {
        return Ok(format!("{}\n", json(&rendered.document)));
    }
    Ok(rendered.text)
}

/// The resolved damage line the card printed, for the `>38%` warning when `--damage-pct` was absent.
fn rendered_damage(rendered: &theory::Rendered) -> f64 {
    rendered.document.get("character").get("damage").to_number()
}
