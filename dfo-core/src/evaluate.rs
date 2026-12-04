//! The live-editing computation API: [`evaluate`] a [`Build`] into a [`Report`], and an [`Evaluator`]
//! that caches characters and reports by exact packed bytes.
//!
//! Every number is the existing rules': [`crate::analyze::analyze_checked`] behind [`crate::fault::guard`],
//! fed by [`crate::build::to_character`] and [`crate::build::to_scenario`]. The report is a typed view of
//! the [`crate::analyze::Analysis`] plus the caveats a GUI shows, and it keeps the raw `Value` as the
//! escape hatch. [`evaluate`] is a pure function of `(canonical build, Options)`.

use std::sync::Arc;

use crate::analyze::analyze_checked;
use crate::build::{
    canonical, errors, to_character, to_scenario, Build, Issue, IssueCode, Severity, Slot,
};
use crate::fault::guard;
use crate::firmament_law::Tree;
use crate::save::skill_value;
use crate::sidebar::{vitals, Fact, Layer, Sky as SidebarSky, Vitals};
use crate::spells::Spellbook;
use crate::value::Value::{self, Num, Obj, Str};

/// The one fault enum: a build cannot be priced for one of these reasons.
pub use crate::build::Fault;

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

/// The options an [`Evaluator`] call needs: the book is fixed at construction, so it is not here.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EvalOptions {
    pub sidebar: bool,
    pub sampled: Option<Sampled>,
}

impl From<&Options<'_>> for EvalOptions {
    fn from(options: &Options<'_>) -> EvalOptions {
        EvalOptions {
            sidebar: options.sidebar,
            sampled: options.sampled,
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

fn skills(ch: &Value, weapons: &[f64]) -> Vec<Skill3> {
    // The worn weapons' skill ids (main hand, then off hand for a dual build), plus the two skills a card
    // always reads. A missing id falls back to Hand-to-Hand, exactly as `weapon_of`'s `skillId` read does.
    let mut ids: Vec<u8> = Vec::new();
    for id in weapons {
        let id = id.rem_euclid(256.0) as u8;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    for id in [34u8, 19u8] {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.into_iter()
        .map(|id| {
            let name = crate::generated::data::SKILL_NAMES
                .get(id as usize)
                .copied()
                .unwrap_or("");
            Skill3 {
                id,
                name,
                raw: ch.get("skills").prop(&Num(f64::from(id))).finite_or(0.0),
                effective: skill_value(ch, &Num(f64::from(id))),
            }
        })
        .collect()
}

/// The skill ids a build's worn weapons swing with, main hand first. The character's weapon record is an
/// item, so its skill comes from `save::weapon_skill(template)` (the same table `weapon_of` reads).
fn weapon_skills(ch: &Value) -> Vec<f64> {
    let mut out = Vec::new();
    for key in ["weapon", "offWeapon"] {
        let w = ch.get(key);
        if w.truthy() {
            if let Some(id) = crate::save::weapon_skill(w.get("templateIndex")) {
                out.push(id);
            }
        }
    }
    out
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

/// A test-only fault injector: when armed on this thread, the next [`price_with`] panics with the core's
/// own `RangeError` inside the guard, so `Evaluator::evaluate` takes its real `Fault::Core` path and clears
/// the memo. A `Build` alone cannot reach a core cap (the model clamps what it reads), so this is the
/// documented test hook.
#[doc(hidden)]
pub fn arm_core_fault_for_test() {
    CORE_FAULT.with(|f| f.set(true));
}

thread_local! {
    static CORE_FAULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn take_core_fault() -> bool {
    CORE_FAULT.with(|f| f.replace(false))
}

/// The pristine character and scenario behind a report, for an [`Evaluator`]'s two caches.
struct Priced {
    character: Arc<Value>,
    report: Report,
}

/// Build the report from an already-built character (or mint it). The evaluator passes a cached
/// character on a scenario-only edit; a plain [`evaluate`] passes `None`.
///
/// Everything after `errors` runs inside ONE [`guard`]: the mint, the scenario, `analyze`, the sidebar's
/// `combat_stat`/`skill_value`, and the report assembly. A panic anywhere becomes `Fault::Core` and the
/// caller drops every cached value, which is what `fault.rs` requires (a panic may leave a value
/// half-written).
fn price_with(
    build: &Build,
    options: &Options,
    cached: Option<Arc<Value>>,
) -> Result<Priced, Fault> {
    let issues = errors(build);
    if !issues.is_empty() {
        return Err(Fault::Invalid(issues));
    }
    let book = options.book;
    let (analysis, ch, card) = guard(|| {
        if take_core_fault() {
            crate::model_blow::js_range_error_for_test("RangeError: Invalid array length");
        }
        let ch = match cached {
            Some(ch) => ch,
            None => Arc::new(to_character(build)?),
        };
        let scenario = to_scenario(build, &ch)?;
        let analysis = analyze_checked(&ch, &scenario, book).map_err(Fault::Scenario)?;
        let card = analysis.to_value();
        Ok::<_, Fault>((analysis, ch, card))
    })
    .map_err(Fault::Core)??;
    let tree = match &build.firmament.sky {
        crate::build::Sky::Tree(tree) => Some(tree),
        crate::build::Sky::Unknown => None,
    };
    let warnings = crate::build::validate(build);
    let report = guard(|| Report {
        headline: headline(&card, &analysis.totals),
        hit: hit_block(&card),
        damage: damage_block(&card),
        cadence: cadence_block(&card),
        target: target_block(&card),
        attributes: attributes(&ch, tree),
        skills: skills(&ch, &weapon_skills(&ch)),
        sidebar: options.sidebar.then(|| sidebar(build, &ch, tree)),
        caveats: caveats(build, &warnings),
        model: ModelInfo::current(),
        raw: card,
    })
    .map_err(Fault::Core)?;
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

/// One row of a [`compare`]: each headline number in both reports, its absolute change and its percentage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeltaRow {
    pub metric: &'static str,
    pub a: f64,
    pub b: f64,
    pub abs: f64,
    pub pct: Option<f64>,
}

/// The rows [`compare`] answers.
pub type Delta = Vec<DeltaRow>;

/// The headline figures [`compare`] diffs, in the order a GUI shows them.
const METRICS: [&str; 8] = [
    "dps",
    "cappedDps",
    "perSwing",
    "cappedPerSwing",
    "hit",
    "damageMin",
    "damageMax",
    "swingsPerSecond",
];

fn headline_of(report: &Report) -> [f64; 8] {
    [
        report.headline.dps,
        report.headline.capped_dps,
        report.headline.per_swing,
        report.headline.capped_per_swing,
        report.hit.chance,
        report.damage.min,
        report.damage.max,
        report.cadence.swings_per_second,
    ]
}

/// Compare two priced reports. Pure, no pricing: `a` and `b` are the numbers the reports already carry.
pub fn compare(a: &Report, b: &Report) -> Delta {
    let left = headline_of(a);
    let right = headline_of(b);
    METRICS
        .iter()
        .enumerate()
        .map(|(i, metric)| {
            let (x, y) = (left[i], right[i]);
            DeltaRow {
                metric,
                a: x,
                b: y,
                abs: y - x,
                // A zero baseline has no percentage; `None`, never a divide-by-zero.
                pct: if x == 0.0 {
                    None
                } else {
                    Some((y - x) / x * 100.0)
                },
            }
        })
        .collect()
}

/// [`compare`] over two shared reports (what an [`Evaluator`] hands back).
pub(crate) fn compare_priced(a: &Arc<Report>, b: &Arc<Report>) -> Delta {
    compare(a, b)
}

// ─── the memo key: exact bytes ─────────────────────────────────────

/// A stable byte encoding of the parts that decide a price. It is deliberately simple: length-prefixed
/// values and every number as its exact bytes, so two keys are equal exactly when the inputs are. The
/// share-code packer (a later slice) can reuse the shape. Private: a caller never builds a key itself.
#[derive(Default)]
struct Packer {
    bytes: Vec<u8>,
}

impl Packer {
    fn new() -> Packer {
        Packer { bytes: Vec::new() }
    }
    fn finish(self) -> Vec<u8> {
        self.bytes
    }
    fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }
    fn u16(&mut self, n: u16) {
        self.bytes.extend_from_slice(&n.to_le_bytes());
    }
    fn i16(&mut self, n: i16) {
        self.bytes.extend_from_slice(&n.to_le_bytes());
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
pub(crate) fn pack_character(build: &Build) -> Vec<u8> {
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
    p.u16(item.template);
    p.u16(item.material);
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
        p.str(line.kind.as_str());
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
        p.i16(e.kind);
        p.i16(e.param);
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
pub(crate) fn pack_eval(build: &Build, options: &Options) -> Vec<u8> {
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
                    p.u16(*m);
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

/// A worker-owned cache bound to ONE `Spellbook`. Keys are exact packed bytes, so a hit cannot collide
/// and an edit makes a new key; an LRU drops the old ones. A `Fault::Core` clears it, per `fault.rs`'s
/// "drop state after a fault". Because the book is fixed at construction, it need not enter the key: two
/// books can never share an `Evaluator`.
pub struct Evaluator {
    book: Spellbook,
    chars: Lru<Vec<u8>, Arc<Value>>,
    reports: Lru<Vec<u8>, Arc<Report>>,
}

impl Evaluator {
    /// A cache bound to `book`; every [`Evaluator::evaluate`] call prices with it.
    pub fn new(book: Spellbook) -> Evaluator {
        Evaluator {
            book,
            chars: Lru::new(256),
            reports: Lru::new(256),
        }
    }

    /// The book every price uses, for a caller that needs a scratch evaluator on the same book.
    pub fn book(&self) -> &Spellbook {
        &self.book
    }

    /// Price a build, reusing the character when only the scenario moved and the report when nothing did.
    /// `options.book` is ignored in favour of the book the evaluator was built with.
    pub fn evaluate(&mut self, build: &Build, options: &EvalOptions) -> Result<Arc<Report>, Fault> {
        let opts = Options {
            book: &self.book,
            sidebar: options.sidebar,
            sampled: options.sampled,
        };
        let canon = canonical(build);
        let char_key = pack_character(&canon);
        let eval_key = pack_eval(&canon, &opts);
        if let Some(report) = self.reports.get(&eval_key) {
            return Ok(report.clone());
        }
        // A scenario-only edit reuses the minted character; the memo reports are rebuilt around it.
        let cached = self.chars.get(&char_key).cloned();
        match price_with(&canon, &opts, cached) {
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
