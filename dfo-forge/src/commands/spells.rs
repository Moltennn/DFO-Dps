//! `dfo-forge spells`: every standard damage spell as the `DFO spell ceiling` page, or its `--json` list
//! (`src/cli.js:1480-1514`). The renderer is [`crate::spells_report`]; this owns the branch's pool merge, empty-list
//! line, page name and the create-only write.
//!
//! The pool is `[...standard.values(), ...known.filter((sp) => !standard.has(sp.index))]`: the standard book's own
//! order, then the save's custom records (its stock indices resolve to the same book records and are dropped). Unlike
//! the singular command, `--list`/`--all-spells`/`--spell` do not apply: their flags stay accepted (the shared allowlist)
//! and are ignored exactly as the JS ignores them here.

use dfo_core::spells::resolve_spells;

use crate::commands::spell::{spell_target_and_opts, theory_caster};
use crate::scenario::character;
use crate::*;

/// `dfo-forge spells` (`src/cli.js:1480-1514`): every standard damage spell as the `DFO spell ceiling` page, or its
/// `--json` list. The renderer is [`spells_report`]; this owns the branch's pool merge, empty-list line, page name and
/// the create-only write.
///
/// The pool is `[...standard.values(), ...known.filter((sp) => !standard.has(sp.index))]`: the standard book's own
/// order, then the save's custom records (its stock indices resolve to the same book records and are dropped). Unlike
/// the singular command, `--list`/`--all-spells`/`--spell` do not apply: their flags stay accepted (the shared allowlist)
/// and are ignored exactly as the JS ignores them here.
pub(crate) fn spells_command(values: &Values, out_flag: Option<&str>) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    // `src/cli.js:1481`: the theory caster tweak, the same one the singular branch applies.
    let ch = if values.theory { theory_caster(ch) } else { ch };
    // `standardSpells(values.data ?? undefined)`: a resolvable launcher config wins over `--data`, as on `spell`.
    let data_book = saves::standard_spells(values.data.as_deref());
    let known: Vec<Value> = resolve_spells(ch.get("spells"), &data_book)
        .into_iter()
        .cloned()
        .collect();
    let pool = spells_report::pool(&data_book, &known);
    let (spell_target, opts) = spell_target_and_opts(values, &ch)?;
    let seconds = values.num("seconds", 30.0);
    let potency = values.num("potency", 0.0);
    let pierce = values.num("pierce", 0.0);
    let list = spells_report::ranked(&pool, &ch, &spell_target, &opts, seconds);
    // `if (!list.length) { console.log('No standard damage spells found. Check --data / ARENA2.'); return; }`: before
    // any page is built, exit 0. The line is a plain `console.log`, so it prints under `--json` too, and no page exists.
    if list.is_empty() {
        return Ok("No standard damage spells found. Check --data / ARENA2.\n".to_owned());
    }
    // `path.resolve(values.out === 'dfo-dps-report.html' ? 'spells.html' : values.out)` (`:1509`).
    let out = match out_flag {
        None | Some("dfo-dps-report.html") => "spells.html".to_owned(),
        Some(name) => name.to_owned(),
    };
    let out = probe::normalized(&out);
    let html = spells_report::page(&ch, &list, &spell_target, seconds, potency, pierce);
    probe::write_page(&out, &html)?;
    if values.json {
        return Ok(format!("{}\n", json(&spells_report::document(&list))));
    }
    Ok(format!("spells page written: {}\n", out.display()))
}
