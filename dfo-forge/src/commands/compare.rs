//! `dfo-forge compare`: the same build before and after `--stat`/`--weapon`, as a four-column table
//! (`src/cli.js:2277-2304`). The base run drops the scenario's weapon override (it prices the equipped weapon), the
//! changed run applies it.

use dfo_core::analyze::analyze;
use dfo_core::model_blow::synthetic_weapon;
use dfo_core::save::character_label;
use dfo_core::value::{string_to_number, Value, Value::*};

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// `^([a-z]+|\d+)=(-?\d+)$` (the `/i` flag lower-cases the left side): the two `--stat` spellings `compare` accepts.
fn split_stat(text: &str) -> Option<(String, f64)> {
    let (left, right) = text.split_once('=')?;
    let digits_ok = |s: &str| {
        let body = s.strip_prefix('-').unwrap_or(s);
        !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
    };
    if !digits_ok(right) {
        return None;
    }
    let letters = !left.is_empty() && left.chars().all(|c| c.is_ascii_alphabetic());
    let digits = !left.is_empty() && left.chars().all(|c| c.is_ascii_digit());
    if !letters && !digits {
        return None;
    }
    Some((left.to_lowercase(), string_to_number(right)))
}

/// `dfo-forge compare` (`src/cli.js:2277-2304`): the same build before and after `--stat`/`--weapon`, as a four-column
/// table. The base run drops the scenario's weapon override (it prices the equipped weapon), the changed run applies it.
pub(crate) fn compare(values: &Values) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let target = target_of(
        &ch,
        values,
        &values.traits,
        values.nums.get("health").copied(),
    )?;
    let scenario = scenario_of(&ch, values, &values.traits, &target);
    let mut changes: Vec<(String, f64)> = Vec::new();
    for raw in &values.stat {
        let Some((name, value)) = split_stat(raw) else {
            return Err(usage(format!("--stat expects name=value, got {raw}")));
        };
        changes.push((name, value));
    }
    if changes.is_empty() && values.weapon.is_none() {
        return Err(usage(
            "compare needs --stat name=value and/or --weapon template:material",
        ));
    }
    let mut c2 = dfo_core::analyze::json_clone(&ch);
    for (name, value) in changes {
        let mut stats = c2.get("stats").clone();
        // JS `name in ch.stats` counts the inherited `constructor`; any other inherited name has an upper-case letter
        // and cannot pass `^[a-z]+$`, so this one key is the whole difference. Setting it is a no-op for the model.
        if stats.has(&name) || name == "constructor" {
            stats.set(&name, Num(value));
            c2.set("stats", stats);
        } else if name.chars().all(|c| c.is_ascii_digit()) {
            // `ch.skills[Number(name)] = value`: the model reads skill ids 0..34 only (`save.js` `skillValue`,
            // `model.js`), so a smaller array extends to reach one, and a larger id (a JS hole) changes nothing.
            let index = string_to_number(&name) as usize;
            let mut skills = c2.get("skills").clone();
            if let Value::Arr(items) = &mut skills {
                if index < 35 {
                    if items.len() <= index {
                        items.resize(index + 1, Undefined);
                    }
                    items[index] = Num(value);
                }
            }
            c2.set("skills", skills);
        } else {
            return Err(usage(format!(
                "unknown stat \"{name}\" (use strength, agility, speed, luck, endurance, willpower, intelligence, personality, or a skill id)"
            )));
        }
    }
    let w2 = values
        .weapon
        .map(|(tpl, mat)| synthetic_weapon(&Num(tpl), &Num(mat), false))
        .unwrap_or(Undefined);
    // `analyze(ch, { ...scenario, weapon: undefined })`: the base run prices the weapon the character carries (for a
    // save this drops `scenarioOf`'s override), and the changed run applies the `--weapon` override (or none).
    let mut base = scenario.clone();
    base.set("weapon", Undefined);
    let mut changed = scenario.clone();
    changed.set("weapon", w2);
    let r = analyze(&ch, &base, &book);
    let r2 = analyze(&c2, &changed, &book);
    let signed =
        |delta: f64, text: String| format!("{}{}", if delta >= 0.0 { "+" } else { "" }, text);
    let d_dps = r2.dps - r.dps;
    let d_per_swing = r2.per_swing - r.per_swing;
    let d_hit = (r2.hit.get("hit").to_number() - r.hit.get("hit").to_number()) * 100.0;
    let d_crit = (r2.hit.get("crit").get("chance").to_number()
        - r.hit.get("crit").get("chance").to_number())
        * 100.0;
    let d_seconds = r2.cadence.get("seconds").to_number() - r.cadence.get("seconds").to_number();
    let d_capped = r2.capped_dps - r.capped_dps;
    let rows: Vec<Vec<String>> = vec![
        vec![
            "DPS".to_owned(),
            fmt(&Num(r.dps)),
            fmt(&Num(r2.dps)),
            signed(d_dps, fmt(&Num(d_dps))),
        ],
        vec![
            "Per swing".to_owned(),
            fmt(&Num(r.per_swing)),
            fmt(&Num(r2.per_swing)),
            signed(d_per_swing, fmt(&Num(d_per_swing))),
        ],
        vec![
            "Hit".to_owned(),
            pc(&r.hit.get("hit").clone()),
            pc(&r2.hit.get("hit").clone()),
            signed(d_hit, format!("{} pt", fmt(&Num(d_hit)))),
        ],
        vec![
            "Crit".to_owned(),
            pc(r.hit.get("crit").get("chance")),
            pc(r2.hit.get("crit").get("chance")),
            signed(d_crit, format!("{} pt", fmt(&Num(d_crit)))),
        ],
        vec![
            "Swing time".to_owned(),
            format!("{}s", fmt2(&r.cadence.get("seconds").clone())),
            format!("{}s", fmt2(&r2.cadence.get("seconds").clone())),
            signed(d_seconds, format!("{}s", fmt2(&Num(d_seconds)))),
        ],
        vec![
            "Capped DPS".to_owned(),
            fmt(&Num(r.capped_dps)),
            fmt(&Num(r2.capped_dps)),
            signed(d_capped, fmt(&Num(d_capped))),
        ],
    ];
    Ok(format!(
        "{}\n{}\n",
        character_label(&ch),
        table(
            &rows,
            &["Metric", "Before", "After", "Change"],
            &[false, false, false, false]
        )
    ))
}
