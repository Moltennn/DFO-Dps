//! `dfo-forge graph`: one curve per `--series`, the JS page, and the `--json` series document
//! (`src/cli.js:2057-2127`). The page goes through `probe`'s create-only writer.

use dfo_core::analyze::analyze;
use dfo_core::model_blow::synthetic_weapon;
use dfo_core::round::js_max;
use dfo_core::save::character_label;
use dfo_core::value::Value::*;

use crate::commands::scale::{scale_range, set_skill, FIRM_CHANNEL_MAX, STAT_KEYS};
use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// One `graph` series as the command builds it: its label and the priced `{ x, y }` points.
struct GraphSeries {
    name: String,
    points: Vec<(f64, f64)>,
}

/// `dfo-forge graph` (`src/cli.js:2057-2127`): one curve per `--series`, the JS page, and the `--json` series document.
/// The page goes through `probe`'s create-only writer: an existing `graph.html` (or `--out`) is refused, never truncated.
pub(crate) fn graph_command(values: &Values, out_flag: Option<&str>) -> Result<String, CliError> {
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
    let spec_text = values
        .series
        .clone()
        .unwrap_or_else(|| "stat:strength,stat:agility".to_owned());
    let specs: Vec<&str> = spec_text
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut series = Vec::new();
    for spec in specs {
        // `const [kindRaw, idRaw] = spec.split(':')`: a third segment is dropped, as the JS destructuring drops it.
        let mut parts = spec.split(':');
        let kind_raw = parts.next().unwrap_or("");
        let id_raw = parts.next();
        let kind = kind_raw.to_lowercase();
        // `if (!idRaw)`: an empty or absent id both take the "needs an attribute name" branch.
        let id_present = id_raw.filter(|s| !s.is_empty());
        let apply = |c: &mut Value, id: &str, value: f64| match kind.as_str() {
            "stat" => {
                let mut stats = c.get("stats").clone();
                stats.set(id, Num(value));
                c.set("stats", stats);
            }
            "skill" => set_skill(c, id, value),
            "star" => {
                let mut mods = c.get("_mods").clone();
                if mods.is_nullish() {
                    mods = obj([("stats", Obj(vec![])), ("skills", Obj(vec![]))]);
                }
                let mut stats = mods.get("stats").clone();
                if stats.is_nullish() {
                    stats = Obj(vec![]);
                }
                stats.set(id, Num(value));
                mods.set("stats", stats);
                let mut stat_max = mods.get("statMax").clone();
                if stat_max.is_nullish() {
                    stat_max = Obj(vec![]);
                }
                stat_max.set(id, Num(js_max(0.0, value)));
                mods.set("statMax", stat_max);
                c.set("_mods", mods);
            }
            _ => {
                let mut mods = c.get("_mods").clone();
                if mods.is_nullish() {
                    mods = obj([("stats", Obj(vec![])), ("skills", Obj(vec![]))]);
                }
                let mut skills = mods.get("skills").clone();
                if skills.is_nullish() {
                    skills = Obj(vec![]);
                }
                skills.set(id, Num(value));
                mods.set("skills", skills);
                c.set("_mods", mods);
            }
        };
        let (id, from, to, label): (String, f64, f64, String) = match kind.as_str() {
            "stat" => {
                let Some(id) = id_present else {
                    return Err(usage(format!(
                        "graph series {spec} needs an attribute name (stat:strength)"
                    )));
                };
                let id = id.to_lowercase();
                (
                    id.clone(),
                    values.nums.get("from").copied().unwrap_or(50.0),
                    values.nums.get("to").copied().unwrap_or(100.0),
                    format!("stat {id}"),
                )
            }
            "skill" | "gear" => {
                let id = skill_id_flag(id_raw)?;
                let current = if kind == "skill" {
                    ch.get("skills").prop(&Num(id)).num_or(0.0)
                } else {
                    ch.get("_mods").get("skills").prop(&Num(id)).num_or(0.0)
                };
                let (def_from, def_to) = if kind == "skill" {
                    (100.0, 200.0)
                } else {
                    (current, current + 100.0)
                };
                let key = number_to_string(id);
                (
                    key.clone(),
                    values.nums.get("from").copied().unwrap_or(def_from),
                    values.nums.get("to").copied().unwrap_or(def_to),
                    format!("{kind} {key}"),
                )
            }
            "star" => {
                let Some(id) = id_present else {
                    return Err(usage(format!(
                        "graph series {spec} needs an attribute name (star:strength)"
                    )));
                };
                let id = id.to_lowercase();
                if !STAT_KEYS.contains(&id.as_str()) {
                    return Err(usage(format!("bad star attribute {id}")));
                }
                (
                    id.clone(),
                    values.nums.get("from").copied().unwrap_or(0.0),
                    values.nums.get("to").copied().unwrap_or(FIRM_CHANNEL_MAX),
                    format!("star {id}"),
                )
            }
            _ => {
                return Err(usage(format!(
                    "graph series must be stat:name, skill:id, gear:id or star:name ({spec})"
                )));
            }
        };
        let mut points = Vec::new();
        for value in scale_range(values, from, to)? {
            let mut c = dfo_core::analyze::json_clone(&ch);
            apply(&mut c, &id, value);
            let r = analyze(&c, &scenario, &book);
            points.push((value, if values.uncapped { r.dps } else { r.capped_dps }));
        }
        series.push(GraphSeries {
            name: label,
            points,
        });
    }
    let title = "DFO DPS - stat curves";
    let mut flags: Vec<String> = Vec::new();
    if values.bare {
        flags.push("bare".into());
    }
    if values.no_effects {
        flags.push("no effects".into());
    }
    if let Some(raw) = &values.base_stats_raw {
        flags.push(format!("base {raw}"));
    }
    flags.push(
        if values.uncapped {
            "uncapped"
        } else {
            "capped"
        }
        .into(),
    );
    let flags = flags.join(", ");
    let health = target.get("health");
    let subtitle = format!(
        "{} | {}{} | {}{} | {flags}",
        character_label(&ch),
        values.core,
        if ch.get("online").truthy() {
            " / online"
        } else {
            " / offline"
        },
        values.target,
        if health.truthy() {
            format!(" {} HP", grouped(target.get("maxHealth")))
        } else {
            String::new()
        }
    );
    let chart_series: Vec<graph::Series> = series
        .iter()
        .map(|s| graph::Series {
            name: s.name.clone(),
            points: s
                .points
                .iter()
                .map(|&(x, y)| graph::Point { x, y })
                .collect(),
        })
        .collect();
    let chart = graph::line_chart(&graph::LineChart::new(
        title,
        "Value",
        if values.uncapped { "DPS" } else { "Capped DPS" },
        chart_series,
    ));
    let html = graph::graph_page(title, &subtitle, &chart);
    // `path.resolve(values.out === 'dfo-dps-report.html' ? 'graph.html' : values.out)` (`:2121`).
    let out = match out_flag {
        None | Some("dfo-dps-report.html") => "graph.html".to_owned(),
        Some(name) => name.to_owned(),
    };
    let out = probe::normalized(&out);
    probe::write_page(&out, &html)?;
    if values.json {
        let doc = Arr(series
            .iter()
            .map(|s| {
                obj([
                    ("name", Str(s.name.clone())),
                    (
                        "points",
                        Arr(s
                            .points
                            .iter()
                            .map(|&(x, y)| obj([("x", Num(x)), ("y", Num(y))]))
                            .collect()),
                    ),
                ])
            })
            .collect());
        return Ok(format!("{}\n", json(&doc)));
    }
    Ok(format!("graph written: {}\n", out.display()))
}

/// `Number(idRaw)` for a `skill:`/`gear:` spec, with the JS's `!(id >= 0 && id < 35)` check and `bad skill id ${idRaw}`
/// message.
/// `Number(idRaw)` for a `skill:`/`gear:` spec, with the JS's `!(id >= 0 && id < 35)` check and `bad skill id ${idRaw}`
/// message. `Number(undefined)` is NaN, so a bare `skill` spec is refused; `skill:` is `Number("")` = 0, a real skill.
fn skill_id_flag(id_raw: Option<&str>) -> Result<f64, CliError> {
    let Some(raw) = id_raw else {
        return Err(usage("bad skill id undefined"));
    };
    let id = string_to_number(raw);
    if !(0.0..35.0).contains(&id) {
        return Err(usage(format!("bad skill id {raw}")));
    }
    Ok(id)
}
