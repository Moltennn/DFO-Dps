//! `dfo-forge firmament`: plan each `--build` at `--stars`, print the JS card (or the `--json` document), and write
//! the multi-section page from [`crate::firmament::firmament_section`] (`src/cli.js:1390-1441`), plus the card's
//! `Group` cell.
//!
//! The JS also keeps a disk cache (`.cache/firmament-plans.json`) and prints `Firmament plans (N cached, M computed)`;
//! this CLI writes no cache, replans every run, and prints the bare `Firmament plans` line, so it never claims a cache
//! hit it did not have. `--refresh` therefore changes nothing. The page is create-only, as `report`'s is.

use dfo_core::firmament::{build_by_id, build_ids, plan_build};
use dfo_core::firmament_law::FIRMAMENT_NODES;
use dfo_core::value::Value::*;

use crate::*;

/// `dfo-forge firmament` (`src/cli.js:1390-1441`): plan each `--build` at `--stars`, print the JS card (or the `--json`
/// document), and write the multi-section page from [`firmament::firmament_section`] through the shared renderer.
///
/// The JS also keeps a disk cache (`.cache/firmament-plans.json`) and prints `Firmament plans (N cached, M computed)`;
/// this CLI writes no cache, replans every run, and prints the bare `Firmament plans` line, so it never claims a cache
/// hit it did not have (module doc). `--refresh` therefore changes nothing. The page is create-only, as `report`'s is.
pub(crate) fn firmament_command(
    values: &Values,
    out_flag: Option<&str>,
) -> Result<String, CliError> {
    let all: Vec<String> = build_ids().iter().map(|id| id.to_js_string()).collect();
    // `values.build ? String(values.build).split(',').map(trim).filter(Boolean) : buildIds()`; an empty string is falsy
    // in the JS `values.build ?`, so it takes every build, while a whitespace-only value is truthy and splits to none.
    let ids: Vec<String> = match values.build.as_deref() {
        None | Some("") => all.clone(),
        Some(raw) => raw
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect(),
    };
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| build_by_id(&Str((*id).clone())).is_none())
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(usage(format!(
            "unknown firmament build: {} (choose {})",
            unknown.join(", "),
            all.join(", ")
        )));
    }
    // `--stars` is validated as an integer 0..98, so the JS re-clamp here is an identity; absent is 98.
    let stars = values.nums.get("stars").copied().unwrap_or(98.0);
    // The JS `--refresh` drops its disk cache; this CLI keeps none, so it recomputes either way (module doc).
    let plans: Vec<Value> = ids
        .iter()
        .filter_map(|id| build_by_id(&Str(id.clone())))
        .map(|build| plan_build(build, &obj([("stars", Num(stars))])))
        .collect();
    let mut out = String::from("Firmament plans\n");
    if !values.json {
        let rows: Vec<Vec<String>> = plans
            .iter()
            .map(|p| {
                let sum = dfo_core::firmament::plan_summary(p);
                vec![
                    p.get("build").get("name").to_js_string(),
                    p.get("startName").to_js_string(),
                    format!(
                        "{}/{}{}",
                        p.get("stars").to_js_string(),
                        p.get("starBudget").to_js_string(),
                        if p.get("freeStars").truthy() {
                            format!(" (+{} free)", p.get("freeStars").to_js_string())
                        } else {
                            String::new()
                        }
                    ),
                    group_cell(p, &sum),
                    sum.get("counts").get("notable").to_js_string(),
                    sum.get("counts").get("keystone").to_js_string(),
                ]
            })
            .collect();
        out.push_str(&format!(
            "{}\n",
            table(
                &rows,
                &["Build", "Start", "Stars", "Group", "Notables", "Keystones"],
                &[false, false, true, true, true, true]
            )
        ));
    }
    let sections: Vec<graph::Section> = plans.iter().map(firmament::firmament_section).collect();
    let html = graph::multi_graph_page(
        "DFO Firmament trees",
        &format!(
            "The game's own {FIRMAMENT_NODES} stars, {} Stars per build, no Craft points assumed. One deterministic channel-coverage plan per build; keystones are never walked through. The weapons page +Firmament column is the flat channel ceiling, not this allocation.",
            number_to_string(stars)
        ),
        &sections,
    );
    // `path.resolve(values.out === 'dfo-dps-report.html' ? 'firmament.html' : values.out)` (`:1431`).
    let out_path = match out_flag {
        None | Some("dfo-dps-report.html") => "firmament.html".to_owned(),
        Some(name) => name.to_owned(),
    };
    let out_path = probe::normalized(&out_path);
    probe::write_page(&out_path, &html)?;
    if values.json {
        let doc = Arr(plans
            .iter()
            .map(|p| {
                obj([
                    ("build", p.get("build").get("id").clone()),
                    ("name", p.get("build").get("name").clone()),
                    ("start", p.get("tree").get("start").clone()),
                    ("startName", p.get("startName").clone()),
                    ("stars", p.get("stars").clone()),
                    ("budget", p.get("starBudget").clone()),
                    ("freeStars", p.get("freeStars").clone()),
                    ("keys", p.get("tree").get("keys").clone()),
                    ("totals", p.get("totals").clone()),
                ])
            })
            .collect());
        return Ok(format!("{}\n", json(&doc)));
    }
    out.push_str(&format!("firmament page written: {}\n", out_path.display()));
    Ok(out)
}

/// The card's `Group` cell (`src/cli.js:1408`): the blow row for a weapon build, the cast-cost row for a spell build,
/// else the plan's own HP. `s.rows.find(...)?.value ?? 0` is the first row with that key, or 0 when there is none.
fn group_cell(plan: &Value, sum: &Value) -> String {
    let build = plan.get("build");
    let row = |key: &str| -> Value {
        for r in sum.get("rows").items() {
            if r.get("key").is_str(key) {
                return r.get("value").clone();
            }
        }
        Num(0.0)
    };
    if build.get("skill").truthy() {
        format!("{}%", row("blow").to_js_string())
    } else if build.get("school").truthy() {
        format!("{}%", row("castCost").to_js_string())
    } else {
        format!(
            "{} HP",
            number_to_string(plan.get("totals").get("hp").num_or(0.0))
        )
    }
}
