//! Live edits: change one part of a [`Build`], price the result, and compare two reports.
//!
//! Nothing here has its own rules. An edit is applied by [`apply_edit`], whose gear and Firmament arms are the
//! Forge's own previews ([`crate::forge_gear::preview_equip_main_hand`]'s hand law, [`crate::forge::preview_allocate`],
//! [`crate::forge::preview_refund`]); [`what_if`] then prices the edited build through the same [`Evaluator`] the
//! GUI already uses, and [`compare`] is pure arithmetic over two [`Report`]s. No edit mutates its input.

use crate::build::{Build, Fault, ItemSpec, Line, Slot};
use crate::evaluate::{compare_priced, Delta, EvalOptions, Evaluator, Report};
use crate::firmament_law::{Node, Tree, TreeFault};
use crate::forge::{AllocateFault, Budget, RefundFault};
use crate::forge_gear::GearFault;
use crate::scenario::{CoreRules, GameBuild, Hands, ScenarioSpec, Swing, TargetSpec, Trait};
use crate::value::Value::{Num, Obj, Str};
use std::sync::Arc;

/// One edit of a build. [`Edit::Batch`] applies its children in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Stat(u8, f64),
    Skill(u8, f64),
    Level(f64),
    Race(crate::build::RaceId),
    /// `Some` sets a martial path, `None` clears it.
    Path(Option<String>),
    Equip(Slot, ItemSpec),
    Unequip(Slot),
    /// `Some` sets the line, `None` removes it. An index equal to the length appends (`Some` only).
    Line(Slot, u8, Option<Line>),
    /// `Some` sets the gem, `None` empties the socket. An index equal to the length appends (`Some` only).
    Socket(Slot, u8, Option<String>),
    Allocate(String),
    Refund(String),
    Tree(Tree),
    Scenario(ScenarioEdit),
    GameBuild(GameBuild),
    Batch(Vec<Edit>),
}

/// One replacement of a [`ScenarioSpec`] field.
#[derive(Debug, Clone, PartialEq)]
pub enum ScenarioEdit {
    Target(TargetSpec),
    Core(CoreRules),
    Rri(bool),
    Traits(Vec<Trait>),
    Health(f64),
    Swing(Swing),
    CritDamage(bool),
    PassiveOn(bool),
    Stacks(f64),
    Rhythm(bool),
    Unaware(bool),
    FirstBlow(bool),
    HealthShare(f64),
    AttackerHealthShare(f64),
    BackstabUptime(f64),
    Hands(Hands),
    BowSpam(bool),
    PotencyPct(f64),
    Pierce(f64),
}

/// Why an edit could not be applied. Each arm is a rule the lower layer already owns.
#[derive(Debug, Clone, PartialEq)]
pub enum EditFault {
    Gear(Slot, GearFault),
    /// The piece cannot be worn in the hand the edit names.
    HandLaw(&'static str),
    /// No such stat/skill/line/socket index.
    OutOfRange(&'static str, u8),
    /// An allocation or refund needs a known sky.
    NoSky,
    /// A refund's silver depends on Renown; an unknown Renown cannot price it.
    RenownUnknown,
    Allocate(AllocateFault),
    Refund(RefundFault),
    Tree(TreeFault),
}

impl EditFault {
    pub fn message(&self) -> String {
        match self {
            EditFault::Gear(_, fault) => fault.message(),
            EditFault::HandLaw(why) => (*why).to_owned(),
            EditFault::OutOfRange(what, index) => format!("no {what} {index}"),
            EditFault::NoSky => "the Firmament is unknown: choose a sign first".to_owned(),
            EditFault::RenownUnknown => {
                "Renown is unknown, so a refund's silver cannot be priced".to_owned()
            }
            EditFault::Allocate(fault) => fault.message(),
            EditFault::Refund(fault) => fault.message(),
            EditFault::Tree(fault) => fault.message(),
        }
    }
}

/// The build an edit leaves and the pieces it took off (in the wear's own order).
#[derive(Debug, Clone, PartialEq)]
pub struct EditOutcome {
    pub build: Build,
    pub displaced: Vec<(Slot, ItemSpec)>,
}

/// Apply one edit without pricing it. The input is never mutated.
pub fn apply_edit(build: &Build, edit: &Edit) -> Result<EditOutcome, EditFault> {
    let mut out = EditOutcome {
        build: build.clone(),
        displaced: Vec::new(),
    };
    apply_into(&mut out, edit)?;
    Ok(out)
}

fn apply_into(out: &mut EditOutcome, edit: &Edit) -> Result<(), EditFault> {
    match edit {
        Edit::Stat(index, value) => {
            let stat = out
                .build
                .character
                .stats
                .get_mut(usize::from(*index))
                .ok_or(EditFault::OutOfRange("stat", *index))?;
            *stat = *value;
        }
        Edit::Skill(index, value) => {
            let skill = out
                .build
                .character
                .skills
                .get_mut(usize::from(*index))
                .ok_or(EditFault::OutOfRange("skill", *index))?;
            *skill = *value;
        }
        Edit::Level(value) => out.build.character.level = *value,
        Edit::Race(race) => out.build.character.race = *race,
        Edit::Path(path) => out.build.character.martial_path = path.clone(),
        Edit::Equip(slot, item) => equip(out, *slot, item)?,
        Edit::Unequip(slot) => {
            if let Some(taken) = out.build.gear.slots.remove(slot) {
                out.displaced.push((*slot, taken));
            }
        }
        Edit::Line(slot, index, line) => line_edit(out, *slot, *index, line.clone())?,
        Edit::Socket(slot, index, gem) => socket_edit(out, *slot, *index, gem.clone())?,
        Edit::Allocate(key) => allocate(out, key)?,
        Edit::Refund(key) => refund(out, key)?,
        Edit::Tree(tree) => out.build.firmament.sky = crate::build::Sky::Tree(tree.clone()),
        Edit::Scenario(edit) => apply_scenario(&mut out.build.scenario, edit),
        Edit::GameBuild(build) => out.build.scenario.game_build = *build,
        Edit::Batch(edits) => {
            for edit in edits {
                apply_into(out, edit)?;
            }
        }
    }
    Ok(())
}

fn apply_scenario(spec: &mut ScenarioSpec, edit: &ScenarioEdit) {
    match edit {
        ScenarioEdit::Target(target) => spec.target = target.clone(),
        ScenarioEdit::Core(core) => spec.core = *core,
        ScenarioEdit::Rri(on) => spec.rri = *on,
        ScenarioEdit::Traits(traits) => spec.traits = traits.clone(),
        ScenarioEdit::Health(health) => spec.health = *health,
        ScenarioEdit::Swing(swing) => spec.swing = *swing,
        ScenarioEdit::CritDamage(on) => spec.crit_damage = *on,
        ScenarioEdit::PassiveOn(on) => spec.passive_on = *on,
        ScenarioEdit::Stacks(stacks) => spec.stacks = *stacks,
        ScenarioEdit::Rhythm(on) => spec.rhythm = *on,
        ScenarioEdit::Unaware(on) => spec.unaware = *on,
        ScenarioEdit::FirstBlow(on) => spec.first_blow = *on,
        ScenarioEdit::HealthShare(share) => spec.health_share = *share,
        ScenarioEdit::AttackerHealthShare(share) => spec.attacker_health_share = *share,
        ScenarioEdit::BackstabUptime(uptime) => spec.backstab_uptime = *uptime,
        ScenarioEdit::Hands(hands) => spec.hands = *hands,
        ScenarioEdit::BowSpam(on) => spec.bow_spam = *on,
        ScenarioEdit::PotencyPct(pct) => spec.potency_pct = *pct,
        ScenarioEdit::Pierce(pierce) => spec.pierce = *pierce,
    }
}

/// The hand-law record of a piece, as `leavers_for` reads it (group and template only).
fn hand_record(item: &ItemSpec) -> crate::value::Value {
    let group = crate::forge_gear::item_group(f64::from(item.template)).unwrap_or("Weapons");
    let mut out = Obj(vec![]);
    out.set("group", Str(group.to_owned()));
    out.set("templateIndex", Num(f64::from(item.template)));
    out
}

/// Wear `item` in `slot`, taking off exactly the pieces the game's `wearLeavers` would.
fn equip(out: &mut EditOutcome, slot: Slot, item: &ItemSpec) -> Result<(), EditFault> {
    // A Minted piece is held to the strict spec here, so the caller sees the same sentence `validate` would.
    if item.origin == crate::build::Origin::Minted {
        item.mint().map_err(|fault| EditFault::Gear(slot, fault))?;
    }
    let ctx = crate::forge_gear::shipped_ctx();
    let record = hand_record(item);
    if slot == Slot::right_hand() && !crate::gear::can_hold_main_hand(&record, &ctx) {
        return Err(EditFault::HandLaw(
            "that piece cannot be held in the main hand",
        ));
    }
    if slot == Slot::left_hand() && !crate::gear::can_hold_off_hand(&record, &ctx) {
        return Err(EditFault::HandLaw(
            "that piece cannot be held in the off hand",
        ));
    }
    let mut table = crate::gear::ValueTable::empty();
    for (worn_slot, worn) in &out.build.gear.slots {
        if worn_slot.0 < 27 {
            table.slots[usize::from(worn_slot.0)] = Some(hand_record(worn));
        }
    }
    let leavers = crate::gear::leavers_for(&table, &record, f64::from(slot.0), &ctx);
    for leaver in leavers {
        if !(0.0..27.0).contains(&leaver) {
            continue;
        }
        let leaver = Slot(leaver as u8);
        if let Some(taken) = out.build.gear.slots.remove(&leaver) {
            out.displaced.push((leaver, taken));
        }
    }
    out.build.gear.slots.insert(slot, item.clone());
    Ok(())
}

fn line_edit(
    out: &mut EditOutcome,
    slot: Slot,
    index: u8,
    line: Option<Line>,
) -> Result<(), EditFault> {
    let item = out
        .build
        .gear
        .slots
        .get_mut(&slot)
        .ok_or(EditFault::OutOfRange("worn piece in slot", slot.0))?;
    let at = usize::from(index);
    match line {
        Some(line) if at == item.lines.len() => item.lines.push(line),
        Some(line) => {
            let target = item
                .lines
                .get_mut(at)
                .ok_or(EditFault::OutOfRange("line", index))?;
            *target = line;
        }
        None => {
            if at >= item.lines.len() {
                return Err(EditFault::OutOfRange("line", index));
            }
            item.lines.remove(at);
        }
    }
    Ok(())
}

fn socket_edit(
    out: &mut EditOutcome,
    slot: Slot,
    index: u8,
    gem: Option<String>,
) -> Result<(), EditFault> {
    let item = out
        .build
        .gear
        .slots
        .get_mut(&slot)
        .ok_or(EditFault::OutOfRange("worn piece in slot", slot.0))?;
    let at = usize::from(index);
    match gem {
        Some(gem) if at == item.sockets.len() => item.sockets.push(Some(gem)),
        Some(gem) => {
            let target = item
                .sockets
                .get_mut(at)
                .ok_or(EditFault::OutOfRange("socket", index))?;
            *target = Some(gem);
        }
        None => {
            if at >= item.sockets.len() {
                return Err(EditFault::OutOfRange("socket", index));
            }
            item.sockets[at] = None;
        }
    }
    Ok(())
}

fn known_tree(build: &Build) -> Result<(Tree, Budget), EditFault> {
    let tree = match &build.firmament.sky {
        crate::build::Sky::Unknown => return Err(EditFault::NoSky),
        crate::build::Sky::Tree(tree) => tree.clone(),
    };
    let budget = build
        .firmament
        .budget
        .unwrap_or_else(|| Budget::new(crate::generated::firmament::FIRMAMENT_STARS, 0.0));
    Ok((tree, budget))
}

fn allocate(out: &mut EditOutcome, key: &str) -> Result<(), EditFault> {
    let (tree, budget) = known_tree(&out.build)?;
    let preview =
        crate::forge::preview_allocate(&tree, key, budget).map_err(EditFault::Allocate)?;
    out.build.firmament.sky = crate::build::Sky::Tree(preview.resulting_tree);
    Ok(())
}

fn refund(out: &mut EditOutcome, key: &str) -> Result<(), EditFault> {
    let (tree, _) = known_tree(&out.build)?;
    // A refund costs silver by Renown; an unknown Renown is a caveat, never a zero.
    let renown = out.build.character.renown.ok_or(EditFault::RenownUnknown)?;
    let preview = crate::forge::preview_refund(&tree, key, renown).map_err(EditFault::Refund)?;
    out.build.firmament.sky = crate::build::Sky::Tree(preview.resulting_tree);
    Ok(())
}

/// A star of the sky (its key, name and canvas position), for a GUI drawing the tree.
pub fn nodes() -> Vec<Node> {
    crate::generated::firmament::FIRM_NODES
        .iter()
        .map(|(key, _)| crate::firmament_law::node(key).expect("a generated node is a star"))
        .collect()
}

/// Apply `edit`, price the edited build, and compare it to the base. The edited build is priced FIRST, so an
/// invalid base does not stop the edit from being answered; the delta is `None` when the base itself faults
/// (there is nothing to compare against). Both reports are memo hits when the GUI has already shown them.
pub fn what_if(
    evaluator: &mut Evaluator,
    build: &Build,
    edit: &Edit,
    options: &EvalOptions,
) -> Result<(Arc<Report>, Option<Delta>), Fault> {
    let outcome = apply_edit(build, edit).map_err(Fault::Edit)?;
    let after = evaluator.evaluate(&outcome.build, options)?;
    let before = evaluator.evaluate(build, options);
    let delta = match before {
        Ok(before) => Some(compare_priced(&before, &after)),
        // An invalid base has nothing to compare against: the edited build still prices.
        Err(Fault::Invalid(_)) => None,
        Err(fault) => return Err(fault),
    };
    Ok((after, delta))
}

/// The rows [`compare_slot`] answers for one candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotRow {
    pub item: ItemSpec,
    pub headline: crate::evaluate::Headline,
    pub delta: Option<Delta>,
    pub displaced: Vec<(Slot, ItemSpec)>,
}

/// Price every candidate in `slot`, each against the same base report. A base that faults leaves every row
/// priced but with `delta: None`.
pub fn compare_slot(
    evaluator: &mut Evaluator,
    build: &Build,
    slot: Slot,
    candidates: &[ItemSpec],
    options: &EvalOptions,
) -> Vec<Result<SlotRow, Fault>> {
    let base = evaluator.evaluate(build, options).ok();
    candidates
        .iter()
        .map(|item| {
            let outcome =
                apply_edit(build, &Edit::Equip(slot, item.clone())).map_err(Fault::Edit)?;
            let report = evaluator.evaluate(&outcome.build, options)?;
            Ok(SlotRow {
                item: item.clone(),
                headline: report.headline.clone(),
                delta: base.as_ref().map(|base| compare_priced(base, &report)),
                displaced: outcome.displaced,
            })
        })
        .collect()
}

/// What allocating each star of the sky would do, from the build's current tree. The outer error is the price
/// of the base build; a star the law refuses is `Err` with that refusal. It prices each star on a scratch
/// [`Evaluator`], so the caller's memo is not evicted by ~500 one-off builds.
pub type StarDeltas = Vec<(String, Result<Delta, AllocateFault>)>;

pub fn star_deltas(
    evaluator: &mut Evaluator,
    build: &Build,
    options: &EvalOptions,
) -> Result<StarDeltas, Fault> {
    let base = evaluator.evaluate(build, options)?;
    let mut scratch = Evaluator::new(evaluator.book().clone());
    let mut out = Vec::with_capacity(crate::generated::firmament::FIRM_NODES.len());
    for (key, _) in crate::generated::firmament::FIRM_NODES {
        let key = (*key).to_owned();
        let entry = match apply_edit(build, &Edit::Allocate(key.clone())) {
            Err(EditFault::Allocate(fault)) => (key, Err(fault)),
            // An unknown sky is "no sign chosen"; the other edits cannot arise from an `Allocate`.
            Err(_) => (key, Err(AllocateFault::NoStart)),
            Ok(outcome) => match scratch.evaluate(&outcome.build, options) {
                Ok(report) => (key, Ok(compare_priced(&base, &report))),
                // `preview_allocate` proved the tree whole and within budget, so the priced build cannot fault.
                // If it ever does, that is a real model fault, not a star refusal: surface it.
                Err(fault) => {
                    return Err(fault);
                }
            },
        };
        out.push(entry);
    }
    Ok(out)
}
