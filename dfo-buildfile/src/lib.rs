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

/// Write a build as the latest file, canonicalized, pretty 2-space, LF, trailing newline.
pub fn write_build(build: &Build) -> String {
    let canonical = dfo_core::build::canonical(build);
    let document = Document {
        format: FORMAT.to_owned(),
        version: BUILD_VERSION,
        build: BuildDto::from_build(&canonical),
    };
    let mut out = serde_json::to_string_pretty(&document).expect("a build DTO always serializes");
    out.push('\n');
    out
}

/// Read a build file: version check first, then the body, then `validate`.
pub fn read_build(text: &str) -> Result<Build, FileFault> {
    if text.len() > MAX_FILE {
        return Err(FileFault::TooLarge);
    }
    // The version check comes before the body parse: a newer file must be refused by number, not by a schema error
    // in a field this reader does not know.
    let header: Document<serde_json::Value> =
        serde_json::from_str(text).map_err(|_| FileFault::NotJson)?;
    if header.format != FORMAT {
        return Err(FileFault::WrongFormat);
    }
    if header.version > BUILD_VERSION {
        return Err(FileFault::NewerVersion {
            found: header.version,
            supported: BUILD_VERSION,
        });
    }
    // A same-version body is read into the DTO; an older one is migrated first. Only v1 exists today.
    let migrated = migrate(header.version, text)?;
    let document: Document<BuildDto> = serde_json::from_str(&migrated)
        .map_err(|e| FileFault::Schema(e.to_string(), String::new()))?;
    let build = document.build.into_build();
    let errors = dfo_core::build::errors(&build);
    if !errors.is_empty() {
        return Err(FileFault::Invalid(errors));
    }
    Ok(build)
}

/// A pure `version -> BUILD_VERSION` migration. Only v1 exists now; the chain is kept so a v2 reader adds one step
/// and a v1 file keeps reading.
fn migrate(version: u32, text: &str) -> Result<String, FileFault> {
    migrate_with(version, text, cfg!(test))
}

/// The migration body, with the test-only v0 step behind `allow_v0`. A v0 file held the game build inside the
/// scenario; v1 took it out, so dropping it is the whole step. The step proves the chain runs.
fn migrate_with(version: u32, text: &str, allow_v0: bool) -> Result<String, FileFault> {
    if version == BUILD_VERSION {
        return Ok(text.to_owned());
    }
    if allow_v0 && version == 0 {
        let mut value: serde_json::Value =
            serde_json::from_str(text).map_err(|_| FileFault::NotJson)?;
        // v0 held a single `legacyNote` string where v1 holds `notes`; the step renames it. The step proves the
        // chain runs and answers a v1 document.
        if let Some(build) = value.get_mut("build").and_then(|b| b.as_object_mut()) {
            if let Some(legacy) = build.remove("legacyNote") {
                build.insert("notes".to_owned(), legacy);
            }
        }
        value["version"] = serde_json::json!(BUILD_VERSION);
        return Ok(value.to_string());
    }
    Err(FileFault::UnsupportedVersion(version))
}

/// A test-only entry into the migration chain: an integration test drives a v0 document through the same step the
/// reader would run once v0 is real. Not part of the stable API.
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

    fn into_build(self) -> Build {
        let mut gear = Gear::empty();
        for entry in self.gear {
            gear.slots.insert(Slot(entry.slot), entry.item.into_spec());
        }
        Build {
            name: self.name,
            notes: self.notes,
            character: self.character.into_spec(),
            gear,
            firmament: self.firmament.into_spec(),
            scenario: self.scenario.into_spec(),
            stash: self.stash.into_iter().map(ItemDto::into_spec).collect(),
        }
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
    fn into_spec(self) -> CharacterSpec {
        let mut stats = [0.0; 8];
        for (i, value) in self.stats.iter().enumerate().take(8) {
            stats[i] = *value;
        }
        let mut skills = [0.0; 35];
        for (i, value) in self.skills.iter().enumerate().take(35) {
            skills[i] = *value;
        }
        CharacterSpec {
            level: self.level,
            race: RaceId(self.race),
            gender: if self.gender == "female" {
                Gender::Female
            } else {
                Gender::Male
            },
            career: self.career.map(|career| CareerRecord {
                name: career.name,
                fields: career
                    .fields
                    .into_iter()
                    .filter_map(|(key, value)| career_field(&key).map(|field| (field, value)))
                    .collect(),
            }),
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
        }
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
    fn into_spec(self) -> ItemSpec {
        ItemSpec {
            template: self.template,
            material: self.material,
            rarity: match self.rarity.as_str() {
                "magic" => Rarity::Magic,
                "rare" => Rarity::Rare,
                "legendary" => Rarity::Legendary,
                _ => Rarity::Common,
            },
            record: self.record,
            lines: self
                .lines
                .into_iter()
                .filter_map(|line| {
                    let kind = dfo_core::build::AffixKind::from_name(&line.kind)?;
                    Some(Line {
                        kind,
                        param: line.param.map(|param| match param {
                            ParamDto::Name(name) => Param::Name(name),
                            ParamDto::Id(id) => Param::Id(id),
                        }),
                        value: line.value,
                    })
                })
                .collect(),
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
            origin: if self.origin == "imported" {
                Origin::Imported
            } else {
                Origin::Minted
            },
        }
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
    fn into_spec(self) -> FirmamentSpec {
        FirmamentSpec {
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
        }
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
    fn into_spec(self) -> ScenarioSpec {
        ScenarioSpec {
            target: self.target.into_spec(),
            core: if self.core == "classic" {
                CoreRules::Classic
            } else {
                CoreRules::Overhaul
            },
            game_build: GameBuild::from_name(&self.gameBuild),
            rri: self.rri,
            traits: self
                .traits
                .iter()
                .filter_map(|name| Trait::from_name(name))
                .collect(),
            health: self.health,
            swing: Swing::from_name(&self.swing).unwrap_or(Swing::Random),
            crit_damage: self.critDamage,
            passive_on: self.passiveOn,
            stacks: self.stacks,
            rhythm: self.rhythm,
            unaware: self.unaware,
            first_blow: self.firstBlow,
            health_share: self.healthShare,
            attacker_health_share: self.attackerHealthShare,
            backstab_uptime: self.backstabUptime,
            hands: match self.hands.as_str() {
                "dual" => Hands::Dual,
                "pair" => Hands::Pair,
                _ => Hands::Main,
            },
            bow_spam: self.bowSpam,
            potency_pct: self.potencyPct,
            pierce: self.pierce,
        }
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
    fn into_spec(self) -> TargetSpec {
        match self {
            TargetDto::Reference { preset, level } => TargetSpec::Reference {
                preset: RefFoe::from_name(&preset).unwrap_or(RefFoe::Tough),
                level,
            },
            TargetDto::Boss {
                level,
                health,
                armor,
                traits,
                mobile,
            } => TargetSpec::Boss {
                level,
                health,
                armor,
                traits: traits
                    .iter()
                    .filter_map(|name| Trait::from_name(name))
                    .collect(),
                mobile,
            },
            TargetDto::Gate {
                level,
                players,
                blowX,
                health,
                traits,
            } => TargetSpec::Gate {
                level,
                players,
                blow_x: blowX,
                health,
                traits: traits
                    .iter()
                    .filter_map(|name| Trait::from_name(name))
                    .collect(),
            },
            TargetDto::Encounter {
                id,
                level,
                players,
                traits,
            } => TargetSpec::Encounter {
                id: EncounterId::from_name(&id).unwrap_or(EncounterId::Breach),
                level,
                players,
                traits: traits
                    .iter()
                    .filter_map(|name| Trait::from_name(name))
                    .collect(),
            },
        }
    }
}

/// A typed JSON value for a caller that wants the raw document (e.g. a preview pane). Not used by the reader.
pub fn document_value(build: &Build) -> serde_json::Value {
    let text = write_build(build);
    serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
}
