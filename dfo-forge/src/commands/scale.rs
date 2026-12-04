//! `dfo-forge scale`: one channel's DPS curve (text `printScale` or the `--json` rows), or `--all`'s
//! current-to-cap summary (`src/cli.js:2128-2203`), plus the range/channel helpers `graph` shares.

use dfo_core::analyze::analyze;
use dfo_core::model_blow::{synthetic_weapon, weapon_of};
use dfo_core::round::{js_max, math_round};
use dfo_core::save::{character_label, live_stat};
use dfo_core::value::Value::*;

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// `STAT_KEYS` (`src/cli.js:464`): the eight attributes `star:` accepts.
pub(crate) const STAT_KEYS: [&str; 8] = [
    "strength",
    "intelligence",
    "willpower",
    "agility",
    "endurance",
    "personality",
    "speed",
    "luck",
];

/// `FIRM_CHANNEL_MAX` (`src/cli.js:465`).
pub(crate) const FIRM_CHANNEL_MAX: f64 = 15.0;

/// `scaleRange` (`src/cli.js:713-722`): `from..=to` in `step` (at least 1) increments, each rounded to two decimals,
/// with the exact `to` appended when the last rounded point did not land on it (a strict `!==`, as the JS does).
///
/// A range the JS cannot price is refused before any point is priced, instead of looping to an OOM: the JS
/// `for (... v += step)` never moves once `v + step == v` (a bound past 2^53) and appends forever, and a
/// legal-looking range can still ask for billions of points.
pub(crate) fn scale_range(values: &Values, current: f64, cap: f64) -> Result<Vec<f64>, CliError> {
    let from = values.nums.get("from").copied().unwrap_or(current);
    let to = values.nums.get("to").copied().unwrap_or(cap);
    let step = js_max(1.0, values.nums.get("step").copied().unwrap_or(10.0));
    let mut out = Vec::new();
    // `!(to >= from)`: a NaN bound fails the check as well, so no point is produced.
    if !matches!(
        to.partial_cmp(&from),
        Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
    ) {
        return Ok(out);
    }
    let mut v = from;
    while v <= to + 1e-9 {
        if out.len() as u64 >= MAX_SCALE_POINTS {
            return Err(usage(format!(
                "the range {}..{} step {} asks for more than {MAX_SCALE_POINTS} points",
                number_to_string(from),
                number_to_string(to),
                number_to_string(step)
            )));
        }
        out.push(math_round(v * 100.0) / 100.0);
        let next = v + step;
        // `v += step` with a step below v's ulp leaves `v` unchanged: the JS appends the same value forever.
        if next == v {
            return Err(usage(format!(
                "the range {}..{} step {} has no next value (the step is below the bound's precision)",
                number_to_string(from),
                number_to_string(to),
                number_to_string(step)
            )));
        }
        v = next;
    }
    if out.last().copied() != Some(to) {
        out.push(to);
    }
    Ok(out)
}

/// The most curve points this prices. A port guard (the JS loops until it runs out of memory); every real curve is
/// several orders of magnitude below it, and one analyze per point keeps a full run bounded in time and memory.
const MAX_SCALE_POINTS: u64 = 1_000_000;

/// `dfo-forge scale` (`src/cli.js:2128-2203`): one channel's DPS curve (text `printScale` or the `--json` rows), or
/// `--all`'s current-to-cap summary. Every point comes from `analyze` over a JSON copy of the character with the one
/// field set, exactly as the JS does; nothing here is a second reading of a rule.
pub(crate) fn scale_command(values: &Values) -> Result<String, CliError> {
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
    // `const weaponId = r?.weapon?.skillId ?? weaponOf(ch.weapon)?.skillId ?? 30`: the resolved descriptor is the
    // scenario's override when there is one, else the character's own weapon (`weaponOf(ch.weapon)`, no RRI).
    let resolved_weapon = if matches!(scenario.get("weapon"), Undefined) {
        weapon_of(&ch.get("weapon").clone(), false)
    } else {
        scenario.get("weapon").clone()
    };
    let weapon_id = match resolved_weapon.get("skillId") {
        Num(n) => *n,
        _ => 30.0,
    };
    // `one(label, kind, id, current, cap)`: the curve, one row per `scaleRange` point.
    let one = |label: &str,
               kind: &str,
               id: &Value,
               current: f64,
               cap: f64|
     -> Result<Vec<ScaleRow>, CliError> {
        let mut rows = Vec::new();
        for value in scale_range(values, current, cap)? {
            let mut c = dfo_core::analyze::json_clone(&ch);
            apply_scale(&mut c, kind, id, value);
            let rr = analyze(&c, &scenario, &book);
            rows.push(ScaleRow {
                label: label.to_owned(),
                value,
                dps: rr.dps,
                capped_dps: rr.capped_dps,
                per_swing: rr.per_swing,
                ttk: rr.ttk,
                dps_min: rr.dps_min,
                dps_max: rr.dps_max,
                capped_dps_min: rr.capped_dps_min,
                capped_dps_max: rr.capped_dps_max,
            });
        }
        Ok(rows)
    };
    if values.all {
        // `addSummary`: price the current and the cap as two whole runs, so the row's DPS pair is the delta.
        let summary_run = |label: &str, current: f64, cap: f64, make: &dyn Fn(&mut Value, f64)| {
            let mut c0 = dfo_core::analyze::json_clone(&ch);
            let mut c1 = dfo_core::analyze::json_clone(&ch);
            make(&mut c0, current);
            make(&mut c1, cap);
            let r0 = analyze(&c0, &scenario, &book);
            let r1 = analyze(&c1, &scenario, &book);
            (
                label.to_owned(),
                format!("{} → {}", number_to_string(current), number_to_string(cap)),
                r0.capped_dps,
                r1.capped_dps - r0.capped_dps,
                r1.per_swing,
                r1.ttk,
            )
        };
        let mut summary: Vec<(String, String, f64, f64, f64, Option<f64>)> = Vec::new();
        for k in [
            "strength",
            "agility",
            "speed",
            "luck",
            "endurance",
            "willpower",
        ] {
            let cur = live_stat(&ch, k);
            let key = Str(k.to_owned());
            summary.push(summary_run(
                &format!("stat {k}"),
                cur,
                100.0,
                &move |c, v| {
                    apply_scale(c, "stat", &key, v);
                },
            ));
        }
        for (label, id) in [("skill weapon", weapon_id), ("skill critical", 34.0)] {
            let cur = ch.get("skills").prop(&Num(id)).num_or(0.0);
            let key = Num(id);
            summary.push(summary_run(label, cur, 200.0, &move |c, v| {
                apply_scale(c, "skill", &key, v);
            }));
        }
        let gear_cur = ch
            .get("_mods")
            .get("skills")
            .prop(&Num(weapon_id))
            .num_or(0.0);
        let key = Num(weapon_id);
        summary.push(summary_run(
            "gear skill",
            gear_cur,
            gear_cur + 100.0,
            &move |c, v| {
                apply_scale(c, "gear", &key, v);
            },
        ));
        let mut out = format!(
            "{}  |  {}{}  |  {}\n",
            character_label(&ch),
            values.core,
            if ch.get("online").truthy() {
                " / online"
            } else {
                " / offline"
            },
            values.target
        );
        let rows: Vec<Vec<String>> = summary
            .iter()
            .map(|(label, values_text, capped, delta, per_swing, ttk)| {
                vec![
                    label.clone(),
                    values_text.clone(),
                    fmt(&Num(*capped)),
                    format!(
                        "{}{}",
                        if *delta >= 0.0 { "+" } else { "" },
                        fmt(&Num(*delta))
                    ),
                    fmt(&Num(*per_swing)),
                    ttk_cell(*ttk),
                ]
            })
            .collect();
        out.push_str(&table(
            &rows,
            &[
                "Channel",
                "Current → cap",
                "Capped DPS now",
                "Δ at cap",
                "Per swing at cap",
                "TTK at cap",
            ],
            &[false, true, true, true, true, true],
        ));
        return Ok(format!("{out}\n"));
    }
    let mut rows: Vec<ScaleRow> = Vec::new();
    if let Some(first) = values.stat.first() {
        if values.stat.len() > 1 {
            return Err(usage(
                "scale accepts one --stat per run; run it once per stat",
            ));
        }
        let k = first.to_lowercase();
        if !STAT_KEYS.contains(&k.as_str()) {
            return Err(usage(format!("unknown stat {k}")));
        }
        rows.extend(one(
            &format!("stat {k}"),
            "stat",
            &Str(k.clone()),
            live_stat(&ch, &k),
            100.0,
        )?);
    } else if let Some(&id) = values.nums.get("skill") {
        if !(0.0..35.0).contains(&id) {
            return Err(usage("--skill expects a skill id 0..34"));
        }
        let cur = ch.get("skills").prop(&Num(id)).num_or(0.0);
        rows.extend(one(
            &format!("skill {}", number_to_string(id)),
            "skill",
            &Num(id),
            cur,
            200.0,
        )?);
    } else if let Some(&id) = values.nums.get("gear-skill") {
        if !(0.0..35.0).contains(&id) {
            return Err(usage("--gear-skill expects a skill id 0..34"));
        }
        let cur = ch.get("_mods").get("skills").prop(&Num(id)).num_or(0.0);
        rows.extend(one(
            &format!("gear skill {}", number_to_string(id)),
            "gear",
            &Num(id),
            cur,
            cur + 100.0,
        )?);
    } else {
        return Err(usage(
            "scale needs --stat <name>, --skill <id>, --gear-skill <id>, or --all",
        ));
    }
    if values.json {
        let arr = Arr(rows
            .iter()
            .map(|r| {
                obj([
                    ("label", Str(r.label.clone())),
                    ("value", Num(r.value)),
                    ("dps", Num(r.dps)),
                    ("dpsMin", Num(r.dps_min)),
                    ("dpsMax", Num(r.dps_max)),
                    ("cappedDps", Num(r.capped_dps)),
                    ("cappedDpsMin", Num(r.capped_dps_min)),
                    ("cappedDpsMax", Num(r.capped_dps_max)),
                    ("perSwing", Num(r.per_swing)),
                    ("ttk", r.ttk.map_or(Null, Num)),
                ])
            })
            .collect());
        return Ok(format!("{}\n", json(&arr)));
    }
    let mut out = format!(
        "{}  |  target {}  |  {}{}\n",
        character_label(&ch),
        values.target,
        values.core,
        if ch.get("online").truthy() {
            " / online"
        } else {
            " / offline"
        }
    );
    let table_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            vec![
                r.label.clone(),
                number_to_string(r.value),
                fmt(&Num(r.dps)),
                fmt(&Num(r.capped_dps)),
                fmt(&Num(r.per_swing)),
                ttk_cell(r.ttk),
            ]
        })
        .collect();
    out.push_str(&table(
        &table_rows,
        &["Channel", "Value", "DPS", "Capped", "Per swing", "TTK"],
        &[false, true, true, true, true, true],
    ));
    Ok(format!("{out}\n"))
}

/// One `scale` curve row: the JS object `{ label, value, dps, ..., perSwing, ttk }` (`src/cli.js:2152`).
struct ScaleRow {
    label: String,
    value: f64,
    dps: f64,
    dps_min: f64,
    dps_max: f64,
    capped_dps: f64,
    capped_dps_min: f64,
    capped_dps_max: f64,
    per_swing: f64,
    ttk: Option<f64>,
}

/// The `one` body's edit, `src/cli.js:2138-2152`: a JSON copy with one field set. `scale` reaches `stat`, `skill` and
/// `gear`; the JS `one` also has a `star` arm, which only `graph` selects.
fn apply_scale(c: &mut Value, kind: &str, id: &Value, value: f64) {
    match kind {
        "stat" => {
            let mut stats = c.get("stats").clone();
            stats.set(&id.to_js_string(), Num(value));
            c.set("stats", stats);
        }
        "skill" => set_skill(c, &id.to_js_string(), value),
        _ => {
            // `gear`: `_mods.skills[id] = value`, with the two maps created when absent.
            let key = id.to_js_string();
            let mut mods = c.get("_mods").clone();
            if mods.is_nullish() {
                mods = obj([("stats", Obj(vec![])), ("skills", Obj(vec![]))]);
            }
            let mut skills = mods.get("skills").clone();
            if skills.is_nullish() {
                skills = Obj(vec![]);
            }
            skills.set(&key, Num(value));
            mods.set("skills", skills);
            c.set("_mods", mods);
        }
    }
}

/// `ch.skills[id] = value` for a skill id the JS accepts (`Number(idRaw)` in `0..35`). A fractional id is a named
/// property of the array in the JS, which no analysis reads: the write is a no-op there too, so the curve is flat.
pub(crate) fn set_skill(c: &mut Value, id: &str, value: f64) {
    let id = string_to_number(id);
    let mut skills = c.get("skills").clone();
    if let Value::Arr(items) = &mut skills {
        if id.trunc() == id {
            let index = id as usize;
            if items.len() <= index {
                items.resize(index + 1, Undefined);
            }
            items[index] = Num(value);
        }
    }
    c.set("skills", skills);
}
