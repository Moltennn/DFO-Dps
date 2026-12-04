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

use dfo_core::generated::theory::THEORY_LEVEL;
use dfo_core::maxprofile::Profiles;
use dfo_core::scenario::{
    CoreRules, EncounterId, GameBuild, Hands, RefFoe, ScenarioSpec, Swing, TargetSpec, Trait,
};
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

/// A validated `--traits` list as the typed values. Every name is checked in `Values::new`, so the
/// filter never drops one on the CLI path; a name that slips through is not a trait of the card.
fn typed_traits(names: &[String]) -> Vec<Trait> {
    names.iter().filter_map(|t| Trait::from_name(t)).collect()
}

pub fn target_of(
    ch: &Value,
    values: &Values,
    traits: &[String],
    health: Option<f64>,
) -> Result<Value, CliError> {
    let requested = values.target.to_lowercase();
    let level = values.num("level", ch.get("level").to_number());
    let traits = typed_traits(traits);
    let spec = match requested.as_str() {
        // The JS remap: for the theory character `armoured` is a reference preset that prices the gate; a save keeps it
        // as the reference foe it names (`src/cli.js:505`).
        "armoured" if values.theory => TargetSpec::Gate {
            level: Some(level),
            players: values.num("players", 1.0),
            blow_x: values.num("blow-x", 1.0),
            health,
            traits,
        },
        "gate" | "breach" | "ruhn" => TargetSpec::Gate {
            level: Some(level),
            players: values.num("players", 1.0),
            blow_x: values.num("blow-x", 1.0),
            health,
            traits,
        },
        "boss" => TargetSpec::Boss {
            level,
            armor: values.num("armor", 0.0),
            health: health.unwrap_or(5000.0),
            traits,
            mobile: None,
        },
        id if EncounterId::from_name(id).is_some() => TargetSpec::Encounter {
            id: EncounterId::from_name(id).expect("the guard names an encounter"),
            level: Some(level),
            players: values.num("players", 1.0),
            traits,
        },
        preset => TargetSpec::Reference {
            preset: RefFoe::from_name(preset).unwrap_or(RefFoe::Tough),
            level: Some(level),
        },
    };
    dfo_core::scenario::target_value(&spec, ch).map_err(usage)
}

pub fn scenario_of(ch: &Value, values: &Values, traits: &[String], target: &Value) -> Value {
    let spec = ScenarioSpec {
        // The target is already built; a placeholder kind is never read by `scenario_value`.
        target: TargetSpec::Reference {
            preset: RefFoe::Tough,
            level: None,
        },
        core: CoreRules::from_name(&values.core),
        game_build: GameBuild::from_name(&values.game_build),
        rri: values.rri,
        traits: typed_traits(traits),
        health: values.num("health", 0.0),
        swing: Swing::from_name(&values.swing).unwrap_or(Swing::Random),
        crit_damage: values.crit_damage,
        passive_on: values.passive_on,
        stacks: values.num("stacks", 5.0),
        rhythm: values.rhythm,
        unaware: values.unaware,
        first_blow: values.first_blow,
        health_share: values.num("health-share", 1.0),
        attacker_health_share: values.num("self-health-share", 1.0),
        backstab_uptime: if values.behind {
            1.0
        } else {
            values.num("backstab", 0.0)
        },
        hands: if values.pair {
            Hands::Pair
        } else if values.dual {
            Hands::Dual
        } else {
            Hands::Main
        },
        bow_spam: values.spam,
        potency_pct: values.num("potency", 0.0),
        pierce: values.num("pierce", 0.0),
    };
    let value = dfo_core::scenario::scenario_value(&spec, target, ch);
    // Both flags at once is not a `Hands` layout, and the CLI accepts it: keep its exact record.
    if values.pair && values.dual {
        let mut both = value;
        both.set("dual", Bool(true));
        both
    } else {
        value
    }
}
