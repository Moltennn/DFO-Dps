//! The character, target and scenario every command prices: `loadCharacter`, `targetOf` and `scenarioOf` of
//! `src/cli.js:401-563`, plus the three helpers only they use.
//!
//! The save is read-only (`loadCharacter` drops the document after `character_from_save` builds the character), and
//! every rule is `dfo-core`'s: this module only assembles the two `Value` records the core reads.
//!
//! Self-contained for the later lift into `dfo-core`: nothing here parses arguments, formats output or writes a file.
//! Two CLI-shaped names are still in the signatures and are what that step replaces: `Values` (the already-resolved
//! option record the CLI hands over - a plain struct, but flag-named) and `CliError` (for the usage errors
//! `boss_target` and `theory_character` raise). `obj` is the local `Value` object builder.

use dfo_core::analyze::{boss_target, gate_target, reference_foe};
use dfo_core::encounters::{encounter_by_id, encounter_target};
use dfo_core::generated::theory::THEORY_LEVEL;
use dfo_core::maxprofile::Profiles;
use dfo_core::spells::Spellbook;
use dfo_core::theory::theory_character;
use dfo_core::value::{Value, Value::*};

use crate::saves;
use crate::{obj, usage, CliError, Values};

/// `loadCharacter` (`src/cli.js:401-449`): the level-45 theory character with `--theory`, otherwise the character the
/// imported save describes. The save is read-only and dropped after the character is built (Forge is not a save editor).
pub fn character(values: &Values, book: &Spellbook) -> Result<Value, CliError> {
    if !values.theory {
        // The string-`_mods` refusal lives in `saves::load_save`, so this path and `doctor` both get it.
        let (entry, save) =
            saves::load_save(values.save.as_deref().unwrap_or("")).map_err(usage)?;
        let martial = match values.passive.as_deref() {
            Some("none") => Null,
            Some(path) => Str(path.to_owned()),
            None => Undefined,
        };
        let ch = dfo_core::save::character_from_save(
            &save,
            &obj([
                ("online", Bool(!values.offline)),
                ("slot", Str(entry.slot)),
                ("file", Str(entry.file.to_string_lossy().into_owned())),
                ("martialPath", martial),
            ]),
        );
        let mut ch = if values.bare { bare_character(&ch) } else { ch };
        if values.no_effects {
            ch.set("activeEffects", Arr(vec![]));
        }
        return Ok(set_base_stats(ch, values.base_stats));
    }
    let mut blade = values.blade;
    let mut material = 9.0;
    if let Some((tpl, mat)) = values.weapon {
        blade = tpl;
        material = mat;
    }
    // The legal budget is picked at the caller's build: under 14631 the frontier winner can move (a flat add favours
    // weapon-skill points over Critical Strike), so a 14631 card must wear the 14631 split.
    let legal = Profiles::new(book)
        .legal_gear(
            &Num(blade),
            &obj([("gameBuild", Str(values.game_build.clone()))]),
        )
        .map_err(usage)?;
    let legal_field = |k: &str| legal.get(k).to_number();
    let star_stats = obj_pairs(&values.star_stats);
    let star_skills = obj_pairs(&values.star_skills);
    let star_damage = values
        .star_damage
        .unwrap_or(if values.firmament { 30.0 } else { 0.0 });
    let opts = obj([
        ("level", Num(values.num("level", THEORY_LEVEL))),
        (
            "race",
            Str(values.race.clone().unwrap_or_else(|| "darkelf".into())),
        ),
        ("blade", Num(blade)),
        ("material", Num(material)),
        (
            "gearLB",
            Num(values
                .nums
                .get("gear-lb")
                .copied()
                .unwrap_or_else(|| legal_field("lb"))),
        ),
        (
            "gearCS",
            Num(values
                .nums
                .get("gear-cs")
                .copied()
                .unwrap_or_else(|| legal_field("cs"))),
        ),
        (
            "damagePct",
            Num(values
                .nums
                .get("damage-pct")
                .copied()
                .unwrap_or_else(|| legal_field("dmg"))),
        ),
        ("vampire", Bool(values.vampire)),
        ("starStats", star_stats),
        ("starSkills", star_skills),
        ("starDamage", Num(star_damage)),
    ]);
    // Both builders refuse a bad input with a UsageError in the JS, so this is exit 2.
    let mut ch = theory_character(&opts).map_err(usage)?;
    if values.no_effects {
        ch.set("activeEffects", Arr(vec![]));
    }
    Ok(set_base_stats(ch, values.base_stats))
}

/// `--base-stats`: every one of the eight base attributes.
pub fn set_base_stats(mut ch: Value, base_stats: Option<f64>) -> Value {
    if let Some(v) = base_stats {
        let mut stats = ch.get("stats").clone();
        for k in [
            "strength",
            "intelligence",
            "willpower",
            "agility",
            "endurance",
            "personality",
            "speed",
            "luck",
        ] {
            stats.set(k, Num(v));
        }
        ch.set("stats", stats);
    }
    ch
}

/// `bareCharacter` (`src/cli.js:451-458`): `JSON.parse(JSON.stringify(ch))` with the gear folds, the legendaries and the
/// main-hand affixes stripped.
fn bare_character(ch: &Value) -> Value {
    let mut c = dfo_core::analyze::json_clone(ch);
    let mut mods = Obj(vec![]);
    mods.set("stats", Obj(vec![]));
    mods.set("skills", Obj(vec![]));
    c.set("_mods", mods);
    let mut enchant = Obj(vec![]);
    enchant.set("skillMods", Obj(vec![]));
    enchant.set("chanceToHitMod", Num(0.0));
    c.set("_enchantMods", enchant);
    c.set("legendaries", Arr(vec![]));
    if c.get("weapon").truthy() {
        let mut weapon = c.get("weapon").clone();
        weapon.set("affixes", Arr(vec![]));
        c.set("weapon", weapon);
    }
    c
}

fn obj_pairs(pairs: &[(String, f64)]) -> Value {
    let mut out = Obj(vec![]);
    for (k, v) in pairs {
        out.set(k, Num(*v));
    }
    out
}

pub fn target_of(
    ch: &Value,
    values: &Values,
    traits: &[String],
    health: Option<f64>,
) -> Result<Value, CliError> {
    let requested = values.target.to_lowercase();
    let level = values.num("level", ch.get("level").to_number());
    let trait_list = || Arr(traits.iter().map(|t| Str(t.clone())).collect());
    Ok(match requested.as_str() {
        // The JS remap: for the theory character `armoured` is a reference preset that prices the gate; a save keeps it
        // as the reference foe it names (`src/cli.js:505`).
        "armoured" if values.theory => gate_body(values, traits, level, health),
        "gate" | "breach" | "ruhn" => gate_body(values, traits, level, health),
        "boss" => boss_target(&obj([
            ("level", Num(level)),
            ("armorValue", Num(values.num("armor", 0.0))),
            ("health", Num(health.unwrap_or(5000.0))),
            (
                "traits",
                if traits.is_empty() {
                    Arr(vec![])
                } else {
                    trait_list()
                },
            ),
        ]))
        .map_err(usage)?,
        id if encounter_by_id(&Str(id.to_owned())).is_some() => {
            let mut opts = obj([("players", Num(values.num("players", 1.0)))]);
            if !traits.is_empty() {
                opts.set("traits", trait_list());
            }
            encounter_target(&Str(id.to_owned()), &Num(level), &opts)
        }
        preset => reference_foe(&Num(level), &Str(preset.to_owned())),
    })
}

/// The Breach gate body (`gateTarget`) at the scenario's level and options.
fn gate_body(values: &Values, traits: &[String], level: f64, health: Option<f64>) -> Value {
    let mut opts = obj([
        ("players", Num(values.num("players", 1.0))),
        ("blowX", Num(values.num("blow-x", 1.0))),
    ]);
    if let Some(health) = health {
        opts.set("health", Num(health));
    }
    if !traits.is_empty() {
        opts.set(
            "traits",
            Arr(traits.iter().map(|t| Str(t.clone())).collect()),
        );
    }
    gate_target(&Num(level), &opts)
}

pub fn scenario_of(ch: &Value, values: &Values, traits: &[String], target: &Value) -> Value {
    let health = if target.get("isBoss").truthy() {
        target.get("maxHealth").to_number()
    } else {
        values.num("health", 0.0)
    };
    obj([
        ("target", target.clone()),
        ("core", Str(values.core.to_lowercase())),
        // The shipped build a card is priced under (`src/cli.js:541-546`, `docs/BUILD-14631.md`). `14631` is the live
        // default; only an explicit `14512` selects the vendored cut.
        ("gameBuild", Str(values.game_build.clone())),
        ("rri", Bool(values.rri)),
        (
            "traits",
            if traits.is_empty() {
                Null
            } else {
                Arr(traits.iter().map(|t| Str(t.clone())).collect())
            },
        ),
        ("health", Num(health)),
        ("swing", Str(values.swing.clone())),
        ("critDamage", Bool(values.crit_damage)),
        ("passiveOn", Bool(values.passive_on)),
        ("stacks", Num(values.num("stacks", 5.0))),
        ("rhythm", Bool(values.rhythm)),
        ("unaware", Bool(values.unaware)),
        ("firstBlow", Bool(values.first_blow)),
        ("healthShare", Num(values.num("health-share", 1.0))),
        (
            "attackerHealthShare",
            Num(values.num("self-health-share", 1.0)),
        ),
        (
            "backstabUptime",
            Num(if values.behind {
                1.0
            } else {
                values.num("backstab", 0.0)
            }),
        ),
        (
            "firmamentDamagePct",
            Num(ch.get("firmamentDamagePct").finite_or(0.0)),
        ),
        ("pair", Bool(values.pair)),
        ("dual", Bool(values.dual)),
        ("bowSpam", Bool(values.spam)),
        ("potencyPct", Num(values.num("potency", 0.0))),
        ("pierce", Num(values.num("pierce", 0.0))),
    ])
}
