//! A typed, validated build: the data a GUI edits, and the two `Value` records the model prices.
//!
//! Every number still comes from the existing rules. [`to_character`] mints each [`ItemSpec`] with the
//! Forge's own builders, assembles an **in-memory** save record and runs it through
//! [`crate::save::character_from_save`], so there is one normalization path for `weapon`, `_mods`,
//! `_enchantMods` and `legendaries`. [`to_scenario`] is [`crate::scenario::scenario_of`] plus the
//! weapon's imprints. Neither mutates its input, and the save record never leaves the function.
//!
//! [`validate`] reports every issue at once and never panics; [`canonical`] normalizes what the model
//! cannot tell apart (`-0` and `0`, a mastered order, trailing empty sockets).

use std::collections::BTreeMap;

use crate::enchants::ITEM_ENCHANTMENT_MAX;
use crate::fault::CoreFault;
use crate::firmament_law::{Tree, TreeFault};
use crate::forge::{tree_fault_of, ApplyFault, Budget};
use crate::forge_gear::{
    attach_enchantments, attach_sockets, build_item, common_item, item_group, loose_item,
    GearFault, GearSpec,
};
use crate::gear_lines::sockets_for;
use crate::generated::data::RACE_NAMES;
use crate::generated::gem_grades::ALL_GEM_IDS;
use crate::generated::level_cap::LEVEL_CAP;
use crate::generated::loot_rarity::AFFIX_KIND_NAMES;
use crate::generated::paperdoll::EQUIP_SLOTS;
use crate::imprints;
use crate::scenario::{scenario_of, ScenarioSpec};
use crate::sidebar::Fact;
use crate::target::MAX_ENEMY_TYPE_BONUS;
use crate::value::{Value, Value::*};

/// The build schema this crate writes and reads.
pub const BUILD_SCHEMA: u32 = 1;

// ─── the model ──────────────────────────────────────────────────────

/// A slot index: `0..=26`, the game's own equip-slot table (`EQUIP_SLOTS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(pub u8);

impl Slot {
    /// The `EQUIP_SLOTS` field for this index, from the generated table order.
    pub fn index(self) -> usize {
        self.0 as usize
    }
    pub fn right_hand() -> Slot {
        Slot(EQUIP_SLOTS.right_hand as u8)
    }
    pub fn left_hand() -> Slot {
        Slot(EQUIP_SLOTS.left_hand as u8)
    }
}

/// A race id: `1..=8`, `generated::races::RACES` (Breton at 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RaceId(pub u8);

impl RaceId {
    /// The `RACE_KEYS`/`RACE_NAMES` row for this id, when it names one.
    pub fn name(self) -> Option<&'static str> {
        RACE_NAMES
            .iter()
            .find(|(id, _)| *id == i64::from(self.0))
            .map(|(_, name)| *name)
    }
    /// The lower-case key the theory character carries (`darkelf`), or empty for an unknown id.
    pub fn key(self) -> String {
        match self.0 {
            1 => "breton",
            2 => "redguard",
            3 => "nord",
            4 => "darkelf",
            5 => "highelf",
            6 => "woodelf",
            7 => "khajiit",
            8 => "argonian",
            _ => "",
        }
        .to_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn as_str(self) -> &'static str {
        match self {
            Gender::Male => "male",
            Gender::Female => "female",
        }
    }
}

/// The career fields the model reads (`src/save.js`, `career`). The value is the raw game bitfield or
/// number; `strength`..`luck` are a boss body's stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CareerField {
    ResistanceFlags,
    ImmunityFlags,
    LowToleranceFlags,
    CriticalWeaknessFlags,
    AttackModifierFlags,
    WeaponArmorShieldsBitfield,
    SpellAbsorptionFlags,
    HitPointsPerLevel,
    AbilityFlagsAndSpellPointsBitfield,
    Strength,
    Intelligence,
    Willpower,
    Agility,
    Endurance,
    Personality,
    Speed,
    Luck,
}

impl CareerField {
    pub fn js_key(self) -> &'static str {
        match self {
            CareerField::ResistanceFlags => "resistanceFlags",
            CareerField::ImmunityFlags => "immunityFlags",
            CareerField::LowToleranceFlags => "lowToleranceFlags",
            CareerField::CriticalWeaknessFlags => "criticalWeaknessFlags",
            CareerField::AttackModifierFlags => "attackModifierFlags",
            CareerField::WeaponArmorShieldsBitfield => "weaponArmorShieldsBitfield",
            CareerField::SpellAbsorptionFlags => "spellAbsorptionFlags",
            CareerField::HitPointsPerLevel => "hitPointsPerLevel",
            CareerField::AbilityFlagsAndSpellPointsBitfield => "abilityFlagsAndSpellPointsBitfield",
            CareerField::Strength => "strength",
            CareerField::Intelligence => "intelligence",
            CareerField::Willpower => "willpower",
            CareerField::Agility => "agility",
            CareerField::Endurance => "endurance",
            CareerField::Personality => "personality",
            CareerField::Speed => "speed",
            CareerField::Luck => "luck",
        }
    }
}

/// The typed subset of a career record the model reads. `None` in a build means the theory record
/// (Q1: hand-made builds default to it).
#[derive(Debug, Clone, PartialEq)]
pub struct CareerRecord {
    pub name: String,
    pub fields: BTreeMap<CareerField, f64>,
}

impl CareerRecord {
    /// The theory character's Longblade record (`theory.rs`, blade arm).
    pub fn theory() -> CareerRecord {
        let mut fields = BTreeMap::new();
        fields.insert(CareerField::WeaponArmorShieldsBitfield, 131072.0);
        fields.insert(CareerField::AbilityFlagsAndSpellPointsBitfield, 0.0);
        fields.insert(CareerField::AttackModifierFlags, 0.0);
        CareerRecord {
            name: "Longblade".to_owned(),
            fields,
        }
    }

    pub fn field(&self, field: CareerField) -> f64 {
        self.fields.get(&field).copied().unwrap_or(0.0)
    }

    fn to_value(&self) -> Value {
        let mut out = Obj(vec![]);
        out.set("name", Str(self.name.clone()));
        for (field, value) in &self.fields {
            out.set(field.js_key(), Num(*value));
        }
        out
    }
}

/// The save's maxima and pools, kept as facts: `Unknown` is not zero.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedVitals {
    pub max_health: Fact,
    pub max_magicka: Fact,
    pub health: Fact,
    pub magicka: Fact,
    pub spell_point_bitfield: Fact,
    pub hit_points_per_level: Fact,
}

impl SavedVitals {
    /// Every fact unknown: what a hand-made build carries.
    pub fn unknown() -> SavedVitals {
        SavedVitals {
            max_health: Fact::Unknown,
            max_magicka: Fact::Unknown,
            health: Fact::Unknown,
            magicka: Fact::Unknown,
            spell_point_bitfield: Fact::Unknown,
            hit_points_per_level: Fact::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterSpec {
    pub level: f64,
    pub race: RaceId,
    pub gender: Gender,
    pub career: Option<CareerRecord>,
    /// PERMANENT, in `STAT_KEYS` order.
    pub stats: [f64; 8],
    pub skills: [f64; 35],
    pub master_skills: bool,
    pub mastered: Vec<u8>,
    pub martial_path: Option<String>,
    pub online: bool,
    pub reflexes: f64,
    pub vitals: SavedVitals,
    /// The caller's Renown; `None` is unknown (a caveat, never zero).
    pub renown: Option<f64>,
}

impl CharacterSpec {
    /// The level-45 theory long blade, as the slices' parity fixture: stats 100, Long Blade / Critical
    /// Strike / Backstabbing 200, the Longblade career, and 700 health. Gear is the caller's.
    pub fn theory() -> CharacterSpec {
        let mut skills = [100.0; 35];
        skills[29] = 200.0; // Long Blade
        skills[34] = 200.0; // Critical Strike
        skills[19] = 200.0; // Backstabbing
        let mut vitals = SavedVitals::unknown();
        vitals.health = Fact::Known(700.0);
        vitals.max_health = Fact::Known(700.0);
        CharacterSpec {
            level: 45.0,
            race: RaceId(4), // Dark Elf
            gender: Gender::Male,
            // The theory character carries the Longblade career explicitly; a hand-made build starts here, so a
            // `None` career means a character without one (as a save with no career imports).
            career: Some(CareerRecord::theory()),
            stats: [100.0; 8],
            skills,
            master_skills: true,
            mastered: vec![29, 34, 19],
            martial_path: None,
            online: true,
            reflexes: 2.0,
            vitals,
            renown: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Magic,
    Rare,
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A piece the Forge minted: the strict spec is enforced.
    Minted,
    /// A piece the game minted (imported): priced leniently, with a warning when the strict spec refuses it.
    Imported,
}

/// An affix kind: one `AFFIX_KIND_NAMES` name. Closed, so a decoded line can never carry a kind the
/// registry does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffixKind {
    Damage,
    Armor,
    Weight,
    Stat,
    Resist,
    Skill,
    Elemental,
    Leech,
    Thorns,
    Focus,
    Slayer,
    Standing,
    Warmth,
    Dry,
    CastSpeed,
    Potency,
    Wellspring,
    Technique,
}

const AFFIX_KINDS: [AffixKind; 18] = [
    AffixKind::Damage,
    AffixKind::Armor,
    AffixKind::Weight,
    AffixKind::Stat,
    AffixKind::Resist,
    AffixKind::Skill,
    AffixKind::Elemental,
    AffixKind::Leech,
    AffixKind::Thorns,
    AffixKind::Focus,
    AffixKind::Slayer,
    AffixKind::Standing,
    AffixKind::Warmth,
    AffixKind::Dry,
    AffixKind::CastSpeed,
    AffixKind::Potency,
    AffixKind::Wellspring,
    AffixKind::Technique,
];

impl AffixKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AffixKind::Damage => "damage",
            AffixKind::Armor => "armor",
            AffixKind::Weight => "weight",
            AffixKind::Stat => "stat",
            AffixKind::Resist => "resist",
            AffixKind::Skill => "skill",
            AffixKind::Elemental => "elemental",
            AffixKind::Leech => "leech",
            AffixKind::Thorns => "thorns",
            AffixKind::Focus => "focus",
            AffixKind::Slayer => "slayer",
            AffixKind::Standing => "standing",
            AffixKind::Warmth => "warmth",
            AffixKind::Dry => "dry",
            AffixKind::CastSpeed => "castSpeed",
            AffixKind::Potency => "potency",
            AffixKind::Wellspring => "wellspring",
            AffixKind::Technique => "technique",
        }
    }

    pub fn from_name(name: &str) -> Option<AffixKind> {
        AFFIX_KIND_NAMES
            .iter()
            .position(|k| *k == name)
            .map(|i| AFFIX_KINDS[i])
    }
}

/// A line's param: a stat / element / group name, or a skill id (both read as the same key by `_mods`).
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Name(String),
    Id(f64),
}

impl Param {
    fn to_value(&self) -> Value {
        match self {
            Param::Name(name) => Str(name.clone()),
            Param::Id(id) => Num(*id),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub kind: AffixKind,
    pub param: Option<Param>,
    pub value: f64,
}

impl Line {
    fn to_value(&self) -> Value {
        let mut out = Obj(vec![]);
        out.set("id", Str(self.kind.as_str().to_owned()));
        if let Some(param) = &self.param {
            out.set("param", param.to_value());
        }
        out.set("value", Num(self.value));
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Enchantment {
    pub kind: i16,
    pub param: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemSpec {
    pub template: u16,
    pub material: u16,
    pub rarity: Rarity,
    /// The Legendary record id, when `rarity` is `Legendary`.
    pub record: Option<String>,
    pub lines: Vec<Line>,
    /// One entry per socket; `None` is an empty socket.
    pub sockets: Vec<Option<String>>,
    pub enchantments: Vec<Enchantment>,
    /// Weapon only: an `imprints::weapon_imprints()` id.
    pub imprints: Vec<String>,
    /// `(current, max)`; `None` mints the condition from the template and material.
    pub condition: Option<(f64, f64)>,
    pub name: Option<String>,
    pub origin: Origin,
}

impl ItemSpec {
    /// A Minted Magic or Rare piece with its lines.
    pub fn minted(template: u16, material: u16, rarity: Rarity, lines: Vec<Line>) -> ItemSpec {
        ItemSpec {
            template,
            material,
            rarity,
            record: None,
            lines,
            sockets: Vec::new(),
            enchantments: Vec::new(),
            imprints: Vec::new(),
            condition: None,
            name: None,
            origin: Origin::Minted,
        }
    }

    fn gear_spec(&self) -> GearSpec {
        match self.rarity {
            Rarity::Legendary => GearSpec {
                template: f64::from(self.template),
                material: f64::from(self.material),
                rarity: "legendary".to_owned(),
                lines: Vec::new(),
                record: self.record.clone(),
            },
            Rarity::Common => GearSpec::lines_of(
                f64::from(self.template),
                f64::from(self.material),
                "common",
                self.lines.iter().map(Line::to_value).collect(),
            ),
            Rarity::Magic | Rarity::Rare => GearSpec::lines_of(
                f64::from(self.template),
                f64::from(self.material),
                if self.rarity == Rarity::Magic {
                    "magic"
                } else {
                    "rare"
                },
                self.lines.iter().map(Line::to_value).collect(),
            ),
        }
    }

    /// The game item record: the strict builder for a Minted piece, the lenient one for an Imported.
    ///
    /// A Minted Common piece is built in `theory_character`'s key order (name, group, templateIndex,
    /// material, condition, a null `equipSlot`, `affixes`, `sockets`) so the two records are
    /// byte-identical; [`ItemSpec::mint_for_slot`] then replaces the null slot in place. A Common carries
    /// no lines: `common_item` refuses them.
    pub fn mint(&self) -> Result<Value, GearFault> {
        let mut item = match (self.origin, self.rarity) {
            (Origin::Imported, _) => loose_item(&self.gear_spec())?,
            (Origin::Minted, Rarity::Common) => common_item(&self.gear_spec())?,
            (Origin::Minted, _) => build_item(&self.gear_spec())?,
        };
        if self.origin == Origin::Minted && self.rarity == Rarity::Common {
            // The slot placeholder sits before `affixes`/`sockets`, which is where `theory_character`
            // writes it; `mint_for_slot` replaces it in place. Only a Minted Common is rebuilt this way:
            // an Imported Common keeps its own lines (`loose_item` already laid them).
            item.set("equipSlot", Null);
            item.set("affixes", Arr(Vec::new()));
        }
        let sockets: Vec<Option<String>> = self.sockets.clone();
        attach_sockets(&mut item, &sockets);
        attach_enchantments(
            &mut item,
            &self
                .enchantments
                .iter()
                .map(|e| (f64::from(e.kind), Some(f64::from(e.param))))
                .collect::<Vec<_>>(),
        );
        if let Some((current, max)) = self.condition {
            item.set("currentCondition", Num(current));
            item.set("maxCondition", Num(max));
        }
        if let Some(name) = &self.name {
            item.set("name", Str(name.clone()));
        }
        Ok(item)
    }

    /// [`ItemSpec::mint`] with the wear slot stamped. A Common's placeholder is replaced in place, so a
    /// Minted Common keeps the theory item's key order.
    fn mint_for_slot(&self, slot: Slot) -> Result<Value, GearFault> {
        let mut item = self.mint()?;
        item.set("equipSlot", Num(f64::from(slot.0)));
        Ok(item)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gear {
    /// Slot index → piece, ordered by slot.
    pub slots: BTreeMap<Slot, ItemSpec>,
}

impl Gear {
    pub fn empty() -> Gear {
        Gear {
            slots: BTreeMap::new(),
        }
    }
    pub fn main_hand(&self) -> Option<&ItemSpec> {
        self.slots.get(&Slot::right_hand())
    }
}

/// The Firmament: `Unknown` when an import found nothing (never "no stars"), a `Tree` otherwise.
#[derive(Debug, Clone, PartialEq)]
pub enum Sky {
    Unknown,
    Tree(Tree),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FirmamentSpec {
    pub sky: Sky,
    /// A `firmament::build_ids()` id.
    pub preset: String,
    pub budget: Option<Budget>,
}

impl FirmamentSpec {
    pub fn none() -> FirmamentSpec {
        FirmamentSpec {
            sky: Sky::Unknown,
            preset: "longblade".to_owned(),
            budget: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Build {
    /// Display only; ≤ 64 bytes; not priced and not in the eval key.
    pub name: String,
    /// File only; not in the share code.
    pub notes: String,
    pub character: CharacterSpec,
    pub gear: Gear,
    pub firmament: FirmamentSpec,
    pub scenario: ScenarioSpec,
    /// Optional imported bag pieces for comparison; never priced and never shared.
    pub stash: Vec<ItemSpec>,
}

/// Why a build cannot be priced.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    Invalid(Vec<Issue>),
    Gear(Slot, GearFault),
    Firmament(ApplyFault),
    Scenario(crate::analyze::ScenarioFault),
    /// A target body the typed spec could not build (its own sentence).
    Target(String),
    Core(CoreFault),
    /// An edit the Forge's own previews refused.
    Edit(crate::edit::EditFault),
}

impl Fault {
    pub fn message(&self) -> String {
        match self {
            Fault::Invalid(issues) => issues
                .iter()
                .map(|i| i.message.clone())
                .collect::<Vec<_>>()
                .join("; "),
            Fault::Gear(_, fault) => fault.message(),
            Fault::Firmament(fault) => fault.message(),
            Fault::Scenario(fault) => fault.message(),
            Fault::Target(why) => why.clone(),
            Fault::Core(fault) => fault.message(),
            Fault::Edit(fault) => fault.message(),
        }
    }
}

// ─── validation ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Where an issue sits, so a GUI can mark the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldPath {
    Level,
    Race,
    Stat(u8),
    Skill(u8),
    Path,
    Slot(Slot),
    Line(Slot, u8),
    Socket(Slot, u8),
    Enchant(Slot, u8),
    Imprint(Slot, u8),
    Condition(Slot),
    Career(CareerField),
    Tree,
    Scenario(&'static str),
    Name,
}

/// Every issue [`validate`] reports. One variant per rule, so a test can name each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCode {
    NonFinite,
    Negative,
    LevelOutOfRange,
    UnknownRace,
    StatAboveCap,
    UnknownSkill,
    DuplicateSkill,
    TooManyMastered,
    UnknownPath,
    UnknownGem,
    UnknownTrait,
    UnknownAffixKind,
    UnknownImprint,
    UnknownEnchantment,
    TooManyEnchantments,
    TooManySockets,
    TooManyLines,
    TooManyImprints,
    CommonCarriesLines,
    WrongSlotGroup,
    HandLawConflict,
    Gear,
    TreeFault,
    RatioOutOfRange,
    PlayersBelowOne,
    AboveLimit,
    ImportedFailsStrict,
    SkyUnknown,
    CareerUnknown,
    RenownUnknown,
    Unmodelled14631,
    NameTooLong,
    UnknownBuild,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub path: FieldPath,
    pub severity: Severity,
    pub code: IssueCode,
    pub message: String,
}

fn issue(
    path: FieldPath,
    severity: Severity,
    code: IssueCode,
    message: impl Into<String>,
) -> Issue {
    Issue {
        path,
        severity,
        code,
        message: message.into(),
    }
}

const PATH_KEYS: [&str; 15] = [
    "blademaster",
    "warblade",
    "vanguard",
    "ranger",
    "bladedancer",
    "bloodletter",
    "cutthroat",
    "assassin",
    "shadowdancer",
    "juggernaut",
    "woodsman",
    "berserker",
    "crusader",
    "brawler",
    "windrunner",
];

fn known_path(path: &str) -> bool {
    PATH_KEYS.contains(&path)
}

/// The slots a group's own table lets a template be worn in. A compact reading of `SLOT_RULES`, kept
/// so a GUI can refuse a piece in the wrong place; the mint itself does not depend on it. A real slot is
/// always in `0..=26`; a slot outside it is refused by [`validate`] before this is asked.
fn slot_accepts(group: &str, template: u16, slot: Slot) -> bool {
    let t = i64::from(template);
    let s = i64::from(slot.0);
    match group {
        "Weapons" => s == 19 || s == 21,
        "Armor" => match t {
            102 => s == 18,
            103 => s == 20,
            104 => s == 23,
            105 => s == 15,
            106 => s == 13,
            107 => s == 12,
            108 => s == 26,
            109..=112 => s == 21,
            _ => false,
        },
        "Jewellery" => match t {
            133 | 138 | 139 => s == 0 || s == 1,
            134 => s == 6 || s == 7,
            135 => s == 4 || s == 5,
            136 => s == 2 || s == 3,
            137 => s == 8 || s == 9,
            _ => false,
        },
        // Clothing is shown on the body; any real (0..=26) slot except a hand one is accepted.
        "MensClothing" | "WomensClothing" => (0..=26).contains(&s) && s != 19 && s != 21,
        _ => false,
    }
}

fn finite(path: &FieldPath, value: f64, out: &mut Vec<Issue>) -> bool {
    if value.is_finite() {
        true
    } else {
        out.push(issue(
            path.clone(),
            Severity::Error,
            IssueCode::NonFinite,
            "a number must be finite",
        ));
        false
    }
}

fn non_negative(path: &FieldPath, value: f64, out: &mut Vec<Issue>) {
    if finite(path, value, out) && value < 0.0 {
        out.push(issue(
            path.clone(),
            Severity::Error,
            IssueCode::Negative,
            "a number must not be negative",
        ));
    }
}

fn ratio(code: IssueCode, key: &'static str, value: f64, out: &mut Vec<Issue>) {
    let path = FieldPath::Scenario(key);
    if finite(&path, value, out) && !(0.0..=1.0).contains(&value) {
        out.push(issue(
            path,
            Severity::Error,
            code,
            format!("{key} must be between 0 and 1"),
        ));
    }
}

/// Check every field and answer every issue at once. Nothing here panics on the typed data.
///
/// The upper bounds below are the port's own, documented here: `health` and `blowX` are positive but a
/// target past a billion HP is not a target; `players` is a party size (at most 1,000); `potencyPct`
/// and `pierce` are percentages or flat points a piece can roll (at most 1,000); `stacks` is the model's
/// own clamp (0..=5); an imported piece's lines and a weapon's imprints are capped at eight (the echo
/// power cap), because no game-minted piece carries more.
const MAX_HEALTH: f64 = 1_000_000_000.0;
const MAX_PLAYERS: f64 = 1_000.0;
/// The Firmament's stars are 98 combat + craft; a purse past this is not a real tree budget.
const MAX_PURSE: f64 = 1_000.0;
const MAX_BLOW_X: f64 = 1_000.0;
const MAX_POTENCY_PCT: f64 = 1_000.0;
const MAX_PIERCE: f64 = 1_000.0;
const MAX_STACKS: f64 = 5.0;
const MAX_IMPORTED_LINES: usize = 8;
const MAX_IMPRINTS: usize = crate::model_blow::MAX_ECHO_POWERS;

pub fn validate(b: &Build) -> Vec<Issue> {
    let mut out = Vec::new();
    if b.name.len() > 64 {
        out.push(issue(
            FieldPath::Name,
            Severity::Error,
            IssueCode::NameTooLong,
            "a build name is at most 64 bytes",
        ));
    }
    let c = &b.character;
    non_negative(&FieldPath::Level, c.level, &mut out);
    if c.level.is_finite() && !(1.0..=LEVEL_CAP).contains(&c.level) {
        out.push(issue(
            FieldPath::Level,
            Severity::Error,
            IssueCode::LevelOutOfRange,
            format!("a level is 1..={LEVEL_CAP}"),
        ));
    }
    if !(1..=8).contains(&c.race.0) {
        out.push(issue(
            FieldPath::Race,
            Severity::Error,
            IssueCode::UnknownRace,
            "a race is one of the eight RACE_KEYS",
        ));
    }
    for (i, value) in c.stats.iter().enumerate() {
        let path = FieldPath::Stat(i as u8);
        non_negative(&path, *value, &mut out);
        if value.is_finite() && *value > MAX_ENEMY_TYPE_BONUS {
            out.push(issue(
                path,
                Severity::Error,
                IssueCode::StatAboveCap,
                format!("a stat is at most {MAX_ENEMY_TYPE_BONUS}"),
            ));
        }
    }
    for (i, value) in c.skills.iter().enumerate() {
        non_negative(&FieldPath::Skill(i as u8), *value, &mut out);
    }
    let mut seen = std::collections::BTreeSet::new();
    for id in &c.mastered {
        if *id > 34 {
            out.push(issue(
                FieldPath::Skill(*id),
                Severity::Error,
                IssueCode::UnknownSkill,
                format!("no skill {id}"),
            ));
        }
        if !seen.insert(*id) {
            out.push(issue(
                FieldPath::Skill(*id),
                Severity::Error,
                IssueCode::DuplicateSkill,
                format!("skill {id} is mastered twice"),
            ));
        }
    }
    if c.mastered.len() > 35 {
        out.push(issue(
            FieldPath::Skill(0),
            Severity::Error,
            IssueCode::TooManyMastered,
            "at most 35 mastered skills",
        ));
    }
    if let Some(path) = &c.martial_path {
        if !known_path(path) {
            out.push(issue(
                FieldPath::Path,
                Severity::Error,
                IssueCode::UnknownPath,
                format!("no martial path \"{path}\""),
            ));
        }
    }
    // The character's own numbers the model reads.
    non_negative(&FieldPath::Scenario("reflexes"), c.reflexes, &mut out);
    if let Some(renown) = c.renown {
        non_negative(&FieldPath::Scenario("renown"), renown, &mut out);
    }
    for (key, fact) in [
        ("vitals.maxHealth", c.vitals.max_health),
        ("vitals.maxMagicka", c.vitals.max_magicka),
        ("vitals.health", c.vitals.health),
        ("vitals.magicka", c.vitals.magicka),
        ("vitals.spellPointBitfield", c.vitals.spell_point_bitfield),
        ("vitals.hitPointsPerLevel", c.vitals.hit_points_per_level),
    ] {
        if let Some(v) = fact.value() {
            non_negative(&FieldPath::Scenario(key), v, &mut out);
        }
    }
    // A career that names none still has the theory default; an explicit one must be finite.
    if let Some(career) = &c.career {
        for (field, value) in &career.fields {
            non_negative(&FieldPath::Career(*field), *value, &mut out);
        }
    }
    // A budget can only be judged when it is known.
    if let Some(budget) = b.firmament.budget {
        // A budget is a purse of whole stars, and both purses must be real numbers.
        for (key, value) in [
            ("firmament.budget.stars", budget.stars),
            ("firmament.budget.craft", budget.craft),
        ] {
            bounded(&FieldPath::Scenario(key), value, 0.0, MAX_PURSE, &mut out);
        }
    }
    if let (Sky::Tree(tree), Some(budget)) = (&b.firmament.sky, b.firmament.budget) {
        if budget.stars.is_finite() && budget.craft.is_finite() {
            if let Some(fault) = tree_fault_of(tree, budget) {
                out.push(issue(
                    FieldPath::Tree,
                    Severity::Error,
                    IssueCode::TreeFault,
                    match fault {
                        TreeFault::Key => "the tree has a key the sky has not",
                        TreeFault::Start => "the tree has no sign the sky has",
                        TreeFault::Path => "a star is not joined to the sign",
                        TreeFault::Points => "the tree costs more than the purses hold",
                    },
                ));
            }
        }
    }
    if b.firmament.sky == Sky::Unknown {
        out.push(issue(
            FieldPath::Tree,
            Severity::Warning,
            IssueCode::SkyUnknown,
            "the sky is unknown: no Firmament is priced",
        ));
    }
    if b.firmament.preset.is_empty()
        || crate::firmament::build_by_id(&Str(b.firmament.preset.clone())).is_none()
    {
        out.push(issue(
            FieldPath::Scenario("firmament.preset"),
            Severity::Error,
            IssueCode::UnknownBuild,
            "no such Firmament preset",
        ));
    }
    if c.career.is_none() {
        out.push(issue(
            FieldPath::Scenario("career"),
            Severity::Warning,
            IssueCode::CareerUnknown,
            "no career record: the theory record is used",
        ));
    }
    if c.renown.is_none() {
        out.push(issue(
            FieldPath::Scenario("renown"),
            Severity::Warning,
            IssueCode::RenownUnknown,
            "Renown is unknown: maxima stay incomplete",
        ));
    }
    if b.scenario.game_build.as_str() == crate::model_blow::DEFAULT_GAME_BUILD {
        out.push(issue(
            FieldPath::Scenario("gameBuild"),
            Severity::Warning,
            IssueCode::Unmodelled14631,
            "14631 mechanics the model leaves out are not priced",
        ));
    }
    // Gear: each piece's group against its slot, the hand law, and the strict mint for a Minted piece.
    for (slot, item) in &b.gear.slots {
        let path = FieldPath::Slot(*slot);
        if slot.0 > 26 {
            out.push(issue(
                path.clone(),
                Severity::Error,
                IssueCode::WrongSlotGroup,
                format!("slot {} is outside the 27-slot table", slot.0),
            ));
        }
        let group = item_group(f64::from(item.template));
        if let Some(group) = group {
            if slot.0 <= 26 && !slot_accepts(group, item.template, *slot) {
                out.push(issue(
                    path.clone(),
                    Severity::Error,
                    IssueCode::WrongSlotGroup,
                    format!("a {group} piece cannot be worn in slot {}", slot.0),
                ));
            }
        }
        for (i, line) in item.lines.iter().enumerate() {
            non_negative(&FieldPath::Line(*slot, i as u8), line.value, &mut out);
            if AffixKind::from_name(line.kind.as_str()).is_none() {
                // The typed kind is always a registry name; this arm names a decoded kind outside it.
                out.push(issue(
                    FieldPath::Line(*slot, i as u8),
                    Severity::Error,
                    IssueCode::UnknownAffixKind,
                    "an affix kind is one of AFFIX_KIND_NAMES",
                ));
            }
            if let Some(Param::Id(id)) = &line.param {
                if !id.is_finite() {
                    out.push(issue(
                        FieldPath::Line(*slot, i as u8),
                        Severity::Error,
                        IssueCode::NonFinite,
                        "a skill param must be finite",
                    ));
                } else if *id < 0.0 || *id > 34.0 {
                    out.push(issue(
                        FieldPath::Line(*slot, i as u8),
                        Severity::Error,
                        IssueCode::UnknownSkill,
                        "a skill param is 0..=34",
                    ));
                }
            }
        }
        if item.rarity == Rarity::Common && !item.lines.is_empty() {
            let severity = match item.origin {
                Origin::Minted => Severity::Error,
                Origin::Imported => Severity::Warning,
            };
            out.push(issue(
                FieldPath::Line(*slot, 0),
                severity,
                IssueCode::CommonCarriesLines,
                "a common piece carries no affixes",
            ));
        }
        if item.origin == Origin::Imported && item.lines.len() > MAX_IMPORTED_LINES {
            out.push(issue(
                FieldPath::Line(*slot, 0),
                Severity::Error,
                IssueCode::TooManyLines,
                format!("at most {MAX_IMPORTED_LINES} lines on an imported piece"),
            ));
        }
        if item.sockets.len() as f64 > sockets_for(&Num(f64::from(item.template))) {
            out.push(issue(
                FieldPath::Socket(*slot, 0),
                Severity::Error,
                IssueCode::TooManySockets,
                "more sockets than the template holds",
            ));
        }
        for (i, gem) in item.sockets.iter().enumerate() {
            if let Some(gem) = gem {
                if !ALL_GEM_IDS.contains(&gem.as_str()) {
                    out.push(issue(
                        FieldPath::Socket(*slot, i as u8),
                        Severity::Error,
                        IssueCode::UnknownGem,
                        format!("no gem \"{gem}\""),
                    ));
                }
            }
        }
        if item.enchantments.len() as f64 > ITEM_ENCHANTMENT_MAX {
            out.push(issue(
                FieldPath::Enchant(*slot, 0),
                Severity::Error,
                IssueCode::TooManyEnchantments,
                format!("at most {ITEM_ENCHANTMENT_MAX} enchantments"),
            ));
        }
        for (i, e) in item.enchantments.iter().enumerate() {
            if !crate::generated::enchantments::REGISTERED_ENCHANTMENT_TYPES
                .contains(&f64::from(e.kind))
            {
                out.push(issue(
                    FieldPath::Enchant(*slot, i as u8),
                    Severity::Error,
                    IssueCode::UnknownEnchantment,
                    format!("no enchantment kind {}", e.kind),
                ));
            }
        }
        if let Some((current, max)) = item.condition {
            non_negative(&FieldPath::Condition(*slot), current, &mut out);
            non_negative(&FieldPath::Condition(*slot), max, &mut out);
            if current.is_finite() && max.is_finite() && current > max {
                out.push(issue(
                    FieldPath::Condition(*slot),
                    Severity::Error,
                    IssueCode::Negative,
                    "a condition's current value is at most its maximum",
                ));
            }
        }
        if item.imprints.len() > MAX_IMPRINTS {
            out.push(issue(
                FieldPath::Imprint(*slot, 0),
                Severity::Error,
                IssueCode::TooManyImprints,
                format!("at most {MAX_IMPRINTS} imprints"),
            ));
        }
        for (i, id) in item.imprints.iter().enumerate() {
            if !imprints::weapon_imprints()
                .iter()
                .any(|r| r.get("id").is_str(id))
            {
                out.push(issue(
                    FieldPath::Imprint(*slot, i as u8),
                    Severity::Error,
                    IssueCode::UnknownImprint,
                    format!("no weapon imprint \"{id}\""),
                ));
            }
        }
        match item.mint() {
            Ok(value) => {
                let ctx = crate::forge_gear::shipped_ctx();
                if *slot == Slot::right_hand() {
                    if !crate::gear::can_hold_main_hand(&value, &ctx) {
                        out.push(issue(
                            path.clone(),
                            Severity::Error,
                            IssueCode::HandLawConflict,
                            "that piece cannot be held in the main hand",
                        ));
                    }
                } else if *slot == Slot::left_hand()
                    && !crate::gear::can_hold_off_hand(&value, &ctx)
                {
                    out.push(issue(
                        path.clone(),
                        Severity::Error,
                        IssueCode::HandLawConflict,
                        "that piece cannot be held in the off hand",
                    ));
                }
            }
            Err(fault) => match item.origin {
                Origin::Minted => out.push(issue(
                    path.clone(),
                    Severity::Error,
                    IssueCode::Gear,
                    fault.message(),
                )),
                Origin::Imported => out.push(issue(
                    path.clone(),
                    Severity::Warning,
                    IssueCode::ImportedFailsStrict,
                    fault.message(),
                )),
            },
        }
    }
    // The hand law across both hands, read from the same `item_hands_of` the wear uses: a two-hander in
    // either hand leaves no room for the other, a dual build needs an off hand the law lets be held left,
    // and a pair needs one pistol in the main hand (read from the hand record, not a template id).
    let right = b.gear.slots.get(&Slot::right_hand());
    let left = b.gear.slots.get(&Slot::left_hand());
    let hands = b.scenario.hands;
    let ctx = crate::forge_gear::shipped_ctx();
    let hand_record = |item: &ItemSpec| {
        let group = crate::forge_gear::item_group(f64::from(item.template)).unwrap_or("Weapons");
        let mut out = crate::value::Value::Obj(vec![]);
        out.set("group", crate::value::Value::Str(group.to_owned()));
        out.set(
            "templateIndex",
            crate::value::Value::Num(f64::from(item.template)),
        );
        out
    };
    let two_handed = |item: Option<&ItemSpec>| {
        item.map(|it| crate::gear::is_two_handed(&hand_record(it), &ctx))
            .unwrap_or(false)
    };
    let holds_off = |item: Option<&ItemSpec>| {
        item.map(|it| crate::gear::can_hold_off_hand(&hand_record(it), &ctx))
            .unwrap_or(false)
    };
    let holds_main = |item: Option<&ItemSpec>| {
        item.map(|it| crate::gear::can_hold_main_hand(&hand_record(it), &ctx))
            .unwrap_or(false)
    };
    match hands {
        crate::scenario::Hands::Main => {
            // The off hand is not priced as a weapon: a weapon there would make the card's wear a fiction, but a
            // shield or other left-hand piece (armour, clothing, jewellery) is fine — the model prices the main
            // hand's swings and the worn shield still folds into the gear stats.
            if left.is_some_and(|it| {
                crate::forge_gear::item_group(f64::from(it.template)) == Some("Weapons")
            }) {
                out.push(issue(
                    FieldPath::Slot(Slot::left_hand()),
                    Severity::Error,
                    IssueCode::HandLawConflict,
                    "a main-hand build prices one weapon: move the off-hand weapon or choose Dual/Pair",
                ));
            }
        }
        crate::scenario::Hands::Dual => {
            if (two_handed(right) && left.is_some()) || (two_handed(left) && right.is_some()) {
                out.push(issue(
                    FieldPath::Slot(Slot::right_hand()),
                    Severity::Error,
                    IssueCode::HandLawConflict,
                    "a two-handed weapon leaves no off hand",
                ));
            }
            if left.is_some() && !holds_off(left) {
                out.push(issue(
                    FieldPath::Slot(Slot::left_hand()),
                    Severity::Error,
                    IssueCode::HandLawConflict,
                    "that piece cannot be held in the off hand",
                ));
            }
        }
        crate::scenario::Hands::Pair => {
            // A pair is one pistol in each hand: both must be the pistol the hand law lets either way.
            let right_pistol = right.is_some_and(|it| {
                it.template == crate::generated::item_facts::PISTOLET_TEMPLATE as u16
            });
            let left_pistol = left.is_some_and(|it| {
                it.template == crate::generated::item_facts::PISTOLET_TEMPLATE as u16
            });
            if !right_pistol || !holds_main(right) {
                out.push(issue(
                    FieldPath::Slot(Slot::right_hand()),
                    Severity::Error,
                    IssueCode::HandLawConflict,
                    "a paired build needs a Pistolet in the main hand",
                ));
            }
            if !left_pistol || !holds_off(left) {
                out.push(issue(
                    FieldPath::Slot(Slot::left_hand()),
                    Severity::Error,
                    IssueCode::HandLawConflict,
                    "a paired build needs a Pistolet in the off hand",
                ));
            }
        }
    }
    // Scenario numbers.
    let s = &b.scenario;
    ratio(
        IssueCode::RatioOutOfRange,
        "healthShare",
        s.health_share,
        &mut out,
    );
    ratio(
        IssueCode::RatioOutOfRange,
        "attackerHealthShare",
        s.attacker_health_share,
        &mut out,
    );
    ratio(
        IssueCode::RatioOutOfRange,
        "backstabUptime",
        s.backstab_uptime,
        &mut out,
    );
    bounded(
        &FieldPath::Scenario("health"),
        s.health,
        0.0,
        MAX_HEALTH,
        &mut out,
    );
    bounded(
        &FieldPath::Scenario("stacks"),
        s.stacks,
        0.0,
        MAX_STACKS,
        &mut out,
    );
    bounded(
        &FieldPath::Scenario("potencyPct"),
        s.potency_pct,
        0.0,
        MAX_POTENCY_PCT,
        &mut out,
    );
    bounded(
        &FieldPath::Scenario("pierce"),
        s.pierce,
        0.0,
        MAX_PIERCE,
        &mut out,
    );
    match &s.target {
        crate::scenario::TargetSpec::Reference { level, .. } => {
            check_level(*level, &mut out);
        }
        crate::scenario::TargetSpec::Boss {
            level,
            health,
            armor,
            traits,
            mobile,
        } => {
            non_negative(&FieldPath::Scenario("target.level"), *level, &mut out);
            bounded(
                &FieldPath::Scenario("target.health"),
                *health,
                0.0,
                MAX_HEALTH,
                &mut out,
            );
            non_negative(&FieldPath::Scenario("target.armor"), *armor, &mut out);
            for t in traits {
                check_trait(*t);
            }
            if let Some(mobile) = mobile {
                // A mobile body is the game's stand-in; a type with none cannot be priced.
                if crate::mint::stand_in_target(f64::from(*mobile), &crate::boot::Boot::shipped())
                    .is_err()
                {
                    out.push(issue(
                        FieldPath::Scenario("target.mobile"),
                        Severity::Error,
                        IssueCode::UnknownTrait,
                        format!("no stand-in body for mobile type {mobile}"),
                    ));
                }
            }
        }
        crate::scenario::TargetSpec::Gate {
            level,
            players,
            blow_x,
            health,
            traits,
        } => {
            check_level(*level, &mut out);
            check_players(*players, &mut out);
            bounded(
                &FieldPath::Scenario("target.blowX"),
                *blow_x,
                0.0,
                MAX_BLOW_X,
                &mut out,
            );
            if let Some(health) = health {
                bounded(
                    &FieldPath::Scenario("target.health"),
                    *health,
                    0.0,
                    MAX_HEALTH,
                    &mut out,
                );
            }
            for t in traits {
                check_trait(*t);
            }
        }
        crate::scenario::TargetSpec::Encounter {
            level,
            players,
            traits,
            ..
        } => {
            check_level(*level, &mut out);
            check_players(*players, &mut out);
            for t in traits {
                check_trait(*t);
            }
        }
    }
    for t in &s.traits {
        check_trait(*t);
    }
    out
}

fn check_trait(_t: crate::scenario::Trait) {
    // A typed trait is always one the generated table names, so there is nothing to refuse here; the
    // `UnknownTrait` code exists for a decoder that could still name one.
}

fn check_level(level: Option<f64>, out: &mut Vec<Issue>) {
    if let Some(level) = level {
        let path = FieldPath::Scenario("target.level");
        non_negative(&path, level, out);
        if level.is_finite() && !(1.0..=LEVEL_CAP).contains(&level) {
            out.push(issue(
                path,
                Severity::Error,
                IssueCode::LevelOutOfRange,
                format!("a level is 1..={LEVEL_CAP}"),
            ));
        }
    }
}

fn check_players(players: f64, out: &mut Vec<Issue>) {
    let path = FieldPath::Scenario("target.players");
    if finite(&path, players, out) && players < 1.0 {
        out.push(issue(
            path,
            Severity::Error,
            IssueCode::PlayersBelowOne,
            "players is at least 1",
        ));
    } else if players.is_finite() && players > MAX_PLAYERS {
        out.push(issue(
            path,
            Severity::Error,
            IssueCode::AboveLimit,
            format!("players is at most {MAX_PLAYERS}"),
        ));
    }
}

/// A finite number in `[low, high]`, reporting `NonFinite`, `Negative` (below zero) or `AboveLimit`.
fn bounded(path: &FieldPath, value: f64, low: f64, high: f64, out: &mut Vec<Issue>) {
    if !finite(path, value, out) {
        return;
    }
    if value < low {
        out.push(issue(
            path.clone(),
            Severity::Error,
            IssueCode::Negative,
            format!("{} is at least {low}", label(path)),
        ));
    } else if value > high {
        out.push(issue(
            path.clone(),
            Severity::Error,
            IssueCode::AboveLimit,
            format!("{} is at most {high}", label(path)),
        ));
    }
}

fn label(path: &FieldPath) -> String {
    match path {
        FieldPath::Scenario(key) => (*key).to_owned(),
        _ => "the value".to_owned(),
    }
}

/// The errors only; an empty list means [`to_character`] may price.
pub fn errors(b: &Build) -> Vec<Issue> {
    validate(b)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect()
}

// ─── canonical ──────────────────────────────────────────────────────

fn zero(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        value
    }
}

/// Normalize what the model cannot tell apart: `-0` becomes `0` everywhere, `mastered` is sorted, and a
/// piece's trailing empty sockets are dropped. A canonical build prices identically to its input, and
/// [`crate::share::encode`] writes the canonical form so two equal builds share one code.
pub fn canonical(b: &Build) -> Build {
    let mut out = b.clone();
    let c = &mut out.character;
    c.level = zero(c.level);
    for v in &mut c.stats {
        *v = zero(*v);
    }
    for v in &mut c.skills {
        *v = zero(*v);
    }
    c.reflexes = zero(c.reflexes);
    c.mastered.sort_unstable();
    if let Some(career) = c.career.as_mut() {
        for value in career.fields.values_mut() {
            *value = zero(*value);
        }
    }
    for fact in [
        &mut c.vitals.max_health,
        &mut c.vitals.max_magicka,
        &mut c.vitals.health,
        &mut c.vitals.magicka,
        &mut c.vitals.spell_point_bitfield,
        &mut c.vitals.hit_points_per_level,
    ] {
        if let crate::sidebar::Fact::Known(value) = fact {
            *value = zero(*value);
        }
    }
    if let Some(renown) = c.renown.as_mut() {
        *renown = zero(*renown);
    }
    for item in out.gear.slots.values_mut() {
        for line in &mut item.lines {
            line.value = zero(line.value);
            if let Some(Param::Id(id)) = line.param.as_mut() {
                *id = zero(*id);
            }
        }
        while item.sockets.last().is_some_and(Option::is_none) {
            item.sockets.pop();
        }
        if let Some((current, max)) = item.condition.as_mut() {
            *current = zero(*current);
            *max = zero(*max);
        }
    }
    if let Some(budget) = out.firmament.budget.as_mut() {
        budget.stars = zero(budget.stars);
        budget.craft = zero(budget.craft);
    }
    let s = &mut out.scenario;
    for value in [
        &mut s.health,
        &mut s.stacks,
        &mut s.health_share,
        &mut s.attacker_health_share,
        &mut s.backstab_uptime,
        &mut s.potency_pct,
        &mut s.pierce,
    ] {
        *value = zero(*value);
    }
    match &mut s.target {
        crate::scenario::TargetSpec::Reference { level, .. } => normalize_opt(level),
        crate::scenario::TargetSpec::Boss {
            level,
            health,
            armor,
            ..
        } => {
            *level = zero(*level);
            *health = zero(*health);
            *armor = zero(*armor);
        }
        crate::scenario::TargetSpec::Gate {
            level,
            players,
            blow_x,
            health,
            ..
        } => {
            normalize_opt(level);
            *players = zero(*players);
            *blow_x = zero(*blow_x);
            normalize_opt(health);
        }
        crate::scenario::TargetSpec::Encounter { level, players, .. } => {
            normalize_opt(level);
            *players = zero(*players);
        }
    }
    out
}

fn normalize_opt(value: &mut Option<f64>) {
    if let Some(inner) = value.as_mut() {
        *inner = zero(*inner);
    }
}

// ─── to the Value world ─────────────────────────────────────────────

fn stat_names() -> [&'static str; 8] {
    [
        "strength",
        "intelligence",
        "willpower",
        "agility",
        "endurance",
        "personality",
        "speed",
        "luck",
    ]
}

fn item_with_slot(item: &ItemSpec, slot: Slot) -> Result<Value, Fault> {
    item.mint_for_slot(slot)
        .map_err(|fault| Fault::Gear(slot, fault))
}

/// The in-memory save record [`to_character`] feeds `character_from_save`. It never leaves the crate.
fn save_record(b: &Build) -> Result<Value, Fault> {
    let c = &b.character;
    // `None` is a character with no career record (as a save without `career` imports): the record stays null.
    // A hand-made build starts from `CharacterSpec::theory()`, whose career is explicit.
    let mut stats = Obj(vec![]);
    for (name, value) in stat_names().iter().zip(c.stats.iter()) {
        stats.set(name, Num(*value));
    }
    let mut record = Obj(vec![]);
    record.set("level", Num(c.level));
    record.set("raceId", Num(f64::from(c.race.0)));
    record.set("race", Str(c.race.key()));
    record.set("gender", Str(c.gender.as_str().to_owned()));
    record.set(
        "career",
        c.career
            .as_ref()
            .map_or(crate::value::Value::Null, |career| career.to_value()),
    );
    record.set("reflexes", Num(c.reflexes));
    record.set("stats", stats);
    record.set("skills", Arr(c.skills.iter().copied().map(Num).collect()));
    record.set("masterSkills", Bool(c.master_skills));
    record.set(
        "masteredSkills",
        Arr(c.mastered.iter().map(|id| Num(f64::from(*id))).collect()),
    );
    record.set(
        "martialPath",
        c.martial_path
            .as_deref()
            .map_or(Null, |p| Str(p.to_owned())),
    );
    for (key, fact) in [
        ("health", c.vitals.health),
        ("maxHealth", c.vitals.max_health),
        ("magicka", c.vitals.magicka),
        ("maxMagicka", c.vitals.max_magicka),
    ] {
        if let Some(value) = fact.value() {
            record.set(key, Num(value));
        }
    }
    let mut items = Vec::new();
    for (slot, item) in &b.gear.slots {
        items.push(item_with_slot(item, *slot)?);
    }
    record.set("items", Arr(items));
    Ok(record)
}

/// The priced character: every piece minted, the in-memory record normalized by `character_from_save`,
/// and the Firmament tree folded on when `Sky::Tree`. The build is not mutated.
pub fn to_character(b: &Build) -> Result<Value, Fault> {
    let record = save_record(b)?;
    let opts = Obj(vec![
        ("online".to_owned(), Bool(b.character.online)),
        (
            "martialPath".to_owned(),
            b.character
                .martial_path
                .as_deref()
                .map_or(Undefined, |p| Str(p.to_owned())),
        ),
    ]);
    let ch = crate::save::character_from_save(&record, &opts);
    match &b.firmament.sky {
        Sky::Unknown => Ok(ch),
        Sky::Tree(tree) => {
            crate::forge::apply_tree_to_character(&ch, &Str(b.firmament.preset.clone()), tree)
                .map_err(Fault::Firmament)
        }
    }
}

/// The scenario record: the typed scenario plus the main hand's imprints, lifted to the power records
/// `analyze` reads. Errors only from a target body the typed spec cannot build.
pub fn to_scenario(b: &Build, ch: &Value) -> Result<Value, Fault> {
    let mut scenario = scenario_of(&b.scenario, ch).map_err(Fault::Target)?;
    if let Some(item) = b.gear.main_hand() {
        if !item.imprints.is_empty() {
            let powers: Vec<Value> = item
                .imprints
                .iter()
                .filter_map(|id| {
                    imprints::weapon_imprints()
                        .iter()
                        .find(|r| r.get("id").is_str(id))
                        .map(|r| r.get("power").clone())
                })
                .collect();
            scenario.set("imprints", Arr(powers));
        }
    }
    Ok(scenario)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::ScenarioSpec;

    fn theory_build() -> Build {
        let mut gear = Gear::empty();
        gear.slots.insert(
            Slot::right_hand(),
            ItemSpec::minted(123, 9, Rarity::Common, vec![]),
        );
        Build {
            name: "Level 45 theory long blade".to_owned(),
            notes: String::new(),
            character: CharacterSpec::theory(),
            gear,
            firmament: FirmamentSpec::none(),
            scenario: ScenarioSpec::theory(),
            stash: vec![],
        }
    }

    // The behavior tests (parity, every issue code, boundaries, the wrong slot) live in
    // `tests/build.rs`; these three read crate internals the integration target cannot.

    #[test]
    fn canonical_normalizes_without_moving_a_number() {
        let mut build = theory_build();
        build.character.stats[0] = -0.0;
        build.character.mastered = vec![34, 19, 29];
        let mut item = ItemSpec::minted(123, 9, Rarity::Common, vec![]);
        item.sockets = vec![None, Some("ruby".to_owned()), None];
        build.gear.slots.insert(Slot::right_hand(), item);
        let canon = canonical(&build);
        assert_eq!(canon.character.stats[0].to_bits(), 0.0f64.to_bits());
        assert_eq!(canon.character.mastered, vec![19, 29, 34]);
        assert_eq!(
            canon.gear.main_hand().unwrap().sockets,
            vec![None, Some("ruby".to_owned())]
        );
    }

    #[test]
    fn the_affix_kinds_round_trip_every_registry_name() {
        for name in AFFIX_KIND_NAMES {
            let kind = AffixKind::from_name(name).unwrap_or_else(|| panic!("kind {name} is typed"));
            assert_eq!(kind.as_str(), *name);
        }
        assert!(AffixKind::from_name("nope").is_none());
    }

    #[test]
    fn the_packed_character_is_a_pure_function_of_the_canonical_build() {
        let build = theory_build();
        let mut moved = build.clone();
        moved.character.mastered = vec![34, 19, 29];
        // `pack_character` is crate-private; the integration test exercises the public evaluator.
        let a = crate::evaluate::pack_character(&canonical(&build));
        let b = crate::evaluate::pack_character(&canonical(&moved));
        assert_eq!(a, b, "a canonical mastered order packs the same");
    }
}
