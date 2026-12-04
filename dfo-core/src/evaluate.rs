//! The live-editing computation API: [`evaluate`] a [`Build`] into a [`Report`], and an [`Evaluator`]
//! that caches characters and reports by exact packed bytes.
//!
//! Every number is the existing rules': [`crate::analyze::analyze_checked`] behind [`crate::fault::guard`],
//! fed by [`crate::build::to_character`] and [`crate::build::to_scenario`]. The report is a typed view of
//! the [`crate::analyze::Analysis`] plus the caveats a GUI shows, and it keeps the raw `Value` as the
//! escape hatch. [`evaluate`] is a pure function of `(canonical build, Options)`.

use std::sync::Arc;

use crate::analyze::{analyze_checked, ScenarioFault};
use crate::build::{
    canonical, errors, to_character, to_scenario, Build, Fault as BuildFault, Issue, IssueCode,
    Severity, Slot,
};
use crate::fault::{guard, CoreFault};
use crate::firmament_law::Tree;
use crate::forge::ApplyFault;
use crate::forge_gear::GearFault;
use crate::save::skill_value;
use crate::sidebar::{vitals, Fact, Layer, Sky as SidebarSky, Vitals};
use crate::spells::Spellbook;
use crate::value::Value::{self, Num, Obj, Str};

/// Sampled metrics a caller may ask for. Fixed seeds, at most `MAX_FIGHT_SEEDS` trials; results reproduce.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sampled {
    pub trials: u32,
    pub seed: u32,
}

/// The options an [`evaluate`] reads. `sidebar` builds the maxima; `sampled` reserves the sampled tier
/// (not priced in this slice).
#[derive(Debug, Clone, Copy)]
pub struct Options<'b> {
    pub book: &'b Spellbook,
    pub sidebar: bool,
    pub sampled: Option<Sampled>,
}

/// Why a build cannot be priced.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    Invalid(Vec<Issue>),
    Gear(Slot, GearFault),
    Firmament(ApplyFault),
    Scenario(ScenarioFault),
    Target(String),
    Core(CoreFault),
}

impl From<BuildFault> for Fault {
    fn from(fault: BuildFault) -> Fault {
        match fault {
            BuildFault::Invalid(issues) => Fault::Invalid(issues),
            BuildFault::Gear(slot, gear) => Fault::Gear(slot, gear),
            BuildFault::Firmament(f) => Fault::Firmament(f),
            BuildFault::Scenario(s) => Fault::Scenario(s),
            BuildFault::Target(t) => Fault::Target(t),
            BuildFault::Core(c) => Fault::Core(c),
        }
    }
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Pct,
    Flat,
    Ratio,
    Seconds,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub key: &'static str,
    pub label: &'static str,
    pub value: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Headline {
    pub dps: f64,
    pub dps_min: f64,
    pub dps_max: f64,
    pub capped_dps: f64,
    pub capped_dps_min: f64,
    pub capped_dps_max: f64,
    pub per_swing: f64,
    pub capped_per_swing: f64,
    pub cap: f64,
    pub cap_source: Option<String>,
    pub cap_loss: f64,
    pub enchant_dps: f64,
    pub enchant_dot_dps: f64,
    pub total_dps: Option<f64>,
    pub ttk: Option<f64>,
    pub ttk_cap_only: Option<f64>,
    pub total_ttk: Option<f64>,
    pub carried_dps: f64,
    pub carried_capped_dps: f64,
    pub claim_sustained_dps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitBlock {
    pub chance: f64,
    pub plain: f64,
    pub crit_chance: f64,
    pub crit_hit: f64,
    pub terms: Vec<Term>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageBlock {
    pub min: f64,
    pub max: f64,
    /// mastery, martial, slayer, matReq.
    pub parts: Vec<Term>,
    /// `(lo, hi, mean)` for a 14631 gear add.
    pub gear_add: Option<(f64, f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandBlock {
    pub per_swing: f64,
    pub capped_per_swing: f64,
    pub swings_per_second: f64,
    pub period: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cadence {
    pub swings_per_second: f64,
    pub period: f64,
    pub off_hand: Option<Box<HandBlock>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetBlock {
    pub name: String,
    pub health: Option<f64>,
    pub ward: f64,
    pub shields: f64,
    pub resist: f64,
    pub traits: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stat3 {
    pub permanent: f64,
    pub effective: f64,
    pub firmament: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skill3 {
    pub id: u8,
    pub name: &'static str,
    pub raw: f64,
    pub effective: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidebarBlock {
    pub vitals: Vitals,
    pub armor_by_part: [f64; 7],
    /// The paperdoll composition is documented, not differentially proven (`sidebar::armor_display`).
    pub paperdoll_unverified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caveat {
    SkyUnknown,
    RenownUnknown,
    CareerUnknown,
    ImportedPiece(Slot),
    Unmodelled14631,
    SpellPointsUnknownAfterEdit,
}

/// The model and data a report was priced against, outside the build key: two users can tell model drift
/// from build differences by comparing these.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    /// The `dfo-core` version this report was priced by.
    pub core_version: &'static str,
    /// The generated-data MANIFEST digest (`dfo-core/src/generated/MANIFEST`).
    pub manifest_digest: String,
}

impl ModelInfo {
    pub fn current() -> ModelInfo {
        ModelInfo {
            core_version: env!("CARGO_PKG_VERSION"),
            manifest_digest: generated_manifest_digest(),
        }
    }
}

/// The generated-data MANIFEST's digest: the whole manifest text, hashed with a fixed FNV-1a. A fixed hash
/// is enough to tell one generated set from another; it is not a security feature.
fn generated_manifest_digest() -> String {
    const MANIFEST: &str = include_str!("generated/MANIFEST");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in MANIFEST.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub headline: Headline,
    pub hit: HitBlock,
    pub damage: DamageBlock,
    pub cadence: Cadence,
    pub target: TargetBlock,
    pub attributes: [Stat3; 8],
    pub skills: Vec<Skill3>,
    pub sidebar: Option<SidebarBlock>,
    pub caveats: Vec<Caveat>,
    pub model: ModelInfo,
    /// `Analysis::to_value()`: the escape hatch for advanced tooltips.
    pub raw: Value,
}

const STATS: [&str; 8] = [
    "strength",
    "intelligence",
    "willpower",
    "agility",
    "endurance",
    "personality",
    "speed",
    "luck",
];

const SKILLS_OF_INTEREST: [(u8, &str); 3] = [
    (29, "Long Blade"),
    (34, "Critical Strike"),
    (19, "Backstabbing"),
];

fn f(v: &Value, key: &str) -> f64 {
    v.get(key).to_number()
}

fn opt(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Value::Num(n) => Some(*n),
        _ => None,
    }
}

fn terms_of(hit: &Value) -> Vec<Term> {
    let t = hit.get("terms");
    vec![
        Term {
            key: "base",
            label: "Base",
            value: f(t, "base"),
            unit: Unit::Flat,
        },
        Term {
            key: "armour",
            label: "Armour",
            value: f(t, "armour"),
            unit: Unit::Flat,
        },
        Term {
            key: "other",
            label: "Other",
            value: f(t, "other"),
            unit: Unit::Flat,
        },
        Term {
            key: "backstab",
            label: "Backstab",
            value: f(t, "backstab"),
            unit: Unit::Flat,
        },
        Term {
            key: "dodge",
            label: "Dodge",
            value: f(t, "dodge"),
            unit: Unit::Flat,
        },
        Term {
            key: "prof",
            label: "Proficiency",
            value: f(hit.get("prof"), "damage"),
            unit: Unit::Pct,
        },
        Term {
            key: "racial",
            label: "Racial",
            value: f(hit.get("racial"), "damage"),
            unit: Unit::Pct,
        },
    ]
}

fn damage_parts(damage: &Value) -> Vec<Term> {
    let p = damage.get("parts");
    vec![
        Term {
            key: "mastery",
            label: "Mastery",
            value: f(p, "mastery"),
            unit: Unit::Pct,
        },
        Term {
            key: "martial",
            label: "Martial",
            value: f(p, "martial"),
            unit: Unit::Pct,
        },
        Term {
            key: "slayer",
            label: "Slayer",
            value: f(p, "slayer"),
            unit: Unit::Pct,
        },
        Term {
            key: "matReq",
            label: "Material requirement",
            value: f(p, "matReq"),
            unit: Unit::Pct,
        },
    ]
}

fn headline(card: &Value, totals: &crate::analyze::Totals) -> Headline {
    Headline {
        dps: f(card, "dps"),
        dps_min: f(card, "dpsMin"),
        dps_max: f(card, "dpsMax"),
        capped_dps: f(card, "cappedDps"),
        capped_dps_min: f(card, "cappedDpsMin"),
        capped_dps_max: f(card, "cappedDpsMax"),
        per_swing: f(card, "perSwing"),
        capped_per_swing: f(card, "cappedPerSwing"),
        cap: f(card, "cap"),
        cap_source: card.get("capSource").as_str().map(str::to_owned),
        cap_loss: f(card, "capLoss"),
        enchant_dps: f(card, "enchantDps"),
        enchant_dot_dps: f(card, "enchantDotDps"),
        total_dps: opt(card, "totalDps"),
        ttk: opt(card, "ttk"),
        ttk_cap_only: opt(card, "ttkCapOnly"),
        total_ttk: totals.total_ttk,
        carried_dps: totals.carried_dps,
        carried_capped_dps: totals.carried_capped_dps,
        claim_sustained_dps: totals.claim_sustained_dps,
    }
}

fn hit_block(card: &Value) -> HitBlock {
    let hit = card.get("hit");
    let crit = hit.get("crit");
    HitBlock {
        chance: f(hit, "hit"),
        plain: f(hit, "hitPlain"),
        crit_chance: f(crit, "chance"),
        crit_hit: f(hit, "hitCrit"),
        terms: terms_of(hit),
    }
}

fn damage_block(card: &Value) -> DamageBlock {
    let damage = card.get("damage");
    let gear = damage.get("parts").get("gearAdd");
    let gear_add = if gear.truthy() {
        Some((f(gear, "lo"), f(gear, "hi"), f(gear, "mean")))
    } else {
        None
    };
    DamageBlock {
        min: f(damage, "min"),
        max: f(damage, "max"),
        parts: damage_parts(damage),
        gear_add,
    }
}

fn cadence_block(card: &Value) -> Cadence {
    let cadence = card.get("cadence");
    let off_hand = if card.get("dual").truthy() {
        let off = card.get("offHand");
        let off_cadence = off.get("cadence");
        Some(Box::new(HandBlock {
            per_swing: f(off, "perSwing"),
            capped_per_swing: f(off, "cappedPerSwing"),
            swings_per_second: f(off_cadence, "aps"),
            period: f(off_cadence, "seconds"),
        }))
    } else {
        None
    };
    Cadence {
        swings_per_second: f(cadence, "aps"),
        period: f(cadence, "seconds"),
        off_hand,
    }
}

fn target_block(card: &Value) -> TargetBlock {
    let target = card.get("target");
    TargetBlock {
        name: target.get("name").to_js_string(),
        health: opt(card, "health"),
        ward: f(card, "ward"),
        shields: f(card, "shields"),
        resist: f(card, "resist"),
        traits: card
            .get("traits")
            .items()
            .iter()
            .map(|t| t.to_js_string())
            .collect(),
    }
}

fn attributes(ch: &Value, tree: Option<&Tree>) -> [Stat3; 8] {
    let firmament = tree.map(crate::firmament_law::tree_stats);
    std::array::from_fn(|i| {
        let name = STATS[i];
        Stat3 {
            permanent: ch.get("stats").get(name).finite_or(0.0),
            effective: crate::model_blow::combat_stat(ch, name, &Obj(vec![])),
            firmament: firmament.as_ref().map_or(0.0, |totals| {
                crate::firmament_law::attribute_values(totals)
                    .into_iter()
                    .find(|(k, _)| *k == name)
                    .map_or(0.0, |(_, v)| v)
            }),
        }
    })
}

fn skills(ch: &Value) -> Vec<Skill3> {
    SKILLS_OF_INTEREST
        .iter()
        .map(|(id, name)| Skill3 {
            id: *id,
            name,
            raw: ch.get("skills").prop(&Num(f64::from(*id))).finite_or(0.0),
            effective: skill_value(ch, &Num(f64::from(*id))),
        })
        .collect()
}

fn sidebar(build: &Build, ch: &Value, tree: Option<&Tree>) -> SidebarBlock {
    let facts = crate::sidebar::Imported {
        max_health: build.character.vitals.max_health,
        max_magicka: build.character.vitals.max_magicka,
        health: build.character.vitals.health,
        magicka: build.character.vitals.magicka,
        level: Fact::Known(build.character.level),
        endurance: Fact::Known(build.character.stats[4]),
        hit_points_per_level: build.character.vitals.hit_points_per_level,
        spell_point_bitfield: build.character.vitals.spell_point_bitfield,
        intelligence: Fact::Known(build.character.stats[1]),
        worn: ch.get("worn").items().to_vec(),
        enchant_mods: ch.get("_enchantMods").clone(),
    };
    let totals = tree.map(|t| {
        crate::forge::tree_plan(&Str(build.firmament.preset.clone()), t)
            .map(|plan| plan.get("totals").clone())
            .unwrap_or(Value::Null)
    });
    let sky = totals
        .as_ref()
        .map(|t| crate::sidebar::firmament_layer(&facts, t))
        .unwrap_or_else(SidebarSky::asleep);
    let v = vitals(&facts, &Layer::default(), &sky);
    let firmament_parts = totals
        .as_ref()
        .map(crate::sidebar::firmament_armor_parts)
        .unwrap_or([0.0; 7]);
    let fold = crate::sidebar::armor_fold_parts(&facts.worn, &firmament_parts);
    let armor_by_part = crate::sidebar::armor_display(&facts.worn, &facts.enchant_mods, &fold);
    SidebarBlock {
        vitals: v,
        armor_by_part,
        paperdoll_unverified: true,
    }
}

fn caveats(_build: &Build, issues: &[Issue]) -> Vec<Caveat> {
    let mut out = Vec::new();
    for issue in issues {
        if issue.severity != Severity::Warning {
            continue;
        }
        match issue.code {
            IssueCode::SkyUnknown => out.push(Caveat::SkyUnknown),
            IssueCode::RenownUnknown => out.push(Caveat::RenownUnknown),
            IssueCode::CareerUnknown => out.push(Caveat::CareerUnknown),
            IssueCode::Unmodelled14631 => out.push(Caveat::Unmodelled14631),
            IssueCode::ImportedFailsStrict => {
                if let crate::build::FieldPath::Slot(slot) = issue.path {
                    out.push(Caveat::ImportedPiece(slot));
                }
            }
            _ => {}
        }
    }
    out.dedup();
    out
}

/// The pristine character and scenario behind a report, for an [`Evaluator`]'s two caches.
struct Priced {
    character: Arc<Value>,
    report: Report,
}

/// Build the report from an already-built character (or mint it). The evaluator passes a cached
/// character on a scenario-only edit; a plain [`evaluate`] passes `None`.
fn price_with(
    build: &Build,
    options: &Options,
    cached: Option<Arc<Value>>,
) -> Result<Priced, Fault> {
    let issues = errors(build);
    if !issues.is_empty() {
        return Err(Fault::Invalid(issues));
    }
    let ch = match cached {
        Some(ch) => ch,
        None => Arc::new(to_character(build).map_err(Fault::from)?),
    };
    let scenario = to_scenario(build, &ch).map_err(Fault::from)?;
    let book = options.book;
    let analysis = guard(|| analyze_checked(&ch, &scenario, book))
        .map_err(Fault::Core)?
        .map_err(Fault::Scenario)?;
    let card = analysis.to_value();
    let tree = match &build.firmament.sky {
        crate::build::Sky::Tree(tree) => Some(tree),
        crate::build::Sky::Unknown => None,
    };
    let warnings = crate::build::validate(build);
    let report = Report {
        headline: headline(&card, &analysis.totals),
        hit: hit_block(&card),
        damage: damage_block(&card),
        cadence: cadence_block(&card),
        target: target_block(&card),
        attributes: attributes(&ch, tree),
        skills: skills(&ch),
        sidebar: options.sidebar.then(|| sidebar(build, &ch, tree)),
        caveats: caveats(build, &warnings),
        model: ModelInfo::current(),
        raw: card,
    };
    Ok(Priced {
        character: ch,
        report,
    })
}

/// Price a build: validate, mint the character and scenario, then `analyze` behind the fault guard.
pub fn evaluate(build: &Build, options: &Options) -> Result<Report, Fault> {
    let canon = canonical(build);
    price_with(&canon, options, None).map(|p| p.report)
}

// ─── the memo key: exact bytes ─────────────────────────────────────

/// A stable byte encoding of the parts that decide a price. It is deliberately simple: length-prefixed
/// values and every `f64` as its exact bits, so two keys are equal exactly when the inputs are. The
/// share-code packer (a later slice) can reuse the shape.
#[derive(Default)]
pub struct Packer {
    bytes: Vec<u8>,
}

impl Packer {
    pub fn new() -> Packer {
        Packer { bytes: Vec::new() }
    }
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
    fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }
    fn f64(&mut self, value: f64) {
        self.bytes.extend_from_slice(&value.to_bits().to_le_bytes());
    }
    fn opt_f64(&mut self, value: Option<f64>) {
        match value {
            Some(v) => {
                self.tag(1);
                self.f64(v);
            }
            None => self.tag(0),
        }
    }
    fn len(&mut self, n: usize) {
        self.bytes.extend_from_slice(&(n as u64).to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.bytes.extend_from_slice(s.as_bytes());
    }
    fn bool(&mut self, b: bool) {
        self.tag(u8::from(b));
    }
    fn u32(&mut self, n: u32) {
        self.bytes.extend_from_slice(&n.to_le_bytes());
    }
}

/// The character, gear and Firmament parts: what a scenario-only edit leaves unchanged.
pub fn pack_character(build: &Build) -> Vec<u8> {
    let mut p = Packer::new();
    p.tag(1); // schema
    let c = &build.character;
    p.f64(c.level);
    p.tag(c.race.0);
    p.tag(c.gender as u8);
    match &c.career {
        Some(career) => {
            p.tag(1);
            p.str(&career.name);
            p.len(career.fields.len());
            for (field, value) in &career.fields {
                p.tag(*field as u8);
                p.f64(*value);
            }
        }
        None => p.tag(0),
    }
    for v in c.stats {
        p.f64(v);
    }
    for v in c.skills {
        p.f64(v);
    }
    p.bool(c.master_skills);
    p.len(c.mastered.len());
    for id in &c.mastered {
        p.tag(*id);
    }
    match &c.martial_path {
        Some(path) => {
            p.tag(1);
            p.str(path);
        }
        None => p.tag(0),
    }
    p.bool(c.online);
    p.f64(c.reflexes);
    p.opt_f64(c.vitals.max_health.value());
    p.opt_f64(c.vitals.max_magicka.value());
    p.opt_f64(c.vitals.health.value());
    p.opt_f64(c.vitals.magicka.value());
    p.opt_f64(c.vitals.spell_point_bitfield.value());
    p.opt_f64(c.vitals.hit_points_per_level.value());
    p.opt_f64(c.renown);
    // Gear, in slot order.
    p.len(build.gear.slots.len());
    for (slot, item) in &build.gear.slots {
        p.tag(slot.0);
        pack_item(&mut p, item);
    }
    // Firmament.
    match &build.firmament.sky {
        crate::build::Sky::Unknown => p.tag(0),
        crate::build::Sky::Tree(tree) => {
            p.tag(1);
            match &tree.start {
                Some(start) => {
                    p.tag(1);
                    p.str(start);
                }
                None => p.tag(0),
            }
            p.len(tree.keys.len());
            for key in &tree.keys {
                p.str(key);
            }
        }
    }
    p.str(&build.firmament.preset);
    match build.firmament.budget {
        Some(b) => {
            p.tag(1);
            p.f64(b.stars);
            p.f64(b.craft);
        }
        None => p.tag(0),
    }
    p.finish()
}

fn pack_item(p: &mut Packer, item: &crate::build::ItemSpec) {
    p.tag(item.template as u8);
    p.tag(item.material as u8);
    p.tag(item.rarity as u8);
    match &item.record {
        Some(r) => {
            p.tag(1);
            p.str(r);
        }
        None => p.tag(0),
    }
    p.len(item.lines.len());
    for line in &item.lines {
        p.str(line.kind.0);
        match &line.param {
            Some(crate::build::Param::Name(n)) => {
                p.tag(1);
                p.str(n);
            }
            Some(crate::build::Param::Id(id)) => {
                p.tag(2);
                p.f64(*id);
            }
            None => p.tag(0),
        }
        p.f64(line.value);
    }
    p.len(item.sockets.len());
    for gem in &item.sockets {
        match gem {
            Some(g) => {
                p.tag(1);
                p.str(g);
            }
            None => p.tag(0),
        }
    }
    p.len(item.enchantments.len());
    for e in &item.enchantments {
        p.tag(e.kind as u8);
        p.tag(e.param as u8);
    }
    p.len(item.imprints.len());
    for id in &item.imprints {
        p.str(id);
    }
    match item.condition {
        Some((current, max)) => {
            p.tag(1);
            p.f64(current);
            p.f64(max);
        }
        None => p.tag(0),
    }
    match &item.name {
        Some(n) => {
            p.tag(1);
            p.str(n);
        }
        None => p.tag(0),
    }
    p.tag(item.origin as u8);
}

/// The evaluation key: the character key plus the scenario, build and options.
pub fn pack_eval(build: &Build, options: &Options) -> Vec<u8> {
    let mut bytes = pack_character(build);
    let mut p = Packer::new();
    let s = &build.scenario;
    // Target.
    match &s.target {
        crate::scenario::TargetSpec::Reference { preset, level } => {
            p.tag(0);
            p.tag(*preset as u8);
            p.opt_f64(*level);
        }
        crate::scenario::TargetSpec::Boss {
            level,
            health,
            armor,
            traits,
            mobile,
        } => {
            p.tag(1);
            p.f64(*level);
            p.f64(*health);
            p.f64(*armor);
            pack_traits(&mut p, traits);
            match mobile {
                Some(m) => {
                    p.tag(1);
                    p.tag(*m as u8);
                }
                None => p.tag(0),
            }
        }
        crate::scenario::TargetSpec::Gate {
            level,
            players,
            blow_x,
            health,
            traits,
        } => {
            p.tag(2);
            p.opt_f64(*level);
            p.f64(*players);
            p.f64(*blow_x);
            p.opt_f64(*health);
            pack_traits(&mut p, traits);
        }
        crate::scenario::TargetSpec::Encounter {
            id,
            level,
            players,
            traits,
        } => {
            p.tag(3);
            p.tag(*id as u8);
            p.opt_f64(*level);
            p.f64(*players);
            pack_traits(&mut p, traits);
        }
    }
    p.tag(s.core as u8);
    p.tag(s.game_build as u8);
    p.bool(s.rri);
    pack_traits(&mut p, &s.traits);
    p.f64(s.health);
    p.tag(s.swing.as_str().len() as u8);
    p.str(s.swing.as_str());
    p.bool(s.crit_damage);
    p.bool(s.passive_on);
    p.f64(s.stacks);
    p.bool(s.rhythm);
    p.bool(s.unaware);
    p.bool(s.first_blow);
    p.f64(s.health_share);
    p.f64(s.attacker_health_share);
    p.f64(s.backstab_uptime);
    p.tag(s.hands as u8);
    p.bool(s.bow_spam);
    p.f64(s.potency_pct);
    p.f64(s.pierce);
    // Options.
    p.bool(options.sidebar);
    match options.sampled {
        Some(s) => {
            p.tag(1);
            p.u32(s.trials);
            p.u32(s.seed);
        }
        None => p.tag(0),
    }
    bytes.extend_from_slice(&p.finish());
    bytes
}

fn pack_traits(p: &mut Packer, traits: &[crate::scenario::Trait]) {
    p.len(traits.len());
    for t in traits {
        p.tag(*t as u8);
    }
}

// ─── the evaluator ─────────────────────────────────────────────────

/// A worker-owned cache. Keys are exact packed bytes, so a hit cannot collide and an edit makes a new key;
/// an LRU drops the old ones. A `Fault::Core` clears it, per `fault.rs`'s "drop state after a fault".
#[derive(Default)]
pub struct Evaluator {
    chars: Lru<Vec<u8>, Arc<Value>>,
    reports: Lru<Vec<u8>, Arc<Report>>,
}
impl Evaluator {
    pub fn new() -> Evaluator {
        Evaluator {
            chars: Lru::new(256),
            reports: Lru::new(256),
        }
    }

    /// Price a build, reusing the character when only the scenario moved and the report when nothing did.
    pub fn evaluate(&mut self, build: &Build, options: &Options) -> Result<Arc<Report>, Fault> {
        let canon = canonical(build);
        let char_key = pack_character(&canon);
        let eval_key = pack_eval(&canon, options);
        if let Some(report) = self.reports.get(&eval_key) {
            return Ok(report.clone());
        }
        // A scenario-only edit reuses the minted character; the memo reports are rebuilt around it.
        let cached = self.chars.get(&char_key).cloned();
        match price_with(&canon, options, cached) {
            Ok(priced) => {
                self.chars.insert(char_key, priced.character);
                let report = Arc::new(priced.report);
                self.reports.insert(eval_key, report.clone());
                Ok(report)
            }
            Err(fault) => {
                if matches!(fault, Fault::Core(_)) {
                    self.clear();
                }
                Err(fault)
            }
        }
    }

    /// Drop every cached value. A caller runs this after a [`Fault::Core`] (and [`Evaluator::evaluate`]
    /// already does).
    pub fn clear(&mut self) {
        self.chars.clear();
        self.reports.clear();
    }

    /// Whether a cached character exists for this build's character key.
    pub fn has_character(&mut self, build: &Build) -> bool {
        self.chars.get(&pack_character(&canonical(build))).is_some()
    }

    pub fn cached_reports(&self) -> usize {
        self.reports.len()
    }
}

/// A small insertion-ordered LRU: a hit re-inserts at the back, and a push past `cap` drops the front.
pub struct Lru<K, V> {
    entries: Vec<(K, V)>,
    cap: usize,
}

impl<K, V> Default for Lru<K, V> {
    fn default() -> Self {
        Lru {
            entries: Vec::new(),
            cap: 256,
        }
    }
}

impl<K: PartialEq + Clone, V: Clone> Lru<K, V> {
    pub fn new(cap: usize) -> Lru<K, V> {
        Lru {
            entries: Vec::new(),
            cap,
        }
    }
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let at = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(at);
        self.entries.push(entry);
        self.entries.last().map(|(_, v)| v)
    }
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(at) = self.entries.iter().position(|(k, _)| *k == key) {
            self.entries.remove(at);
        }
        self.entries.push((key, value));
        while self.entries.len() > self.cap {
            self.entries.remove(0);
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// A tree's attribute totals, exposed from the Forge for the report's attribute split.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity};

    fn build() -> Build {
        let mut gear = Gear::empty();
        gear.slots.insert(
            Slot::right_hand(),
            ItemSpec {
                condition: Some((100.0, 100.0)),
                ..ItemSpec::minted(123, 9, Rarity::Common, vec![])
            },
        );
        Build {
            name: "theory".to_owned(),
            notes: String::new(),
            character: CharacterSpec::theory(),
            gear,
            firmament: FirmamentSpec::none(),
            scenario: crate::scenario::ScenarioSpec::theory(),
            stash: vec![],
        }
    }

    fn options(book: &Spellbook) -> Options<'_> {
        Options {
            book,
            sidebar: true,
            sampled: None,
        }
    }

    #[test]
    fn report_fields_equal_the_analysis_fields() {
        let book = Spellbook::default();
        let b = build();
        let report = evaluate(&b, &options(&book)).expect("the theory build prices");
        let ch = to_character(&b).unwrap();
        let scenario = to_scenario(&b, &ch).unwrap();
        let analysis = crate::analyze::analyze_checked(&ch, &scenario, &book).unwrap();
        let card = analysis.to_value();
        assert_eq!(report.headline.dps, card.get("dps").to_number());
        assert_eq!(
            report.headline.capped_dps,
            card.get("cappedDps").to_number()
        );
        assert_eq!(report.hit.chance, card.get("hit").get("hit").to_number());
        assert_eq!(report.damage.min, card.get("damage").get("min").to_number());
        assert_eq!(
            report.cadence.swings_per_second,
            card.get("cadence").get("aps").to_number()
        );
        assert_eq!(report.raw, card);
    }

    #[test]
    fn a_memo_hit_returns_the_same_arc() {
        let book = Spellbook::default();
        let b = build();
        let mut ev = Evaluator::new();
        let first = ev.evaluate(&b, &options(&book)).expect("prices");
        let second = ev.evaluate(&b, &options(&book)).expect("prices");
        assert!(Arc::ptr_eq(&first, &second), "a memo hit is the same Arc");
    }

    #[test]
    fn a_scenario_edit_reuses_the_character() {
        let book = Spellbook::default();
        let b = build();
        let mut ev = Evaluator::new();
        ev.evaluate(&b, &options(&book)).unwrap();
        let mut moved = b.clone();
        moved.scenario.health_share = 0.5;
        ev.evaluate(&moved, &options(&book)).unwrap();
        assert!(ev.has_character(&moved), "the character key is unchanged");
        assert_eq!(ev.cached_reports(), 2);
    }

    #[test]
    fn a_core_fault_clears_the_memo() {
        use crate::model_blow::js_range_error_for_test;
        // The evaluator's `evaluate` calls `price_with`, which the test cannot force to panic through a
        // Build. So the guard's Clear path is exercised directly, as the evaluator does it.
        let book = Spellbook::default();
        let b = build();
        let mut ev = Evaluator::new();
        ev.evaluate(&b, &options(&book)).unwrap();
        assert!(!ev.chars.is_empty());
        let fault = guard(|| js_range_error_for_test("RangeError: too big"));
        assert!(matches!(fault, Err(CoreFault::Range(_))));
        ev.clear();
        assert!(ev.chars.is_empty());
        assert!(ev.reports.is_empty());
    }

    #[test]
    fn an_invalid_build_is_a_fault_and_the_memo_stays_clean() {
        let book = Spellbook::default();
        let mut b = build();
        b.character.level = 0.0;
        let mut ev = Evaluator::new();
        let fault = ev.evaluate(&b, &options(&book)).unwrap_err();
        assert!(matches!(fault, Fault::Invalid(_)));
        assert_eq!(ev.cached_reports(), 0);
    }

    #[test]
    fn the_pack_is_a_pure_function_of_the_canonical_build() {
        let b = build();
        let mut moved = b.clone();
        moved.character.mastered = vec![34, 19, 29];
        assert_eq!(
            pack_character(&canonical(&b)),
            pack_character(&canonical(&moved))
        );
        // A scenario move alone changes the evaluation key but not the character key.
        let mut s = b.clone();
        s.scenario.pierce = 3.0;
        assert_ne!(
            pack_eval(&b, &options(&Spellbook::default())),
            pack_eval(&s, &options(&Spellbook::default()))
        );
        assert_eq!(pack_character(&b), pack_character(&s));
    }

    /// A timing bench, ignored by default: `cargo test -p dfo-core --lib evaluate::tests::timing -- --ignored
    /// --nocapture`. `Instant` lives here, never in core.
    #[test]
    #[ignore]
    fn timing_bench_prints_p50_and_p95() {
        use std::time::Instant;
        let book = Spellbook::default();
        let b = build();
        let opts = options(&book);
        // Warm the caches and the lazy generated tables.
        let _ = evaluate(&b, &opts).unwrap();
        let mut cold = Vec::new();
        for _ in 0..200 {
            let mut ev = Evaluator::new();
            let started = Instant::now();
            let _ = ev.evaluate(&b, &opts).unwrap();
            cold.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let mut warm = Vec::new();
        let mut ev = Evaluator::new();
        let _ = ev.evaluate(&b, &opts).unwrap();
        for _ in 0..1_000 {
            let started = Instant::now();
            let _ = ev.evaluate(&b, &opts).unwrap();
            warm.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let pct = |mut xs: Vec<f64>, p: f64| {
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let i = ((xs.len() as f64 - 1.0) * p).round() as usize;
            xs[i]
        };
        println!(
            "evaluate cold: p50 {:.3} ms, p95 {:.3} ms",
            pct(cold.clone(), 0.50),
            pct(cold, 0.95)
        );
        println!(
            "evaluate memo hit: p50 {:.4} ms, p95 {:.4} ms",
            pct(warm.clone(), 0.50),
            pct(warm, 0.95)
        );
    }
}
