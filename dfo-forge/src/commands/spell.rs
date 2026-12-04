//! `dfo-forge spell`: one spell's rotation card, the `--list` spellbook table, or the `--all-spells` price table,
//! text or `--json` (`src/cli.js:1516-1599`). The renderers ([`crate::spell`]) own the strings and documents; this owns
//! the branch's pool resolution, pricing, selection, empty-book line and the theory caster tweak.
//!
//! The book is `standardSpells(values.data ?? undefined)` as one fresh JS process observes it: the module cache is
//! already warm from `loadCharacter`'s `legalGear` and the pre-branch `analyze`, so a resolvable launcher config wins
//! over `--data` ([`crate::saves::standard_spells`]). `resolveSpells(ch.spells, standard)` then takes the save's
//! indices and custom records, and `pool = values.standard ? standardList : (known.length ? known : standardList)`.
//!
//! Ordinals are faithful to the JS branch: `--list` returns before `--all-spells`, `--all-spells` prints its table even
//! under `--json` (that branch uses `console.log`, not `textOut`), and the empty-book line fires only when neither
//! `--spell` nor `--standard` is given. A `--standard` run with no matching record has no `priced[0]`, which the JS
//! destructuring turns into a crash (exit 1); that is reproduced rather than papered over, with the message line only.

use dfo_core::analyze::gate_target;
use dfo_core::spells::resolve_spells;
use dfo_core::value::{Value, Value::*};

use crate::scenario::{character, target_of};
use crate::*;

/// `dfo-forge spell` (`src/cli.js:1516-1599`): one spell's rotation card, the `--list` spellbook table, or the
/// `--all-spells` price table, text or `--json`. The renderers own the strings and documents; this owns the branch's
/// pool resolution, pricing, selection, empty-book line and the theory caster tweak.
///
/// The book is `standardSpells(values.data ?? undefined)` as one fresh JS process observes it: the module cache is
/// already warm from `loadCharacter`'s `legalGear` and the pre-branch `analyze`, so a resolvable launcher config wins
/// over `--data` ([`saves::standard_spells`]). `resolveSpells(ch.spells, standard)` then takes the save's indices and
/// custom records, and `pool = values.standard ? standardList : (known.length ? known : standardList)`.
///
/// Ordinals are faithful to the JS branch: `--list` returns before `--all-spells`, `--all-spells` prints its table even
/// under `--json` (that branch uses `console.log`, not `textOut`), and the empty-book line fires only when neither
/// `--spell` nor `--standard` is given. A `--standard` run with no matching record has no `priced[0]`, which the JS
/// destructuring turns into a crash (exit 1); that is reproduced rather than papered over, with the message line only
/// (V8's frames are not reproduced, as `objective`'s engine refusals are not).
pub(crate) fn spell_command(values: &Values) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    // `src/cli.js:1517`: the theory caster tweak, inside the branch (so a save is untouched).
    let ch = if values.theory { theory_caster(ch) } else { ch };
    // `standardSpells(values.data ?? undefined)`: the module cache is already warm from the pre-branch analysis, so a
    // resolvable launcher config wins over `--data` (see [`saves::standard_spells`]).
    let data_book = saves::standard_spells(values.data.as_deref());
    let standard_list: Vec<Value> = data_book
        .entries()
        .iter()
        .map(|(_, sp)| sp.clone())
        .collect();
    let known: Vec<Value> = resolve_spells(ch.get("spells"), &data_book)
        .into_iter()
        .cloned()
        .collect();
    let pool: Vec<Value> = if values.standard || known.is_empty() {
        standard_list.clone()
    } else {
        known
    };
    // `searchPool = values.spell != null ? [...pool, ...standardList.filter(...)] : pool`: the pool's records keep
    // their place, then every standard record the pool does not already carry by index.
    let search_pool: Vec<Value> = match values.spell_query {
        Some(_) => {
            let mut search = pool.clone();
            search.extend(
                standard_list
                    .iter()
                    .filter(|sp| {
                        !pool
                            .iter()
                            .any(|p| p.get("index").strict_eq(sp.get("index")))
                    })
                    .cloned(),
            );
            search
        }
        None => pool.clone(),
    };
    // `spellTarget = values.target === 'armoured' ? gateTarget(level, { traits }) : target` (`:1527`): the RAW flag,
    // and `traits` is the array itself, even empty, so no relay traits are substituted (`?? ` only replaces nullish).
    let (spell_target, opts) = spell_target_and_opts(values, &ch)?;
    let priced = crate::spell::price_pool(&pool, &ch, &spell_target, &opts);
    let search_priced = crate::spell::price_search(&search_pool, &ch, &spell_target, &opts);
    // `if (!priced.length && values.spell == null && !values.standard)` (`:1546-1549`): the `--spell` and `--standard`
    // flags are part of the test.
    if priced.is_empty() && values.spell_query.is_none() && !values.standard {
        return Ok(
            "No damaging spells in the spellbook. Pass --spell <index|name> or --standard.\n"
                .to_owned(),
        );
    }
    if values.list {
        return Ok(crate::spell::text(&ch, &pool, &spell_target, &opts));
    }
    if values.all_spells {
        return Ok(all_spells_output(&priced, values.json));
    }
    let chosen = crate::spell::select(&priced, &search_priced, values.spell_query.as_deref()).ok_or_else(|| {
        match values.spell_query.as_deref() {
            Some(query) => usage(format!(
                "spell \"{query}\" not found in the resolved spellbook"
            )),
            // The JS `const { sp } = chosen` on `priced[0]` undefined: a crash, exit 1.
            None => CliError {
                message: "TypeError: Cannot destructure property 'sp' of 'chosen' as it is undefined."
                    .to_owned(),
                code: 1,
            },
        }
    })?;
    let mut rotation_opts = opts.clone();
    rotation_opts.set("seconds", Num(values.num("seconds", 30.0)));
    let r = dfo_core::spells::spell_rotation(&chosen.sp, &ch, &spell_target, &rotation_opts);
    if values.json {
        return Ok(format!(
            "{}\n",
            json(&crate::spell::rotation_document(&chosen.sp, &r))
        ));
    }
    Ok(crate::spell::rotation_text(
        &ch,
        &chosen.sp,
        &r,
        &values.target,
        &spell_target,
    ))
}

/// `spell --all-spells`' output (`src/cli.js:1591`): a TEXT table, then (under `--json`) the document. The table can carry
/// a control byte from a spell name, so it is control-stripped; the appended JSON document must stay byte-identical, so it
/// is NOT stripped. A single `printed(json, ..)` at the boundary would let the table's escape byte through.
pub(crate) fn all_spells_output(priced: &[crate::spell::Priced], json: bool) -> String {
    let mut out = for_terminal(&crate::spell::all_spells_text(priced));
    if json {
        out.push_str(&format!(
            "{}\n",
            crate::json(&crate::spell::all_spells_document(priced))
        ));
    }
    out
}

/// `--target armoured` is the Breach gate (not the reference foe `target_of` prices), `traits` is the array itself even
/// when empty, and the branch's `opts` carries the resolved level. The singular and plural branches build the same two
/// records, field for field, so they share one reader.
pub(crate) fn spell_target_and_opts(
    values: &Values,
    ch: &Value,
) -> Result<(Value, Value), CliError> {
    let level = values.num("level", ch.get("level").to_number());
    let spell_target = if values.target == "armoured" {
        let mut opts = Obj(vec![]);
        opts.set(
            "traits",
            Arr(values.traits.iter().map(|t| Str(t.clone())).collect()),
        );
        gate_target(&Num(level), &opts)
    } else {
        target_of(
            ch,
            values,
            &values.traits,
            values.nums.get("health").copied(),
        )?
    };
    // The branch's `opts` (`:1528-1538`), in the JS key order.
    let mut opts = obj([
        ("level", Num(level)),
        ("online", Bool(!ch.get("online").strict_eq(&Bool(false)))),
        ("potencyPct", Num(values.num("potency", 0.0))),
        ("pierce", Num(values.num("pierce", 0.0))),
        ("castSpeedPct", Num(values.num("cast-speed", 0.0))),
        ("manaSolved", Bool(!values.mana_limit)),
        (
            "health",
            Num(if spell_target.get("isBoss").truthy() {
                spell_target.get("maxHealth").to_number()
            } else {
                0.0
            }),
        ),
        (
            "traits",
            Arr(spell_target.get("bossTraits").items().to_vec()),
        ),
    ]);
    if let Some(magicka) = values.nums.get("magicka") {
        opts.set("magicka", Num(*magicka));
    }
    Ok((spell_target, opts))
}

/// `src/cli.js:1517`: the theory caster the `spell`/`spells` branches build - Destruction 200 and mastered, a spell
/// point pool (falling back to `floor(intelligence * 3)` when it has none), and the name the card prints.
pub(crate) fn theory_caster(mut ch: Value) -> Value {
    let mut skills = Arr(ch.get("skills").items().to_vec());
    if let Value::Arr(items) = &mut skills {
        while items.len() <= 22 {
            items.push(Num(0.0));
        }
        items[22] = Num(200.0);
    }
    ch.set("skills", skills);
    // `[...new Set([...(ch.masteredSkills ?? []), 22])]`: append if absent, same-value-zero, keeping the saved order.
    let mut mastered = ch.get("masteredSkills").items().to_vec();
    if !mastered.iter().any(|v| v.strict_eq(&Num(22.0))) {
        mastered.push(Num(22.0));
    }
    ch.set("masteredSkills", Arr(mastered));
    // `ch.maxMagicka || Math.floor((ch.stats.intelligence ?? 100) * 3)`: a falsy pool (0/NaN) takes the fallback.
    if !ch.get("maxMagicka").truthy() {
        ch.set(
            "maxMagicka",
            Num((ch.get("stats").get("intelligence").num_or(100.0) * 3.0).floor()),
        );
    }
    ch.set("name", Str("Level 45 theory caster".to_owned()));
    ch
}
