//! `dfo-forge imprints`: rank every imprint family (or the one `--family` names) through
//! `dfo_core::imprints::rank_all`, print the JS card or the `--json` rows, and write the page from
//! [`crate::imprints`] (`src/cli.js:1219-1263`), plus that document.
//!
//! The order is resolved exactly as the JS nested ternary: `--uncapped`, then `--cap-aware` (boss), then `--sort`. The
//! rows are the theory max profiles; no save is read. `--family ''` is falsy in the JS `values.family ?`, so it keeps
//! every family rather than raising; an unknown non-empty key is the JS `console.error` + `process.exit(2)`.

use dfo_core::maxprofile::Profiles;
use dfo_core::value::Value::*;

use crate::*;

/// `dfo-forge imprints` (`src/cli.js:1219-1263`): rank every imprint family (or the one `--family` names) through
/// `dfo_core::imprints::rank_all`, print the JS card or the `--json` rows, and write the page from [`imprints`].
///
/// The order is resolved exactly as the JS nested ternary: `--uncapped`, then `--cap-aware` (boss), then `--sort`. The
/// rows are the theory max profiles; no save is read. `--family ''` is falsy in the JS `values.family ?`, so it keeps
/// every family rather than raising; an unknown non-empty key is the JS `console.error` + `process.exit(2)`.
pub(crate) fn imprints_command(
    values: &Values,
    out_flag: Option<&str>,
) -> Result<String, CliError> {
    let family = values
        .family
        .as_deref()
        .filter(|f| !f.is_empty())
        .map(|f| {
            dfo_core::imprints::imprint_family_by_id(&Str(f.to_owned()))
                .map(|found| found.get("key").to_js_string())
                .ok_or_else(|| CliError {
                    message: format!("unknown imprint family: {f}"),
                    code: 2,
                })
        })
        .transpose()?;
    let sort = if values.uncapped {
        "uncapped"
    } else if values.cap_aware {
        "boss"
    } else {
        match values.sort.as_deref() {
            Some("uncapped") => "uncapped",
            Some("conditional") => "conditional",
            _ => "boss",
        }
    };
    let book = saves::load_spellbook();
    let mut profiles = Profiles::new(&book);
    let ranked = dfo_core::imprints::rank_all(
        &obj([
            ("firmament", Bool(values.firmament)),
            ("vampire", Bool(values.vampire)),
            ("sort", Str(sort.to_owned())),
            ("gameBuild", Str(values.game_build.clone())),
        ]),
        &mut profiles,
    )
    .map_err(usage)?;
    let rows = Arr(ranked
        .items()
        .iter()
        .filter(|f| family.as_ref().is_none_or(|key| f.get("key").is_str(key)))
        .cloned()
        .collect());
    // `path.resolve(values.out === 'dfo-dps-report.html' ? 'imprints.html' : values.out)`.
    let out = match out_flag {
        None | Some("dfo-dps-report.html") => "imprints.html".to_owned(),
        Some(name) => name.to_owned(),
    };
    let out = probe::normalized(&out);
    probe::write_page(&out, &imprints::page(&rows, values.firmament, sort))?;
    if values.json {
        return Ok(format!("{}\n", json(&imprints_doc(&rows))));
    }
    Ok(format!(
        "{}imprints page written: {}\n",
        imprints::text(&rows),
        out.display()
    ))
}

/// The JS `--json` document (`src/cli.js:1262`): one record per family, one row per imprint, field for field.
fn imprints_doc(rows: &Value) -> Value {
    let mut families = Vec::new();
    for f in rows.items() {
        let mut list = Vec::new();
        for r in f.get("rows").items() {
            list.push(obj([
                ("id", r.get("id").clone()),
                ("record", r.get("name").clone()),
                ("power", r.get("power").get("name").clone()),
                ("weapon", r.get("weapon").clone()),
                ("baseDps", r.get("baseDps").clone()),
                ("conditionalDps", r.get("conditionalDps").clone()),
                ("uncappedDps", r.get("uncappedDps").clone()),
                ("delta", r.get("delta").clone()),
                ("uncappedDelta", r.get("uncappedDelta").clone()),
                ("triggerDelta", r.get("triggerDelta").clone()),
                ("trigger", r.get("trigger").clone()),
                ("hit", r.get("hit").clone()),
                ("effect", r.get("power").get("brief").clone()),
            ]));
        }
        families.push(obj([
            ("family", f.get("key").clone()),
            ("weapon", f.get("weapon").clone()),
            ("template", f.get("template").clone()),
            ("baseDps", f.get("base").get("carriedCappedDps").clone()),
            ("cardBaseDps", f.get("base").get("cappedDps").clone()),
            ("metric", Str("carried".to_owned())),
            ("rows", Arr(list)),
        ]));
    }
    Arr(families)
}
