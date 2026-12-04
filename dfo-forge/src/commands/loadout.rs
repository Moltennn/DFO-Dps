//! `dfo-forge loadout` / `dfo-forge real-dps`: the shortlist card or the full real-loadout report
//! (`src/cli.js:636-669` the shortlist card, `:961-1082` the default report).
//!
//! `--shortlist K` reranks the top K eligible deterministic loadouts per target through
//! [`dfo_core::loadout_shortlist`]; without it the command prices every weapon template and hold configuration
//! (`realWeaponLoadouts`) and prints the two terminal cards plus, always, the create-only `loadouts.html` page (or
//! `--out`, with `loadout page written:` in text mode only). `--json` prints the ranking list or the row list.
//! `--uncapped`/`--cap-aware` pick the modes; `--encounter`/`--all-encounters` pick the cap-aware bodies.
//!
//! A shortlist validation failure is a usage error (exit 2), as `isUsageFailure` decides for the JS `RangeError`s.

use dfo_core::encounters::ENCOUNTER_IDS;
use dfo_core::firmament::{build_by_id, build_ids, plan_build};
use dfo_core::maxprofile::Profiles;
use dfo_core::value::string_to_number;
use dfo_core::value::Value::*;

use crate::commands::objective::{safe_integer, sampled_options};
use crate::*;

/// `dfo-forge loadout` / `dfo-forge real-dps` (`src/cli.js:961-1082`): the shortlist card or the full real-loadout report.
///
/// `--shortlist K` reranks the top K eligible deterministic loadouts per target through
/// [`dfo_core::loadout_shortlist`]; without it the command prices every weapon template and hold configuration
/// (`realWeaponLoadouts`) and prints the two terminal cards plus, always, the create-only `loadouts.html` page (or
/// `--out`, with `loadout page written:` in text mode only). `--json` prints the ranking list or the row list with no
/// `enchPlan`. `--uncapped`/`--cap-aware` pick the modes; `--encounter`/`--all-encounters` pick the cap-aware bodies.
///
/// A shortlist validation failure is a usage error (exit 2), as `isUsageFailure` decides for the JS `RangeError`s.
pub(crate) fn loadout_command(values: &Values, out_flag: Option<&str>) -> Result<String, CliError> {
    // `src/cli.js:962`: `values.uncapped ? ['uncapped'] : values['cap-aware'] ? ['cap'] : ['uncapped', 'cap']`.
    let modes: Vec<&str> = if values.uncapped {
        vec!["uncapped"]
    } else if values.cap_aware {
        vec!["cap"]
    } else {
        vec!["uncapped", "cap"]
    };
    // `:963`: every id, or the one requested (already lower-cased and validated).
    let requested: Vec<String> = if values.all_encounters {
        ENCOUNTER_IDS.iter().map(|id| (*id).to_owned()).collect()
    } else {
        vec![values.encounter.clone()]
    };
    // `:969-981`: `Number(values.shortlist)`, and the branch runs when it is non-zero OR the raw text is empty.
    let k = string_to_number(values.shortlist.trim());
    if k != 0.0 || values.shortlist.trim().is_empty() {
        if !safe_integer(k) || k < 1.0 {
            return Err(usage(
                "--shortlist must be a positive integer (0 disables it)",
            ));
        }
        if values.no_carry {
            return Err(usage(
                "--no-carry does not apply to --shortlist: shortlist sampling always uses carry",
            ));
        }
        return loadout_shortlist(values, &modes, &requested, k);
    }
    // `:982-1081`: the full report.
    let book = saves::load_spellbook();
    // One gear-frontier cache for the whole command, as the JS module-level `_frontiers` map is.
    let mut profiles = Profiles::new(&book);
    let uncapped_rows = if modes.contains(&"uncapped") {
        dfo_core::real_build::real_weapon_loadouts_with(
            &["uncapped".to_owned()],
            values.vampire,
            "breach",
            &values.game_build,
            &mut profiles,
        )
        .map_err(usage)?
    } else {
        Vec::new()
    };
    let mut cap_rows: Vec<(&str, Vec<Value>)> = Vec::new();
    if modes.contains(&"cap") {
        for id in &requested {
            let rows = dfo_core::real_build::real_weapon_loadouts_with(
                &["cap".to_owned()],
                values.vampire,
                id,
                &values.game_build,
                &mut profiles,
            )
            .map_err(usage)?;
            let id = ENCOUNTER_IDS
                .iter()
                .find(|e| *e == id)
                .copied()
                .unwrap_or("breach");
            cap_rows.push((id, rows));
        }
    }
    // `:1005`: `rankAll({ sort: 'uncapped' })`, the first three rows per family.
    let ranked = dfo_core::imprints::rank_all(
        &obj([
            ("sort", Str("uncapped".to_owned())),
            ("gameBuild", Str(values.game_build.clone())),
        ]),
        &mut profiles,
    )
    .map_err(usage)?;
    let imprint_rows: Vec<Value> = ranked
        .items()
        .iter()
        .flat_map(|f| {
            f.get("rows")
                .items()
                .iter()
                .take(3)
                .map(|r| {
                    obj([
                        ("family", f.get("name").clone()),
                        ("power", r.get("power").get("name").clone()),
                        ("weapon", r.get("weapon").clone()),
                        ("carriedBoss", r.get("baseDps").clone()),
                        ("carriedUncapped", r.get("uncappedDps").clone()),
                    ])
                })
                .collect::<Vec<_>>()
        })
        .collect();
    // `:1006-1011`: every build's plan summary row.
    let plans: Vec<Value> = build_ids()
        .iter()
        .filter_map(build_by_id)
        .map(|build| plan_build(build, &obj([])))
        .collect();
    let plan_table = loadout::plan_rows(&plans);
    // `path.resolve(values.out === 'dfo-dps-report.html' ? 'loadouts.html' : values.out)`.
    let out = match out_flag {
        None | Some("dfo-dps-report.html") => "loadouts.html".to_owned(),
        Some(name) => name.to_owned(),
    };
    let out = probe::normalized(&out);
    let page = loadout::report_page(&uncapped_rows, &cap_rows, &imprint_rows, plan_table.items());
    probe::write_page(&out, &page)?;
    let mut all_rows: Vec<Value> = uncapped_rows.clone();
    for (_, rows) in &cap_rows {
        all_rows.extend(rows.iter().cloned());
    }
    if values.json {
        return Ok(format!("{}\n", json(&loadout::report_document(&all_rows))));
    }
    Ok(format!(
        "{}loadout page written: {}\n",
        loadout::report_text(&uncapped_rows, &cap_rows),
        out.display()
    ))
}

/// `printLoadoutShortlist` (`src/cli.js:636-669`): one `shortlistLoadouts` per mode (and per encounter for a cap mode),
/// in the JS order, then the card or its document.
fn loadout_shortlist(
    values: &Values,
    modes: &[&str],
    requested: &[String],
    k: f64,
) -> Result<String, CliError> {
    // `src/cli.js:637-639`: one `--objective` needs one shortlist mode.
    if values.objective.is_some() && modes.len() > 1 {
        return Err(usage(
            "--objective requires one shortlist mode: --uncapped for stochastic-ttk or kill-probability; --cap-aware for stochastic-relay",
        ));
    }
    let sampling = sampled_options(values)?;
    let book = saves::load_spellbook();
    let health = values.nums.get("health").copied().map(Num).unwrap_or(Null);
    let mut rankings: Vec<Value> = Vec::new();
    let mut profiles = Profiles::new(&book);
    for mode in modes {
        let encounters: Vec<Option<&str>> = if *mode == "cap" {
            requested.iter().map(|e| Some(e.as_str())).collect()
        } else {
            vec![None]
        };
        for encounter in encounters {
            let opts = obj([
                ("k", Num(k)),
                ("mode", Str((*mode).to_owned())),
                (
                    "encounter",
                    encounter.map_or(Undefined, |e| Str(e.to_owned())),
                ),
                ("vampire", Bool(values.vampire)),
                (
                    "objective",
                    values
                        .objective
                        .as_deref()
                        .map_or(Undefined, |o| Str(o.to_owned())),
                ),
                ("trials", Num(sampling.trials)),
                ("seed", Num(sampling.seed)),
                ("maxSeconds", Num(sampling.max_seconds)),
                ("maxBlows", Num(sampling.max_blows)),
                ("health", health.clone()),
                ("gameBuild", Str(values.game_build.clone())),
            ]);
            rankings.push(
                dfo_core::loadout_shortlist::shortlist_loadouts_with(
                    &dfo_core::loadout_shortlist::ShortlistOpts::from_value(&opts),
                    &mut profiles,
                )
                .map_err(shortlist_error)?,
            );
        }
    }
    if values.json {
        return Ok(format!(
            "{}\n",
            json(&loadout::shortlist_document(&rankings, values.samples))
        ));
    }
    Ok(loadout::shortlist_text(
        &rankings,
        sampling.trials,
        sampling.max_seconds,
    ))
}

/// The shortlist guards as `isUsageFailure` reads them (`src/usageError.js`): a `RangeError` is bad input (exit 2), and
/// the mode/objective guard is named there too; every other message keeps its crash exit 1.
fn shortlist_error(message: String) -> CliError {
    let usage_failure = message.starts_with("(uncapped|cap) shortlist: choose ")
        || message.starts_with("uncapped shortlist: choose ")
        || message.starts_with("cap shortlist: choose ")
        || message.starts_with("--shortlist")
        || message.starts_with("--trials")
        || message.starts_with("--health")
        || message.starts_with("unknown shortlist mode");
    CliError {
        message,
        code: if usage_failure { 2 } else { 1 },
    }
}
