//! Import from a save: read-only, one-way, and no bytes retained.
//!
//! The acceptance rule is parity: a build produced from a save must price like the save's own character. This
//! module calls [`crate::save::character_from_save`] (the same normalization the CLI uses), lifts each worn
//! record into a typed [`ItemSpec`] with `origin: Imported`, and then drops the document. It also reads the
//! sidebar's [`crate::sidebar::import_save`] for the typed vitals and the Firmament read
//! ([`crate::forge::decode_saved_firmament`]) for a saved allocation.
//!
//! What an import cannot carry is listed in [`ImportReport::dropped`]: active effects (they move numbers, so the
//! build prices the permanent character — design Q3), spells, the unworn bag unless `stash`, an offline
//! `_mods` (re-folded from gear, warned when it differs), item fields no battle reads, slot/file metadata,
//! Renown (not in a save), the game build (set to the default), and the Firmament (`Sky::Unknown` when the save
//! has no allocation field, because the field name is a guess).

use std::collections::BTreeMap;

use crate::build::{
    Build, CareerField, CareerRecord, CharacterSpec, Enchantment, FirmamentSpec, Gear, Gender,
    ItemSpec, Line, Origin, Param, RaceId, Rarity, SavedVitals, Sky, Slot,
};
use crate::forge::{decode_saved_firmament, SavedFirmament};
use crate::model_blow::DEFAULT_GAME_BUILD;
use crate::scenario::ScenarioSpec;
use crate::value::Value::{self, Arr, Bool, Num, Obj, Str, Undefined};

/// Options for [`import_save`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOpts {
    /// Whether the save is a live (online) character. Only `false` turns the online terms off, as the CLI does.
    pub online: bool,
    /// A martial path to override the save's own (the CLI's `--path`).
    pub martial_path: Option<String>,
    /// Keep the unworn bag in [`Build::stash`] (file-only; never shared).
    pub stash: bool,
}

impl Default for ImportOpts {
    fn default() -> ImportOpts {
        ImportOpts {
            online: true,
            martial_path: None,
            stash: false,
        }
    }
}

/// What an import kept, dropped and warned about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportReport {
    /// One line per field the build does not carry, in the design's order.
    pub dropped: Vec<String>,
    /// Non-fatal notes (an offline `_mods` re-fold that differs, an item that fails the strict spec).
    pub warnings: Vec<String>,
    /// How many worn pieces were imported.
    pub pieces: usize,
}

/// A save import: the build and its report.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub build: Build,
    pub report: ImportReport,
}

/// Why a save cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportFault {
    /// The document is not an object.
    NotASave,
    /// The save's race is not one of the eight the model knows.
    UnknownRace(u8),
}

impl ImportFault {
    pub fn message(&self) -> String {
        match self {
            ImportFault::NotASave => "the document is not a save".to_owned(),
            ImportFault::UnknownRace(id) => format!("no race {id}"), // model knows 1..=8
        }
    }
}

/// Import a save. Never mutates the document; the returned build is a new value.
pub fn import_save(save: &Value, opts: &ImportOpts) -> Result<Imported, ImportFault> {
    if !matches!(save, Obj(_)) {
        return Err(ImportFault::NotASave);
    }
    let save_opts = {
        let mut out = Obj(vec![]);
        out.set("online", Bool(opts.online));
        out.set(
            "martialPath",
            opts.martial_path
                .as_deref()
                .map_or(Undefined, |p| Str(p.to_owned())),
        );
        out
    };
    let ch = crate::save::character_from_save(save, &save_opts);
    let facts = crate::sidebar::import_save(save, &ch);

    let mut report = ImportReport::default();
    dropped(&mut report, opts, save);
    warn_mods_rediff(&ch, save, &mut report);

    let character = import_character(save, &ch, &facts, opts)?;
    let (gear, pieces) = import_gear(&ch, &mut report);
    report.pieces = pieces;

    let firmament = match decode_saved_firmament(save) {
        SavedFirmament::Tree(tree) => FirmamentSpec {
            sky: Sky::Tree(tree),
            preset: default_preset(&gear),
            budget: None,
        },
        // Absent or empty: the field name is a guess, so the sky is unknown (never "no stars").
        SavedFirmament::Absent | SavedFirmament::EmptyTree => FirmamentSpec {
            sky: Sky::Unknown,
            preset: default_preset(&gear),
            budget: None,
        },
    };

    let stash = if opts.stash {
        import_stash(&ch)
    } else {
        Vec::new()
    };

    // The hand layout follows what is worn: an off-hand *weapon* prices as a dual build (the same test
    // `character_from_save` uses for `offWeapon`: `group === 'Weapons'`), else the main hand alone — a shield in
    // the left hand stays `Hands::Main`.
    let mut scenario = ScenarioSpec::theory();
    if gear.slots.get(&Slot::left_hand()).is_some_and(|item| {
        crate::forge_gear::item_group(f64::from(item.template)) == Some("Weapons")
    }) {
        scenario.hands = crate::scenario::Hands::Dual;
    }

    let build = Build {
        // A character's label does not travel with typed data: the build's name stays empty until the user types
        // one, so a share code made from an import carries no save's character name.
        name: String::new(),
        notes: String::new(),
        character,
        gear,
        firmament,
        scenario,
        stash,
    };
    Ok(Imported { build, report })
}

fn dropped(report: &mut ImportReport, opts: &ImportOpts, save: &Value) {
    push_if(
        report,
        "active effects",
        save.get("activeEffects").items().iter().any(Value::truthy),
    );
    push_if(
        report,
        "spells and the readied spell",
        save.get("spells").truthy() || save.get("readiedSpellIndex").truthy(),
    );
    push_if(report, "the unworn inventory", !opts.stash);
    // An offline `_mods` is re-folded from gear; a live save's is rebuilt too. Report it either way.
    push_if(
        report,
        "the save's carried `_mods` (re-folded from gear)",
        save.get("_mods").truthy(),
    );
    report
        .dropped
        .push("item fields no battle reads (value, weight, dye, identification)".to_owned());
    report
        .dropped
        .push("slot and file metadata, apart from the label".to_owned());
    report.dropped.push(
        "the Firmament field when absent (the name is a guess, so the sky is unknown)".to_owned(),
    );
    report.dropped.push("Renown (not in a save)".to_owned());
    report
        .dropped
        .push(format!("the game build (set to {DEFAULT_GAME_BUILD})"));
    // Imprints are a Forge concept no save carries; list them when a worn weapon names any (an unusual record).
    let has_imprints = save
        .get("items")
        .items()
        .iter()
        .any(|it| it.get("imprints").truthy());
    push_if(
        report,
        "weapon imprints (a Forge concept a save does not carry)",
        has_imprints,
    );
}

/// Compare the save's carried `_mods` with the re-folded gear channels and warn when they differ, naming the
/// keys. A live save is rebuilt from `equipSlots`; an offline save's `_mods` is re-folded from `items`.
fn warn_mods_rediff(ch: &Value, save: &Value, report: &mut ImportReport) {
    let carried = save.get("_mods");
    if !carried.truthy() {
        return;
    }
    let refolded = ch.get("_mods");
    for channel in ["stats", "skills"] {
        let saved = carried.get(channel);
        let ours = refolded.get(channel);
        let mut differing = Vec::new();
        collect_diff_keys(saved, ours, "", &mut differing);
        if !differing.is_empty() {
            report.warnings.push(format!(
                "_mods.{channel} re-folded from gear differs from the save at: {}",
                differing.join(", ")
            ));
        }
    }
}

fn collect_diff_keys(a: &Value, b: &Value, prefix: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Obj(_), Obj(_)) => {
            for (key, value) in a.entries() {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                collect_diff_keys(value, b.get(key), &path, out);
            }
        }
        _ => {
            if a.strict_eq(b) {
                return;
            }
            if a.truthy() || b.truthy() {
                out.push(if prefix.is_empty() {
                    "?".to_owned()
                } else {
                    prefix.to_owned()
                });
            }
        }
    }
}

fn push_if(report: &mut ImportReport, what: &str, present: bool) {
    if present {
        report.dropped.push(what.to_owned());
    }
}

fn import_character(
    save: &Value,
    ch: &Value,
    facts: &crate::sidebar::Imported,
    opts: &ImportOpts,
) -> Result<CharacterSpec, ImportFault> {
    let race_id = save.get("raceId").finite_or(0.0) as u8;
    if !(1..=8).contains(&race_id) {
        return Err(ImportFault::UnknownRace(race_id));
    }
    let mut stats = [0.0; 8];
    const STAT_KEYS: [&str; 8] = [
        "strength",
        "intelligence",
        "willpower",
        "agility",
        "endurance",
        "personality",
        "speed",
        "luck",
    ];
    for (i, key) in STAT_KEYS.iter().enumerate() {
        stats[i] = save.get("stats").get(key).finite_or(0.0);
    }
    let mut skills = [0.0; 35];
    for (i, value) in save.get("skills").items().iter().enumerate().take(35) {
        skills[i] = value.finite_or(0.0);
    }
    let mastered = save
        .get("masteredSkills")
        .items()
        .iter()
        .filter_map(|v| match v {
            Num(n) if n.is_finite() && *n >= 0.0 && *n <= 34.0 => Some(*n as u8),
            _ => None,
        })
        .collect();
    let career = import_career(save.get("career"));
    let martial_path = match (&opts.martial_path, save.get("martialPath").as_str()) {
        (Some(path), _) => Some(path.clone()),
        (None, Some(path)) => Some(path.to_owned()),
        (None, None) => None,
    };
    let _ = ch;
    Ok(CharacterSpec {
        level: save.get("level").finite_or(1.0),
        race: RaceId(race_id),
        gender: if save.get("gender").is_str("female") {
            Gender::Female
        } else {
            Gender::Male
        },
        career,
        stats,
        skills,
        master_skills: save.get("masterSkills").strict_eq(&Bool(true)),
        mastered,
        martial_path,
        online: opts.online,
        reflexes: save.get("reflexes").finite_or(2.0),
        vitals: SavedVitals {
            max_health: facts.max_health,
            max_magicka: facts.max_magicka,
            health: facts.health,
            magicka: facts.magicka,
            spell_point_bitfield: facts.spell_point_bitfield,
            hit_points_per_level: facts.hit_points_per_level,
        },
        // Renown is not in a save: unknown, never zero.
        renown: None,
    })
}

fn import_career(career: &Value) -> Option<CareerRecord> {
    if !career.truthy() {
        return None;
    }
    let name = career.get("name").as_str().unwrap_or("Custom").to_owned();
    let mut fields = BTreeMap::new();
    const KEYS: [CareerField; 17] = [
        CareerField::ResistanceFlags,
        CareerField::ImmunityFlags,
        CareerField::LowToleranceFlags,
        CareerField::CriticalWeaknessFlags,
        CareerField::AttackModifierFlags,
        CareerField::WeaponArmorShieldsBitfield,
        CareerField::SpellAbsorptionFlags,
        CareerField::HitPointsPerLevel,
        CareerField::AbilityFlagsAndSpellPointsBitfield,
        CareerField::Strength,
        CareerField::Intelligence,
        CareerField::Willpower,
        CareerField::Agility,
        CareerField::Endurance,
        CareerField::Personality,
        CareerField::Speed,
        CareerField::Luck,
    ];
    for field in KEYS {
        let value = career.get(field.js_key());
        if let Num(n) = value {
            if n.is_finite() {
                fields.insert(field, *n);
            }
        }
    }
    Some(CareerRecord { name, fields })
}

fn import_gear(ch: &Value, report: &mut ImportReport) -> (Gear, usize) {
    let mut gear = Gear::empty();
    let mut pieces = 0;
    for worn in ch.get("worn").items() {
        let slot_num = match worn.get("equipSlot") {
            Num(n) if n.is_finite() && *n >= 0.0 && *n < 27.0 => Some(*n as u8),
            _ => None,
        };
        let Some(slot_num) = slot_num else {
            continue;
        };
        // A template no table knows cannot be minted, so it is dropped with a warning rather than breaking the
        // import: the game minted it, but this port has no row for it.
        let template = worn.get("templateIndex").finite_or(0.0);
        if crate::forge_gear::item_group(template).is_none() {
            report.warnings.push(format!(
                "{}: dropped a piece with unknown template {}",
                worn.get("name").as_str().unwrap_or("a piece"),
                crate::value::number_to_string(template)
            ));
            continue;
        }
        let item = lift_item(worn, report);
        gear.slots.insert(Slot(slot_num), item);
        pieces += 1;
    }
    (gear, pieces)
}

fn import_stash(ch: &Value) -> Vec<ItemSpec> {
    let mut report = ImportReport::default();
    ch.get("items")
        .items()
        .iter()
        .filter(|it| !it.get("equipSlot").truthy())
        .filter(|it| {
            crate::forge_gear::item_group(it.get("templateIndex").finite_or(0.0)).is_some()
        })
        .map(|it| lift_item(it, &mut report))
        .collect()
}

/// Lift a worn record into an `ItemSpec` with `origin: Imported`. A field the game did not write is left at its
/// default; nothing is guessed.
fn lift_item(record: &Value, report: &mut ImportReport) -> ItemSpec {
    let name = record.get("name").as_str().unwrap_or("a piece");
    let template = record.get("templateIndex").finite_or(0.0) as u16;
    let material = record.get("material").finite_or(0.0) as u16;
    let record_id = record.get("legendary").as_str().map(str::to_owned);
    let rarity = if record_id.is_some() {
        Rarity::Legendary
    } else {
        match record.get("rarity").as_str() {
            Some("magic") => Rarity::Magic,
            Some("rare") => Rarity::Rare,
            Some("legendary") => Rarity::Legendary,
            Some("common") => Rarity::Common,
            _ => {
                // The save gives no rarity: infer it from the affix count the game's own tables use, and say so —
                // a guess is a warning, never a silent choice.
                let inferred = match record.get("affixes").items().len() {
                    0 => Rarity::Common,
                    1..=2 => Rarity::Magic,
                    _ => Rarity::Rare,
                };
                report.warnings.push(format!(
                    "{name}: no rarity in the save, inferred {}",
                    match inferred {
                        Rarity::Common => "common",
                        Rarity::Magic => "magic",
                        Rarity::Rare => "rare",
                        Rarity::Legendary => "legendary",
                    }
                ));
                inferred
            }
        }
    };
    let mut lines = Vec::new();
    for affix in record.get("affixes").items() {
        if !crate::loot::valid_affix(affix) {
            // An affix out of the registry is dropped with a warning: the piece is still priced from the rest.
            report.warnings.push(format!(
                "{name}: dropped an affix the registry does not name"
            ));
            continue;
        }
        let Some(kind) = affix
            .get("id")
            .as_str()
            .and_then(crate::build::AffixKind::from_name)
        else {
            continue;
        };
        let param = match affix.get("param") {
            Str(name) => Some(Param::Name(name.clone())),
            Num(id) => Some(Param::Id(*id)),
            _ => None,
        };
        lines.push(Line {
            kind,
            param,
            value: affix.get("value").finite_or(0.0),
        });
    }
    let sockets = match record.get("sockets") {
        Arr(items) => items
            .iter()
            .map(|s| s.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let enchantments = record
        .get("enchantments")
        .items()
        .iter()
        .filter_map(|e| {
            let kind = e.get("type").finite_or(e.get("kind").finite_or(f64::NAN));
            let param = e
                .get("param")
                .finite_or(crate::generated::enchant_data::PARAM_NONE);
            if !kind.is_finite() || !param.is_finite() {
                return None;
            }
            Some(Enchantment {
                kind: kind as i16,
                param: param as i16,
            })
        })
        .collect();
    let condition = match (record.get("currentCondition"), record.get("maxCondition")) {
        (Num(current), Num(max)) if current.is_finite() && max.is_finite() => {
            Some((*current, *max))
        }
        _ => None,
    };
    let name = record.get("name").as_str().map(str::to_owned);
    let imprints = Vec::new();
    ItemSpec {
        template,
        material,
        rarity,
        record: record_id,
        lines,
        sockets,
        enchantments,
        imprints,
        condition,
        name,
        origin: Origin::Imported,
    }
}

/// The Firmament preset an imported character starts from: the weapon's skill family.
fn default_preset(gear: &Gear) -> String {
    let template = gear
        .main_hand()
        .map(|item| f64::from(item.template))
        .unwrap_or(0.0);
    let skill = crate::save::weapon_skill(&Num(template)).unwrap_or(29.0);
    match skill as u8 {
        28 => "shortblade",
        31 => "axe",
        32 => "blunt",
        33 => "bow",
        30 => "fists",
        _ => "longblade",
    }
    .to_owned()
}

/// Re-exported so a caller can read the Firmament decision without importing `forge`.
pub use crate::forge::SavedFirmament as FirmamentRead;
