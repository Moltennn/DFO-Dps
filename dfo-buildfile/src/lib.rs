//! The DFO Forge build file: the versioned JSON document a GUI opens and saves.
//!
//! The wire document is
//! `{ "format": "dfo-forge-build", "version": 1, "build": { .. } }`, with keys in struct declaration order (serde
//! writes the field order), pretty 2-space indentation, LF line endings and a trailing newline. `dfo-core` stays
//! std-only; this crate is the only place `serde` runs on a build.
//!
//! The reader refuses a document over 1 MiB, refuses unknown fields, checks the version before the body, and
//! refuses a newer version by number. Migrations are pure `vN -> vN+1` functions kept forever; a reader accepts
//! `1..=BUILD_VERSION` and always writes the latest. `BUILD_VERSION` mirrors the share code's `share::VERSION`
//! so the two version numbers never disagree.

use dfo_core::build::{
    Build, CareerField, CareerRecord, CharacterSpec, Enchantment, FirmamentSpec, Gear, Gender,
    Issue, ItemSpec, Line, Origin, Param, RaceId, Rarity, SavedVitals, Sky, Slot, BUILD_SCHEMA,
};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::{
    CoreRules, EncounterId, GameBuild, Hands, RefFoe, ScenarioSpec, Swing, TargetSpec, Trait,
};
use dfo_core::sidebar::Fact;
use serde::{Deserialize, Serialize};

/// The wire format marker.
pub const FORMAT: &str = "dfo-forge-build";
/// The version this crate writes.
pub const BUILD_VERSION: u32 = BUILD_SCHEMA;
/// The reader's cap on a build file.
pub const MAX_FILE: usize = 1024 * 1024;

/// Why a build file cannot be read.
#[derive(Debug, Clone, PartialEq)]
pub enum FileFault {
    /// Not JSON.
    NotJson,
    /// The `format` marker is not [`FORMAT`].
    WrongFormat,
    /// The document is over [`MAX_FILE`] bytes.
    TooLarge,
    /// A version this reader does not know yet.
    NewerVersion { found: u32, supported: u32 },
    /// A version older than the first this reader kept (should be impossible past [`migrate`]).
    UnsupportedVersion(u32),
    /// A schema problem at `path`, in `message`.
    Schema(String, String),
    /// The build parsed but `dfo_core::build::validate` found hard errors.
    Invalid(Vec<Issue>),
}

impl FileFault {
    pub fn message(&self) -> String {
        match self {
            FileFault::NotJson => "the build file is not JSON".to_owned(),
            FileFault::WrongFormat => format!("a build file says \"format\": \"{FORMAT}\""),
            FileFault::TooLarge => format!("a build file is at most {MAX_FILE} bytes"),
            FileFault::NewerVersion { found, supported } => {
                format!(
                    "build file version {found} is newer than this build supports ({supported})"
                )
            }
            FileFault::UnsupportedVersion(v) => {
                format!("no reader migrates build file version {v}")
            }
            FileFault::Schema(path, message) => format!("{path}: {message}"),
            FileFault::Invalid(issues) => issues
                .iter()
                .map(|i| i.message.clone())
                .collect::<Vec<_>>()
                .join("; "),
        }
    }
}

// ─── the document ──────────────────────────────────────────────────

/// A number that prints as an integer when it is one (`45`), else serde_json's shortest round-trip float (`0.25`).
/// Deserialization accepts either form. The design's file format prints integral values without `.0`.
mod num {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::Serialize;
        Integral(*value).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        f64::deserialize(deserializer)
    }

    pub fn serialize_opt<S: Serializer>(
        value: &Option<f64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => serializer.serialize_some(&Integral(*inner)),
            None => serializer.serialize_none(),
        }
    }

    pub fn serialize_vec<S: Serializer>(values: &[f64], serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(values.len()))?;
        for value in values {
            seq.serialize_element(&Integral(*value))?;
        }
        seq.end()
    }

    pub fn serialize_map<S: Serializer>(
        values: &std::collections::BTreeMap<String, f64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(values.len()))?;
        for (key, value) in values {
            map.serialize_entry(key, &Integral(*value))?;
        }
        map.end()
    }

    pub fn serialize_pair<S: Serializer>(
        value: &Option<(f64, f64)>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some((a, b)) => serializer.serialize_some(&(Integral(*a), Integral(*b))),
            None => serializer.serialize_none(),
        }
    }

    /// One number, printed the integral way.
    #[derive(Debug, Clone, Copy)]
    pub struct Integral(pub f64);

    impl serde::Serialize for Integral {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            if self.0.is_finite() && self.0.fract() == 0.0 && self.0.abs() < 9.0e15 {
                serializer.serialize_i64(self.0 as i64)
            } else {
                serializer.serialize_f64(self.0)
            }
        }
    }

    impl<'de> serde::Deserialize<'de> for Integral {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Integral, D::Error> {
            f64::deserialize(deserializer).map(Integral)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    format: String,
    version: u32,
    build: T,
}

/// Write a build as the latest file, canonicalized, pretty 2-space, LF, trailing newline. Refuses a build with a
/// non-finite number (which JSON cannot represent), before any bytes are produced.
pub fn write_build(build: &Build) -> Result<String, FileFault> {
    let canonical = dfo_core::build::canonical(build);
    if let Some(path) = first_non_finite(&canonical) {
        return Err(FileFault::Schema(
            path,
            "a number must be finite to be written".to_owned(),
        ));
    }
    let document = Document {
        format: FORMAT.to_owned(),
        version: BUILD_VERSION,
        build: BuildDto::from_build(&canonical),
    };
    let mut out = serde_json::to_string_pretty(&document)
        .map_err(|e| FileFault::Schema(String::new(), e.to_string()))?;
    out.push('\n');
    Ok(out)
}

/// The path of the first non-finite number in a build, for the write refusal.
fn first_non_finite(b: &Build) -> Option<String> {
    let finite = |v: f64| v.is_finite();
    let c = &b.character;
    if !finite(c.level) {
        return Some("character.level".to_owned());
    }
    for (i, v) in c.stats.iter().enumerate() {
        if !finite(*v) {
            return Some(format!("character.stats[{i}]"));
        }
    }
    for (i, v) in c.skills.iter().enumerate() {
        if !finite(*v) {
            return Some(format!("character.skills[{i}]"));
        }
    }
    if !finite(c.reflexes) {
        return Some("character.reflexes".to_owned());
    }
    for (field, value) in [
        ("maxHealth", c.vitals.max_health),
        ("maxMagicka", c.vitals.max_magicka),
        ("health", c.vitals.health),
        ("magicka", c.vitals.magicka),
        ("spellPointBitfield", c.vitals.spell_point_bitfield),
        ("hitPointsPerLevel", c.vitals.hit_points_per_level),
    ] {
        if let Some(v) = value.value() {
            if !finite(v) {
                return Some(format!("character.vitals.{field}"));
            }
        }
    }
    if let Some(renown) = c.renown {
        if !finite(renown) {
            return Some("character.renown".to_owned());
        }
    }
    if let Some(career) = &c.career {
        for (field, value) in &career.fields {
            if !finite(*value) {
                return Some(format!("character.career.{}", field.js_key()));
            }
        }
    }
    for (slot, item) in &b.gear.slots {
        for (i, line) in item.lines.iter().enumerate() {
            if !finite(line.value) {
                return Some(format!("gear[{slot:?}].lines[{i}].value"));
            }
            if let Some(Param::Id(id)) = line.param {
                if !finite(id) {
                    return Some(format!("gear[{slot:?}].lines[{i}].param"));
                }
            }
        }
        if let Some((current, max)) = item.condition {
            if !finite(current) || !finite(max) {
                return Some(format!("gear[{slot:?}].condition"));
            }
        }
    }
    if let Some(budget) = b.firmament.budget {
        if !finite(budget.stars) || !finite(budget.craft) {
            return Some("firmament.budget".to_owned());
        }
    }
    let s = &b.scenario;
    for (key, value) in [
        ("health", s.health),
        ("stacks", s.stacks),
        ("healthShare", s.health_share),
        ("attackerHealthShare", s.attacker_health_share),
        ("backstabUptime", s.backstab_uptime),
        ("potencyPct", s.potency_pct),
        ("pierce", s.pierce),
    ] {
        if !finite(value) {
            return Some(format!("scenario.{key}"));
        }
    }
    None
}

/// Read a build file: check format and version by hand first (on a plain JSON value, so a newer file is refused
/// by number even when its body has unknown keys), then the body, then `validate`.
pub fn read_build(text: &str) -> Result<Build, FileFault> {
    if text.len() > MAX_FILE {
        return Err(FileFault::TooLarge);
    }
    // A plain value first: the header is checked by hand so a v2 file with a field v1 does not know is
    // `NewerVersion` (by number), never a schema error from trying to parse the body.
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| FileFault::NotJson)?;
    let format = value
        .get("format")
        .and_then(|v| v.as_str())
        .ok_or(FileFault::WrongFormat)?;
    if format != FORMAT {
        return Err(FileFault::WrongFormat);
    }
    let version = value
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| {
            FileFault::Schema("version".to_owned(), "missing or not an integer".to_owned())
        })?;
    let version = version as u32;
    if version > BUILD_VERSION {
        return Err(FileFault::NewerVersion {
            found: version,
            supported: BUILD_VERSION,
        });
    }
    // Step the document forward one version at a time until it is the latest.
    let migrated = migrate(version, text)?;
    let document: Document<BuildDto> = serde_json::from_str(&migrated).map_err(schema_error)?;
    document.build.into_build()
}

/// Map a serde path error onto `FileFault::Schema(path, message)`: the dotted path serde reports, the message
/// without the trailing location suffix.
fn schema_error(error: serde_json::Error) -> FileFault {
    let text = error.to_string();
    // serde writes `field.path: message at line L column C`; split at the last ` at line `.
    let (body, _) = match text.rsplit_once(" at line ") {
        Some((head, _)) => (head, ()),
        None => (text.as_str(), ()),
    };
    let (path, message) = body.split_once(": ").unwrap_or(("", body));
    FileFault::Schema(path.to_owned(), message.to_owned())
}

/// The migration chain: a loop of `vN -> vN+1` steps. A released reader accepts `1..=BUILD_VERSION`; the v0 step
/// is test-only, but it goes through the same loop, so a real v0 reader is one release away. A data step rewrites
/// the document as a plain value and bumps its `version`, then the next step runs on it.
fn migrate(version: u32, text: &str) -> Result<String, FileFault> {
    migrate_with(version, text, cfg!(test))
}

fn migrate_with(version: u32, text: &str, allow_v0: bool) -> Result<String, FileFault> {
    let mut current = version;
    let mut document = text.to_owned();
    // Each loop iteration is one `vN -> vN+1` step, kept forever.
    while current < BUILD_VERSION {
        document = step(current, &document, allow_v0)?;
        current += 1;
    }
    Ok(document)
}

/// One `vN -> vN+1` step. A released reader keeps every step; only `v0 -> v1` exists (and is test-only).
fn step(version: u32, text: &str, allow_v0: bool) -> Result<String, FileFault> {
    match version {
        0 if allow_v0 => step_v0_to_v1(text),
        // A released version older than BUILD_VERSION with no step here cannot happen while BUILD_VERSION is 1.
        _ => Err(FileFault::UnsupportedVersion(version)),
    }
}

/// v0 -> v1: a v0 document held a single `legacyNote` string where v1 holds `notes`. Rename it and bump the
/// version, leaving the rest of the document as it is.
fn step_v0_to_v1(text: &str) -> Result<String, FileFault> {
    let mut value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| FileFault::NotJson)?;
    if let Some(build) = value.get_mut("build").and_then(|b| b.as_object_mut()) {
        if let Some(legacy) = build.remove("legacyNote") {
            build.insert("notes".to_owned(), legacy);
        }
    }
    value["version"] = serde_json::json!(1);
    Ok(value.to_string())
}

/// A test-only entry into the migration chain: an integration test drives a v0 document through the same loop the
/// reader runs. Not part of the stable API.
#[doc(hidden)]
pub fn migrate_v0_for_test(text: &str) -> Result<String, FileFault> {
    migrate_with(0, text, true)
}

// ─── the DTOs (stable key order = field order) ─────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildDto {
    name: String,
    notes: String,
    character: CharacterDto,
    gear: Vec<GearDto>,
    firmament: FirmamentDto,
    scenario: ScenarioDto,
    stash: Vec<ItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GearDto {
    slot: u8,
    item: ItemDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(non_snake_case)]
struct CharacterDto {
    #[serde(with = "num")]
    level: f64,
    race: u8,
    gender: String,
    career: Option<CareerDto>,
    #[serde(serialize_with = "num::serialize_vec")]
    stats: Vec<f64>,
    #[serde(serialize_with = "num::serialize_vec")]
    skills: Vec<f64>,
    masterSkills: bool,
    mastered: Vec<u8>,
    martialPath: Option<String>,
    online: bool,
    #[serde(with = "num")]
    reflexes: f64,
    vitals: VitalsDto,
    #[serde(serialize_with = "num::serialize_opt", default)]
    renown: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CareerDto {
    name: String,
    #[serde(serialize_with = "num::serialize_map")]
    fields: std::collections::BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(non_snake_case)]
struct VitalsDto {
    #[serde(serialize_with = "num::serialize_opt", default)]
    maxHealth: Option<f64>,
    #[serde(serialize_with = "num::serialize_opt", default)]
    maxMagicka: Option<f64>,
    #[serde(serialize_with = "num::serialize_opt", default)]
    health: Option<f64>,
    #[serde(serialize_with = "num::serialize_opt", default)]
    magicka: Option<f64>,
    #[serde(serialize_with = "num::serialize_opt", default)]
    spellPointBitfield: Option<f64>,
    #[serde(serialize_with = "num::serialize_opt", default)]
    hitPointsPerLevel: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemDto {
    template: u16,
    material: u16,
    rarity: String,
    record: Option<String>,
    lines: Vec<LineDto>,
    sockets: Vec<Option<String>>,
    enchantments: Vec<EnchantmentDto>,
    imprints: Vec<String>,
    #[serde(serialize_with = "num::serialize_pair", default)]
    condition: Option<(f64, f64)>,
    name: Option<String>,
    origin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineDto {
    kind: String,
    param: Option<ParamDto>,
    #[serde(with = "num")]
    value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum ParamDto {
    Name(String),
    Id(#[serde(with = "num")] f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnchantmentDto {
    kind: i16,
    param: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirmamentDto {
    /// `null` for `Sky::Unknown`; `{ start, keys }` for a tree.
    sky: Option<TreeDto>,
    preset: String,
    budget: Option<BudgetDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TreeDto {
    start: Option<String>,
    keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BudgetDto {
    #[serde(with = "num")]
    stars: f64,
    #[serde(with = "num")]
    craft: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(non_snake_case)]
struct ScenarioDto {
    target: TargetDto,
    core: String,
    gameBuild: String,
    rri: bool,
    traits: Vec<String>,
    #[serde(with = "num")]
    health: f64,
    swing: String,
    critDamage: bool,
    passiveOn: bool,
    #[serde(with = "num")]
    stacks: f64,
    rhythm: bool,
    unaware: bool,
    firstBlow: bool,
    #[serde(with = "num")]
    healthShare: f64,
    #[serde(with = "num")]
    attackerHealthShare: f64,
    #[serde(with = "num")]
    backstabUptime: f64,
    hands: String,
    bowSpam: bool,
    #[serde(with = "num")]
    potencyPct: f64,
    #[serde(with = "num")]
    pierce: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[allow(non_snake_case)]
enum TargetDto {
    Reference {
        preset: String,
        #[serde(serialize_with = "num::serialize_opt", default)]
        level: Option<f64>,
    },
    Boss {
        #[serde(with = "num")]
        level: f64,
        #[serde(with = "num")]
        health: f64,
        #[serde(with = "num")]
        armor: f64,
        traits: Vec<String>,
        mobile: Option<u16>,
    },
    Gate {
        #[serde(serialize_with = "num::serialize_opt", default)]
        level: Option<f64>,
        #[serde(with = "num")]
        players: f64,
        #[serde(with = "num")]
        blowX: f64,
        #[serde(serialize_with = "num::serialize_opt", default)]
        health: Option<f64>,
        traits: Vec<String>,
    },
    Encounter {
        id: String,
        #[serde(serialize_with = "num::serialize_opt", default)]
        level: Option<f64>,
        #[serde(with = "num")]
        players: f64,
        traits: Vec<String>,
    },
}

impl BuildDto {
    fn from_build(b: &Build) -> BuildDto {
        BuildDto {
            name: b.name.clone(),
            notes: b.notes.clone(),
            character: CharacterDto::from(&b.character),
            gear: b
                .gear
                .slots
                .iter()
                .map(|(slot, item)| GearDto {
                    slot: slot.0,
                    item: ItemDto::from(item),
                })
                .collect(),
            firmament: FirmamentDto::from(&b.firmament),
            scenario: ScenarioDto::from(&b.scenario),
            stash: b.stash.iter().map(ItemDto::from).collect(),
        }
    }

    fn into_build(self) -> Result<Build, FileFault> {
        let mut gear = Gear::empty();
        for (i, entry) in self.gear.into_iter().enumerate() {
            let item = entry.item.into_spec(&format!("gear[{i}].item"))?;
            gear.slots.insert(Slot(entry.slot), item);
        }
        let stash = self
            .stash
            .into_iter()
            .enumerate()
            .map(|(i, item)| item.into_spec(&format!("stash[{i}]")))
            .collect::<Result<Vec<_>, _>>()?;
        let build = Build {
            name: self.name,
            notes: self.notes,
            character: self.character.into_spec()?,
            gear,
            firmament: self.firmament.into_spec()?,
            scenario: self.scenario.into_spec()?,
            stash,
        };
        let errors = dfo_core::build::errors(&build);
        if !errors.is_empty() {
            return Err(FileFault::Invalid(errors));
        }
        Ok(build)
    }
}

impl From<&CharacterSpec> for CharacterDto {
    fn from(c: &CharacterSpec) -> CharacterDto {
        CharacterDto {
            level: c.level,
            race: c.race.0,
            gender: c.gender.as_str().to_owned(),
            career: c.career.as_ref().map(|career| CareerDto {
                name: career.name.clone(),
                fields: career
                    .fields
                    .iter()
                    .map(|(field, value)| (field.js_key().to_owned(), *value))
                    .collect(),
            }),
            stats: c.stats.to_vec(),
            skills: c.skills.to_vec(),
            masterSkills: c.master_skills,
            mastered: c.mastered.clone(),
            martialPath: c.martial_path.clone(),
            online: c.online,
            reflexes: c.reflexes,
            vitals: VitalsDto {
                maxHealth: c.vitals.max_health.value(),
                maxMagicka: c.vitals.max_magicka.value(),
                health: c.vitals.health.value(),
                magicka: c.vitals.magicka.value(),
                spellPointBitfield: c.vitals.spell_point_bitfield.value(),
                hitPointsPerLevel: c.vitals.hit_points_per_level.value(),
            },
            renown: c.renown,
        }
    }
}

impl CharacterDto {
    fn into_spec(self) -> Result<CharacterSpec, FileFault> {
        if self.stats.len() != 8 {
            return Err(FileFault::Schema(
                "character.stats".to_owned(),
                format!("want 8 values, got {}", self.stats.len()),
            ));
        }
        if self.skills.len() != 35 {
            return Err(FileFault::Schema(
                "character.skills".to_owned(),
                format!("want 35 values, got {}", self.skills.len()),
            ));
        }
        let mut stats = [0.0; 8];
        stats.copy_from_slice(&self.stats);
        let mut skills = [0.0; 35];
        skills.copy_from_slice(&self.skills);
        let gender = match self.gender.as_str() {
            "male" => Gender::Male,
            "female" => Gender::Female,
            other => {
                return Err(FileFault::Schema(
                    "character.gender".to_owned(),
                    format!("\"{other}\" is not male or female"),
                ))
            }
        };
        let career = match self.career {
            None => None,
            Some(career) => {
                let mut fields = std::collections::BTreeMap::new();
                for (key, value) in career.fields {
                    let field = career_field(&key).ok_or_else(|| {
                        FileFault::Schema(
                            format!("character.career.{key}"),
                            "not a career field".to_owned(),
                        )
                    })?;
                    fields.insert(field, value);
                }
                Some(CareerRecord {
                    name: career.name,
                    fields,
                })
            }
        };
        Ok(CharacterSpec {
            level: self.level,
            race: RaceId(self.race),
            gender,
            career,
            stats,
            skills,
            master_skills: self.masterSkills,
            mastered: self.mastered,
            martial_path: self.martialPath,
            online: self.online,
            reflexes: self.reflexes,
            vitals: SavedVitals {
                max_health: fact(self.vitals.maxHealth),
                max_magicka: fact(self.vitals.maxMagicka),
                health: fact(self.vitals.health),
                magicka: fact(self.vitals.magicka),
                spell_point_bitfield: fact(self.vitals.spellPointBitfield),
                hit_points_per_level: fact(self.vitals.hitPointsPerLevel),
            },
            renown: self.renown,
        })
    }
}

fn career_field(key: &str) -> Option<CareerField> {
    const FIELDS: [CareerField; 17] = [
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
    FIELDS.into_iter().find(|field| field.js_key() == key)
}

fn fact(value: Option<f64>) -> Fact {
    value.map_or(Fact::Unknown, Fact::Known)
}

impl From<&ItemSpec> for ItemDto {
    fn from(item: &ItemSpec) -> ItemDto {
        ItemDto {
            template: item.template,
            material: item.material,
            rarity: match item.rarity {
                Rarity::Common => "common",
                Rarity::Magic => "magic",
                Rarity::Rare => "rare",
                Rarity::Legendary => "legendary",
            }
            .to_owned(),
            record: item.record.clone(),
            lines: item
                .lines
                .iter()
                .map(|line| LineDto {
                    kind: line.kind.as_str().to_owned(),
                    param: line.param.as_ref().map(|param| match param {
                        Param::Name(name) => ParamDto::Name(name.clone()),
                        Param::Id(id) => ParamDto::Id(*id),
                    }),
                    value: line.value,
                })
                .collect(),
            sockets: item.sockets.clone(),
            enchantments: item
                .enchantments
                .iter()
                .map(|e| EnchantmentDto {
                    kind: e.kind,
                    param: e.param,
                })
                .collect(),
            imprints: item.imprints.clone(),
            condition: item.condition,
            name: item.name.clone(),
            origin: match item.origin {
                Origin::Minted => "minted",
                Origin::Imported => "imported",
            }
            .to_owned(),
        }
    }
}

impl ItemDto {
    fn into_spec(self, path: &str) -> Result<ItemSpec, FileFault> {
        let rarity = match self.rarity.as_str() {
            "common" => Rarity::Common,
            "magic" => Rarity::Magic,
            "rare" => Rarity::Rare,
            "legendary" => Rarity::Legendary,
            other => {
                return Err(FileFault::Schema(
                    format!("{path}.rarity"),
                    format!("\"{other}\" is not a rarity"),
                ))
            }
        };
        let origin = match self.origin.as_str() {
            "minted" => Origin::Minted,
            "imported" => Origin::Imported,
            other => {
                return Err(FileFault::Schema(
                    format!("{path}.origin"),
                    format!("\"{other}\" is not minted or imported"),
                ))
            }
        };
        let mut lines = Vec::with_capacity(self.lines.len());
        for (i, line) in self.lines.into_iter().enumerate() {
            let kind = dfo_core::build::AffixKind::from_name(&line.kind).ok_or_else(|| {
                FileFault::Schema(
                    format!("{path}.lines[{i}].kind"),
                    format!("\"{}\" is not an affix kind", line.kind),
                )
            })?;
            lines.push(Line {
                kind,
                param: line.param.map(|param| match param {
                    ParamDto::Name(name) => Param::Name(name),
                    ParamDto::Id(id) => Param::Id(id),
                }),
                value: line.value,
            });
        }
        Ok(ItemSpec {
            template: self.template,
            material: self.material,
            rarity,
            record: self.record,
            lines,
            sockets: self.sockets,
            enchantments: self
                .enchantments
                .into_iter()
                .map(|e| Enchantment {
                    kind: e.kind,
                    param: e.param,
                })
                .collect(),
            imprints: self.imprints,
            condition: self.condition,
            name: self.name,
            origin,
        })
    }
}

impl From<&FirmamentSpec> for FirmamentDto {
    fn from(f: &FirmamentSpec) -> FirmamentDto {
        FirmamentDto {
            sky: match &f.sky {
                Sky::Unknown => None,
                Sky::Tree(tree) => Some(TreeDto {
                    start: tree.start.clone(),
                    keys: tree.keys.clone(),
                }),
            },
            preset: f.preset.clone(),
            budget: f.budget.map(|budget| BudgetDto {
                stars: budget.stars,
                craft: budget.craft,
            }),
        }
    }
}

impl FirmamentDto {
    fn into_spec(self) -> Result<FirmamentSpec, FileFault> {
        Ok(FirmamentSpec {
            sky: match self.sky {
                None => Sky::Unknown,
                Some(tree) => Sky::Tree(Tree {
                    start: tree.start,
                    keys: tree.keys,
                }),
            },
            preset: self.preset,
            budget: self
                .budget
                .map(|budget| Budget::new(budget.stars, budget.craft)),
        })
    }
}

impl From<&ScenarioSpec> for ScenarioDto {
    fn from(s: &ScenarioSpec) -> ScenarioDto {
        ScenarioDto {
            target: TargetDto::from(&s.target),
            core: match s.core {
                CoreRules::Overhaul => "overhaul",
                CoreRules::Classic => "classic",
            }
            .to_owned(),
            gameBuild: s.game_build.as_str().to_owned(),
            rri: s.rri,
            traits: s.traits.iter().map(|t| t.as_str().to_owned()).collect(),
            health: s.health,
            swing: s.swing.as_str().to_owned(),
            critDamage: s.crit_damage,
            passiveOn: s.passive_on,
            stacks: s.stacks,
            rhythm: s.rhythm,
            unaware: s.unaware,
            firstBlow: s.first_blow,
            healthShare: s.health_share,
            attackerHealthShare: s.attacker_health_share,
            backstabUptime: s.backstab_uptime,
            hands: match s.hands {
                Hands::Main => "main",
                Hands::Dual => "dual",
                Hands::Pair => "pair",
            }
            .to_owned(),
            bowSpam: s.bow_spam,
            potencyPct: s.potency_pct,
            pierce: s.pierce,
        }
    }
}

impl ScenarioDto {
    fn into_spec(self) -> Result<ScenarioSpec, FileFault> {
        let core = match self.core.as_str() {
            "overhaul" => CoreRules::Overhaul,
            "classic" => CoreRules::Classic,
            other => {
                return Err(FileFault::Schema(
                    "scenario.core".to_owned(),
                    format!("\"{other}\" is not overhaul or classic"),
                ))
            }
        };
        // The game build has only the two shipped builds; anything else is refused rather than normalised.
        let game_build = match self.gameBuild.as_str() {
            g if g == dfo_core::model_blow::CUT_GAME_BUILD => GameBuild::B14512,
            g if g == dfo_core::model_blow::DEFAULT_GAME_BUILD => GameBuild::B14631,
            other => {
                return Err(FileFault::Schema(
                    "scenario.gameBuild".to_owned(),
                    format!("\"{other}\" is not a shipped build"),
                ))
            }
        };
        let swing = Swing::from_name(&self.swing).ok_or_else(|| {
            FileFault::Schema(
                "scenario.swing".to_owned(),
                format!("\"{}\" is not a swing", self.swing),
            )
        })?;
        let mut traits = Vec::with_capacity(self.traits.len());
        for (i, name) in self.traits.iter().enumerate() {
            let t = Trait::from_name(name).ok_or_else(|| {
                FileFault::Schema(
                    format!("scenario.traits[{i}]"),
                    format!("\"{name}\" is not a boss trait"),
                )
            })?;
            traits.push(t);
        }
        let hands = match self.hands.as_str() {
            "main" => Hands::Main,
            "dual" => Hands::Dual,
            "pair" => Hands::Pair,
            other => {
                return Err(FileFault::Schema(
                    "scenario.hands".to_owned(),
                    format!("\"{other}\" is not main, dual or pair"),
                ))
            }
        };
        Ok(ScenarioSpec {
            target: self.target.into_spec()?,
            core,
            game_build,
            rri: self.rri,
            traits,
            health: self.health,
            swing,
            crit_damage: self.critDamage,
            passive_on: self.passiveOn,
            stacks: self.stacks,
            rhythm: self.rhythm,
            unaware: self.unaware,
            first_blow: self.firstBlow,
            health_share: self.healthShare,
            attacker_health_share: self.attackerHealthShare,
            backstab_uptime: self.backstabUptime,
            hands,
            bow_spam: self.bowSpam,
            potency_pct: self.potencyPct,
            pierce: self.pierce,
        })
    }
}

impl From<&TargetSpec> for TargetDto {
    fn from(t: &TargetSpec) -> TargetDto {
        match t {
            TargetSpec::Reference { preset, level } => TargetDto::Reference {
                preset: preset.as_str().to_owned(),
                level: *level,
            },
            TargetSpec::Boss {
                level,
                health,
                armor,
                traits,
                mobile,
            } => TargetDto::Boss {
                level: *level,
                health: *health,
                armor: *armor,
                traits: traits.iter().map(|t| t.as_str().to_owned()).collect(),
                mobile: *mobile,
            },
            TargetSpec::Gate {
                level,
                players,
                blow_x,
                health,
                traits,
            } => TargetDto::Gate {
                level: *level,
                players: *players,
                blowX: *blow_x,
                health: *health,
                traits: traits.iter().map(|t| t.as_str().to_owned()).collect(),
            },
            TargetSpec::Encounter {
                id,
                level,
                players,
                traits,
            } => TargetDto::Encounter {
                id: id.as_str().to_owned(),
                level: *level,
                players: *players,
                traits: traits.iter().map(|t| t.as_str().to_owned()).collect(),
            },
        }
    }
}

impl TargetDto {
    fn into_spec(self) -> Result<TargetSpec, FileFault> {
        let traits = |names: &[String], path: &str| -> Result<Vec<Trait>, FileFault> {
            names
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    Trait::from_name(name).ok_or_else(|| {
                        FileFault::Schema(
                            format!("{path}[{i}]"),
                            format!("\"{name}\" is not a boss trait"),
                        )
                    })
                })
                .collect()
        };
        Ok(match self {
            TargetDto::Reference { preset, level } => {
                let preset = RefFoe::from_name(&preset).ok_or_else(|| {
                    FileFault::Schema(
                        "scenario.target.preset".to_owned(),
                        format!("\"{preset}\" is not a reference foe"),
                    )
                })?;
                TargetSpec::Reference { preset, level }
            }
            TargetDto::Boss {
                level,
                health,
                armor,
                traits: names,
                mobile,
            } => TargetSpec::Boss {
                level,
                health,
                armor,
                traits: traits(&names, "scenario.target.traits")?,
                mobile,
            },
            TargetDto::Gate {
                level,
                players,
                blowX,
                health,
                traits: names,
            } => TargetSpec::Gate {
                level,
                players,
                blow_x: blowX,
                health,
                traits: traits(&names, "scenario.target.traits")?,
            },
            TargetDto::Encounter {
                id,
                level,
                players,
                traits: names,
            } => {
                let id = EncounterId::from_name(&id).ok_or_else(|| {
                    FileFault::Schema(
                        "scenario.target.id".to_owned(),
                        format!("\"{id}\" is not an encounter"),
                    )
                })?;
                TargetSpec::Encounter {
                    id,
                    level,
                    players,
                    traits: traits(&names, "scenario.target.traits")?,
                }
            }
        })
    }
}

/// A typed JSON value for a caller that wants the raw document (e.g. a preview pane). Not used by the reader.
pub fn document_value(build: &Build) -> Result<serde_json::Value, FileFault> {
    let text = write_build(build)?;
    serde_json::from_str(&text).map_err(|_| FileFault::NotJson)
}
