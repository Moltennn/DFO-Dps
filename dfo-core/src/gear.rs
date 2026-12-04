//! The enemy's gear: the rolls and the placement behind `gearEnemy` (src/target.js:555-567).
//!
//! Ported arms (JS file:line in each function's doc):
//! - the classic loadout, `rollEnemyEquipment` (combat/enemyEquipment.js:238-276) and `assignEnemyEquipment` (:228);
//! - the Roleplay & Realism enemy arm the Enemy Expansion delegate runs, `assignRriEnemyEquipment` (combat/
//!   rriEnemyEquipment.js:240-425), with the copy's reads of the DEX table (systems/enemyExpansion/dexEquipment.js),
//!   `convertOrcish` (rriEnemyEquipment.js:434-466, the armour and the weapons it changes), and the poisoned-weapon
//!   roll (systems/poisons.js:250-263);
//! - the equip table the arm places pieces with: `getItemHands`, `createEquipTable().getEquipSlot`, `wearLeavers`
//!   (characters/equipTable.js:33-129; systems/equip.js:404-414).
//!
//! The item a piece becomes in the target (`armourPiece`, target.js:489-494, which re-mints each piece through
//! `armorOfMaterial`) is [`mint_armour`]: the template's hit points by the plate ladder, and the custom class's chain
//! fold. Every roll is an explicit [`Rolls`] argument, in the order the JS draws it.
//!
//! Not ported (provably unobservable on the target path; the reason is beside each): `markFound` (foundMark.js, a mark
//! on the piece, not in the target), the item values and names (`setItemFields`'s `value`/`name`), the weapons' own
//! condition (`wornCondition`'s draw is ported, its result is not read), the arrow pile of an archer (its draws are
//! ported, the item is in `items` only, never worn), the loot `items` list, and `equipmentItems`.

use crate::boot::{Boot, RriSwitches};
use crate::generated::armor_materials::ARMOR_MATERIAL as AM;
use crate::generated::create_item_rows::MENS_PLAIN_ROBES;
use crate::generated::dex_equipment::DEX_EQUIPMENT_TABLE;
use crate::generated::enemy_entity::KNIGHT_CITYWATCH_ID;
use crate::generated::enemy_equipment::{ARMOR_ENUM, MATERIALS_BY_MODIFIER, WEAPONS_ENUM};
use crate::generated::equip::EQUIP_SLOT_NAMES;
use crate::generated::equip_rules::{SHIELD_INDICES, SLOT_RULES, WEAPON_HANDS};
use crate::generated::item_templates::ITEM_TEMPLATE_FACTS;
use crate::generated::mobile_types::MOBILE_TYPES as MT;
use crate::generated::paperdoll::EQUIP_SLOTS;
use crate::generated::poisons::POISON_START_VALUE;
use crate::generated::weapons::{CONDITION_MULTIPLIERS_BY_MATERIAL, WEAPON_MATERIALS as WM};
use crate::rolls::Rolls;
use crate::round::{js_max, js_min, to_int32, to_uint32, trunc};
use crate::target::{Career, Item, Target};
use crate::value::Value;
use crate::vendored::{custom_item_class, enemy_armor_values_with, ArmourPieceRef};

/// `ITEM_GROUPS` values the arms branch on (equipRules.js:12-43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// `ItemGroups.Weapons` (3).
    Weapons,
    /// `ItemGroups.Armor` (2).
    Armor,
    /// `ItemGroups.MensClothing` (6).
    MensClothing,
    /// `ItemGroups.WomensClothing` (12).
    WomensClothing,
}

/// A minted piece as the arms carry it: its group, template and material. Weapons carry no condition here (their
/// condition is never read, see the module doc).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub group: Group,
    pub template: f64,
    pub material: f64,
}

/// A left-hand item: a shield the classic loadout holds as a bare marker (`{ templateIndex, shield: true }`), or a
/// minted item (a weapon, or an armour shield of the arm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hand {
    Shield(f64),
    Item(Piece),
}

/// One armour piece as the loadout lists it (`armorPieces`): its template, material, and whether it is a shield.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceRef {
    pub piece: f64,
    pub material: f64,
    pub shield: bool,
}

/// What an arm answers (`{ rightHand, leftHand, armorPieces, armorValues }`, plus the poisoned right hand's type).
#[derive(Debug, Clone, PartialEq)]
pub struct GearOut {
    pub right: Option<Piece>,
    pub left: Option<Hand>,
    pub armor_pieces: Vec<PieceRef>,
    pub armor_values: [f64; 7],
    /// `rightHand.poisonType` (the poison roll of a monster's weapon), `None` when no poison was rolled.
    pub poison: Option<f64>,
}

/// The entity the arms read: the target as `gearEnemy` spreads it (target.js:559, `{ ...target, armor }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entity {
    /// `mobileType`.
    pub mobile_type: Option<f64>,
    /// `isClass` (truthiness).
    pub is_class: bool,
    /// `level` (the class arm's item level; `None` falls to the player level).
    pub level: Option<f64>,
    /// `armor` (`armorValues[0] ?? 0`): a monster's cap on the seven values.
    pub armor: f64,
    /// `career` (the DEX copy reads its forbidden armour).
    pub career: Option<Career>,
    /// `basics.team` (the mint row's team; `convertOrcish` reads it).
    pub team: Option<&'static str>,
}

/// `ARROW_TEMPLATE` (systems/inventory.js:142, `WEAPONS.Arrow`): 131 (`ARROW_TEMPLATE_INDEX`, scenes/corpseMarker.js:29).
/// The arm draws a roll for the arrow pile only when a template is this one, so the vectors check it.
// mutation: equivalent - the arrow pile is the only `create_weapon` call handed this constant (assign_class passes ARROW_TEMPLATE itself), and no bow the arm mints is 131 or 132 (`random_bow` draws 129..=130), so the draw and the arm's answer are the same for 131 and 132; the pile's Piece is never read (module doc).
const ARROW_TEMPLATE: f64 = 131.0;

fn weapon(name: &str) -> f64 {
    WEAPONS_ENUM
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(f64::NAN, |(_, v)| *v)
}

fn slot_named(name: &str) -> f64 {
    EQUIP_SLOT_NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(EQUIP_SLOTS.none, |(_, id)| *id)
}

/// `Math.floor(rolls() * 100) < chance` (formulas.js:51).
fn dice100(chance: f64, roll: f64) -> bool {
    (roll * 100.0).floor() < chance
}

/// The classic enemy equipment's `range(lo, hi)` (enemyEquipment.js:239): `lo..=hi`, both ends counted.
fn range_incl(r: &mut dyn Rolls, lo: f64, hi: f64) -> f64 {
    lo + (r.roll() * (hi + 1.0 - lo)).floor()
}

/// The Roleplay & Realism arm's `range(rolls, lo, hi)` (rriEnemyEquipment.js:78): `lo..hi`, `hi` not counted.
fn range_excl(r: &mut dyn Rolls, lo: f64, hi: f64) -> f64 {
    lo + (r.roll() * (hi - lo)).floor()
}

/// `randomMaterial(playerLevel, rolls)` (enemyEquipment.js:100-112): one roll, then the metal the ladder lands on. The
/// formula override registry (`formulaOverride`, combat/formulas.js) is empty on this path: no mod registers one.
pub fn random_material(player_level: f64, r: &mut dyn Rolls) -> f64 {
    let mut level_mod = player_level - 10.0;
    // mutation: equivalent - every player level the arms receive is a whole number (`enemy_target` refuses anything else,
    // `wholeLevel`), so `level_mod` is an integer: `>= 0`, `> 0` and `>= 1` differ only at level_mod 0, where the product
    // is 0 x either factor = 0.
    level_mod *= if level_mod >= 0.0 { 2.0 } else { 4.0 };
    let random_mod = (r.roll() * 256.0).floor();
    // mutation: equivalent - the lower clamp 0 and 1 both leave material 0 (MATERIALS_BY_MODIFIER[0] is 64, so every
    // combined below 64 takes the same first step); a cap of 256 and one of 257 both end at material 9, because the nine
    // ladder steps before the last sum to 254 and the clamp keeps 256 or 257 within 2..=3 of it.
    let mut combined = js_max(0.0, js_min(256.0, level_mod + random_mod));
    let mut material = 0usize;
    // mutation: equivalent - the last ladder step (5) only has to be tested while the loop is in range, and the bound
    // `material < len` never lets an out-of-range index through: `<= len` would read MATERIALS_BY_MODIFIER[10] on the 10th
    // iteration, but the nine prior steps sum to 254 and the clamp holds `combined` at most 256, so the tenth test is
    // either false or already out of the search (`material` reaches 10 only after subtracting all nine, leaves 2).
    while material < MATERIALS_BY_MODIFIER.len() && MATERIALS_BY_MODIFIER[material] < combined {
        combined -= MATERIALS_BY_MODIFIER[material];
        material += 1;
    }
    material as f64
}

/// `randomArmorMaterial(playerLevel, rolls)` (enemyEquipment.js:116-125): leather, chain, or plate (the metal is one
/// more `randomMaterial` roll).
pub fn random_armor_material(player_level: f64, r: &mut dyn Rolls) -> f64 {
    let roll = 1.0 + (r.roll() * 100.0).floor();
    if roll >= 70.0 {
        if roll >= 90.0 {
            return AM.iron + random_material(player_level, r);
        }
        return AM.chain;
    }
    AM.leather
}

/// The RRI copy's `coinFlip` (rriEnemyEquipment.js:79): `range(rolls, 0, 2) === 0`.
fn coin_flip(r: &mut dyn Rolls) -> bool {
    range_excl(r, 0.0, 2.0) == 0.0
}

/// `ARMOR_FLAG` (dexEquipment.js:48): the forbidden armour bits (`WeaponArmorShieldsBitfield >> 6 & 7`).
fn forbidden_armors(career: Option<&Career>) -> u32 {
    let bits = career
        .and_then(|c| c.weapon_armor_shields_bitfield)
        // mutation: equivalent - the shift right by 6 and the mask 7 discard every bit below 64, so the fallback 0 and 1 both answer 0 for a foe with no career bitfield.
        .unwrap_or(0.0);
    (to_uint32(bits) >> 6) & 0x07
}

// ---- the item classes and the equip table ------------------------------------------------------------------------

const HAND_RIGHT_ONLY: u8 = 1;
const HAND_LEFT_ONLY: u8 = 2;
const HAND_EITHER: u8 = 3;
// mutation: equivalent - each constant is only ever compared with the same constant (`item_hands`'s answer against
// HAND_BOTH in `leavers_for`/`wear_leavers`, and the `HAND_RIGHT_ONLY | HAND_BOTH` arm of `get_equip_slot`), so aliasing
// Both onto RightOnly (4 -> 1) changes nothing the arms can mint: the classic weapon rows the arms mint are Either or Both
// (WEAPON_HANDS never says RightOnly), so no Piece carries HAND_RIGHT_ONLY and the two tests agree. 4 -> 5 or 6 collides
// with no other constant. 4 -> 0 (None) and 4 -> 2 (LeftOnly) are observable, and the vectors and unit tests kill them.
const HAND_BOTH: u8 = 4;

/// The settings the equip table and the arms read: the RRI switches and the bow (`BowLeftHandWithSwitching`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctx {
    pub rri: RriSwitches,
    pub bow_left_hand: bool,
}

/// `customItemClass(templateIndex)` (rriItems.js:626) with the boot's switches.
fn custom(template: f64, ctx: &Ctx) -> Option<crate::vendored::CustomClass> {
    custom_item_class(template, Some(&ctx.rri))
}

/// `getItemHands(item, { bowLeftHand })` (characters/equipTable.js:33-77), the arms' cases only: a bow by the setting,
/// a custom class's hands, the classic weapon table, the shields. The thunderlock, pistolet and hand-wrap rows are
/// unreachable from the enemy arms (their templates are never minted here).
fn item_hands(p: &Piece, ctx: &Ctx) -> u8 {
    if p.group != Group::Weapons && p.group != Group::Armor {
        // mutation: equivalent - every `Piece` the arms add is Weapons, Armor or MensClothing (mint_weapon, mint_piece_armour,
        // mint_clothing), and the callers test `item_hands == HAND_BOTH` / `!= HAND_LEFT_ONLY` after their own group test;
        // a MensClothing piece therefore only needs an answer that is neither (0 and 1 both are).
        return 0;
    }
    if p.group == Group::Weapons && (p.template == 129.0 || p.template == 130.0) {
        return if ctx.bow_left_hand {
            HAND_LEFT_ONLY
        } else {
            HAND_BOTH
        };
    }
    if let Some(h) = custom(p.template, ctx).and_then(|c| c.item_hands) {
        return hands_named(h);
    }
    if let Some((_, h)) = WEAPON_HANDS.iter().find(|(k, _)| *k as f64 == p.template) {
        return hands_named(h);
    }
    if SHIELD_INDICES.contains(&p.template) {
        return HAND_LEFT_ONLY;
    }
    0
}

/// `ITEM_HANDS[name]` (equipTable.js:27).
fn hands_named(name: &str) -> u8 {
    match name {
        "RightOnly" => HAND_RIGHT_ONLY,
        "LeftOnly" => HAND_LEFT_ONLY,
        "Either" => HAND_EITHER,
        "Both" => HAND_BOTH,
        _ => 0,
    }
}

/// The player-facing hand law (`getItemHands`, characters/equipTable.js:33-77) over a whole item, not the arms' minted
/// `Piece`: a group outside Weapons/Armor has no hands (None); a bow is LeftOnly or Both by `bowLeftHand`
/// (:633-635); the Thunderlock, Pistolet and Hand Wraps take the three explicit arms (:66-71); then a custom class's
/// hands (RRI1), the generated `WEAPON_HANDS` row, and the shield list. `None` is `0`.
pub fn item_hands_of(item: &Value, ctx: &Ctx) -> u8 {
    let group = item.get("group").as_str().unwrap_or("");
    if group != "Weapons" && group != "Armor" {
        return 0;
    }
    let template = item.get("templateIndex").to_number();
    if group == "Weapons" && (template == 129.0 || template == 130.0) {
        return if ctx.bow_left_hand {
            HAND_LEFT_ONLY
        } else {
            HAND_BOTH
        };
    }
    if group == "Weapons" && template == 560.0 {
        return HAND_BOTH;
    }
    if group == "Weapons" && (template == 562.0 || template == 563.0) {
        return HAND_EITHER;
    }
    if let Some(h) = custom(template, ctx).and_then(|c| c.item_hands) {
        return hands_named(h);
    }
    if let Some((_, h)) = WEAPON_HANDS.iter().find(|(k, _)| *k as f64 == template) {
        return hands_named(h);
    }
    if SHIELD_INDICES.contains(&template) {
        return HAND_LEFT_ONLY;
    }
    0
}

/// `mayHold(item, hand)` (systems/equip.js:292-297) for the main hand: `Either`, `RightOnly` or `Both`. A shield
/// (`LeftOnly`) and a piece with no hands are refused. The same hand law the equip table reads.
pub fn can_hold_main_hand(item: &Value, ctx: &Ctx) -> bool {
    matches!(
        item_hands_of(item, ctx),
        HAND_RIGHT_ONLY | HAND_EITHER | HAND_BOTH
    )
}

/// `mayHold(item, hand)` for the off hand: `Either`, `LeftOnly` or `Both`. A main-hand-only piece is refused.
pub fn can_hold_off_hand(item: &Value, ctx: &Ctx) -> bool {
    matches!(
        item_hands_of(item, ctx),
        HAND_LEFT_ONLY | HAND_EITHER | HAND_BOTH
    )
}

/// Whether a piece takes both hands (`getItemHands` is `Both`), the one case that leaves no off hand.
pub fn is_two_handed(item: &Value, ctx: &Ctx) -> bool {
    item_hands_of(item, ctx) == HAND_BOTH
}

/// The equip table a character's worn list makes (`createEquipTable`, characters/equipTable.js:79): 27 slots, each the
/// item worn there. `leavers_for` is `wearLeavers` over it.
pub struct ValueTable {
    pub slots: [Option<Value>; 27],
}

impl ValueTable {
    pub fn empty() -> ValueTable {
        ValueTable {
            slots: [const { None }; 27],
        }
    }
}

/// A `Value` item's equip slot id as a slot index, when it holds a real one (the table's 0..26).
fn slot_index(item: &Value) -> Option<usize> {
    match item.get("equipSlot") {
        Value::Num(n) if n.is_finite() && n.trunc() == *n && (0.0..27.0).contains(n) => {
            Some(*n as usize)
        }
        _ => None,
    }
}

/// A character's worn list as its equip table: each item that carries a real `equipSlot` is placed there, the first of
/// two claiming one slot keeping it (as [`createEquipTable`](crate::gear) reads a save's items). A list entry is the
/// whole item, so the table answers exactly what the character carries.
pub fn table_of_worn(worn: &[Value]) -> ValueTable {
    let mut t = ValueTable::empty();
    for item in worn {
        let Some(i) = slot_index(item) else { continue };
        if t.slots[i].is_none() {
            t.slots[i] = Some(item.clone());
        }
    }
    t
}

/// `wearLeavers(entity, item, slot)` (systems/equip.js:404-414): the slots a wear takes off first - a two-hander both
/// hands, a piece put in the left hand bumps a two-hander held right, and the destination's occupant. Pure.
pub fn leavers_for(t: &ValueTable, item: &Value, slot: f64, ctx: &Ctx) -> Vec<f64> {
    if item.is_nullish() || slot == EQUIP_SLOTS.none {
        return Vec::new();
    }
    let mut out = Vec::new();
    if item.get("group").is_str("Weapons") && item_hands_of(item, ctx) == HAND_BOTH {
        out.push(EQUIP_SLOTS.left_hand);
        out.push(EQUIP_SLOTS.right_hand);
    }
    if slot == EQUIP_SLOTS.left_hand {
        if let Some(right) = &t.slots[EQUIP_SLOTS.right_hand as usize] {
            if item_hands_of(right, ctx) == HAND_BOTH {
                out.push(EQUIP_SLOTS.right_hand);
            }
        }
    }
    out.push(slot);
    out
}

/// The equip table of one entity (`createEquipTable`, equipTable.js:79): 27 slots, each the index of the piece in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub slots: [Option<usize>; 27],
    pub items: Vec<Piece>,
}

impl Table {
    fn new() -> Table {
        Table {
            slots: [None; 27],
            items: Vec::new(),
        }
    }

    /// The slot index of an equip slot id, when it is a real slot (`None` for the None slot and anything out of range).
    fn index(slot: f64) -> Option<usize> {
        if (0.0..27.0).contains(&slot) {
            Some(slot as usize)
        } else {
            None
        }
    }

    /// The piece in an equip slot (`slots[slot]`).
    fn at(&self, slot: f64) -> Option<Piece> {
        Table::index(slot)
            .and_then(|i| self.slots[i])
            .map(|k| self.items[k])
    }

    /// `isSlotOpen(slot)` (equipTable.js:82): a real slot, and empty.
    fn open(&self, slot: f64) -> bool {
        slot != EQUIP_SLOTS.none && Table::index(slot).is_some_and(|i| self.slots[i].is_none())
    }

    /// `getFirstSlot(a, b)` (equipTable.js:83): the first open of the two, else the first.
    fn first_slot(&self, a: f64, b: f64) -> f64 {
        if self.open(a) {
            a
        } else if self.open(b) {
            b
        } else {
            a
        }
    }
}

/// `createEquipTable().getEquipSlot(item)` (equipTable.js:91-126): the slot a piece is worn in, given the table as it
/// stands. A custom armour class names its slot; armour and clothing go by the generated rule; a weapon by its hands,
/// and a two-hander in the right hand pulls the next weapon into it.
fn get_equip_slot(t: &Table, p: &Piece, ctx: &Ctx) -> f64 {
    if p.group == Group::Armor {
        if let Some(slot) = custom(p.template, ctx).and_then(|c| c.equip_slot) {
            return slot_named(slot);
        }
    }
    match p.group {
        Group::Armor | Group::MensClothing | Group::WomensClothing => {
            let rule = match p.group {
                Group::Armor => SLOT_RULES
                    .armor
                    .iter()
                    .find(|(k, _)| *k as f64 == p.template)
                    .map(|(_, r)| (Some(r.slot), None)),
                Group::MensClothing => SLOT_RULES
                    .mens_clothing
                    .iter()
                    // mutation: equivalent - the arm's only clothing piece is MENS_PLAIN_ROBES (163, `mint_clothing`); the
                    // first row whose key differs is 141 and it names the same slot (ChestClothes) as 163's row, so the
                    // mutated search still answers ChestClothes.
                    .find(|(k, _)| *k as f64 == p.template)
                    .map(|(_, r)| (r.slot, r.pair)),
                _ => SLOT_RULES
                    .womens_clothing
                    .iter()
                    // mutation: equivalent - `mint_clothing` is the arms' only clothing mint and always answers
                    // Group::MensClothing (the player is absent, so `female` is false, rriEnemyEquipment.js:185/:363); no Piece
                    // an arm adds is WomensClothing, so this search never runs.
                    .find(|(k, _)| *k as f64 == p.template)
                    .map(|(_, r)| (r.slot, r.pair)),
            };
            match rule {
                None => EQUIP_SLOTS.none,
                Some((Some(slot), _)) => slot_named(slot),
                // mutation: equivalent - the arms' one clothing piece is MENS_PLAIN_ROBES (163), whose row names ChestClothes;
                // the only pair rows are the cloaks (154, 155, 191, 192) and `mint_clothing` never mints one, so no piece
                // reaches this arm and `first_slot` is not called.
                Some((None, Some(pair))) => t.first_slot(slot_named(pair[0]), slot_named(pair[1])),
                Some((None, None)) => EQUIP_SLOTS.none,
            }
        }
        Group::Weapons => {
            if let Some(right) = t.at(EQUIP_SLOTS.right_hand) {
                if item_hands(&right, ctx) == HAND_BOTH && item_hands(p, ctx) != HAND_LEFT_ONLY {
                    return EQUIP_SLOTS.right_hand;
                }
            }
            match item_hands(p, ctx) {
                HAND_RIGHT_ONLY | HAND_BOTH => EQUIP_SLOTS.right_hand,
                HAND_LEFT_ONLY => EQUIP_SLOTS.left_hand,
                HAND_EITHER => t.first_slot(EQUIP_SLOTS.right_hand, EQUIP_SLOTS.left_hand),
                _ => EQUIP_SLOTS.none,
            }
        }
    }
}

/// `wearLeavers(entity, item, slot)` (systems/equip.js:404-414): the slots a wear takes off first (a two-hander both
/// hands; a shield a held two-hander; the slot's own occupant). Pure: the table is read, never written.
fn wear_leavers(t: &Table, p: &Piece, slot: f64, ctx: &Ctx) -> Vec<f64> {
    if slot == EQUIP_SLOTS.none {
        return Vec::new();
    }
    let mut out = Vec::new();
    // mutation: equivalent - `item_hands` answers HAND_BOTH only for a Weapons piece (the armour rows' hands are 0/LeftOnly,
    // clothing and any other group 0), so the group conjunct never changes the answer: `p.group != Weapons && hands == BOTH`
    // and `p.group == Weapons || hands == BOTH` are both false exactly when the hands are not Both.
    if p.group == Group::Weapons && item_hands(p, ctx) == HAND_BOTH {
        out.push(EQUIP_SLOTS.left_hand);
        out.push(EQUIP_SLOTS.right_hand);
    }
    if slot == EQUIP_SLOTS.left_hand {
        if let Some(right) = t.at(EQUIP_SLOTS.right_hand) {
            if item_hands(&right, ctx) == HAND_BOTH {
                out.push(EQUIP_SLOTS.right_hand);
            }
        }
    }
    out.push(slot);
    out
}

/// `add(item, equip)` of the RRI class arm (rriEnemyEquipment.js:261-273): `wornCondition` draws one roll (every group
/// the arm adds takes it, :501-511), the piece joins `items`, and, when `equip`, it is worn in its slot after the
/// leavers come off. Returns the piece's index in `items`.
fn add(t: &mut Table, r: &mut dyn Rolls, ctx: &Ctx, p: Piece, equip: bool) -> usize {
    let _ = r.roll();
    let index = t.items.len();
    t.items.push(p);
    let slot = if equip {
        get_equip_slot(t, &p, ctx)
    } else {
        EQUIP_SLOTS.none
    };
    if slot != EQUIP_SLOTS.none {
        for s in wear_leavers(t, &p, slot, ctx) {
            if let Some(i) = Table::index(s) {
                t.slots[i] = None;
            }
        }
        if let Some(i) = Table::index(slot) {
            t.slots[i] = Some(index);
        }
    }
    index
}

// ---- minting ---------------------------------------------------------------------------------------------------

/// The fold a custom class's variant setter runs on a freshly minted piece (rriItems.js:506-519): a light piece of
/// Chain is Fur, which is Leather with `message` 1. Every other material is kept.
fn fold_material(template: f64, material: f64, ctx: &Ctx) -> f64 {
    let folds = custom(template, ctx).is_some_and(|c| c.folds_chain_to_fur);
    if folds && material == AM.chain {
        AM.leather
    } else {
        material
    }
}

/// `mintCondition`'s maximum for an armour piece (itemTemplates.js:336-350): the template's hit points, and a plate
/// piece scaled by its metal's multiplier (`trunc(max x mult / 4)`). A template with no row (every RRI class) is 0.
fn armour_max(template: f64, material: f64) -> f64 {
    let hit = ITEM_TEMPLATE_FACTS
        .iter()
        .find(|(k, _)| *k as f64 == template)
        .and_then(|(_, f)| f.hit_points)
        .unwrap_or(0.0);
    let mut max = hit;
    // mutation: equivalent, all four on this line. (1) `max > 0`, `max > 1`, `max >= 0`: the armour rows the arms wear
    // have hit points 512..4096 (102..=112) or none at all (RRI 515..=526), so no piece has 1, and a 0 piece computes
    // trunc(0 x mult / 4) = 0 under every guard. (2) `material >=` -> `>` differs only at iron (512), whose ladder entry is
    // 4.0: trunc(max x 4 / 4) is max, exactly what skipping the scale leaves. (3) `&&` -> `||` admits a below-iron material
    // with a nonzero max (leather 0 or chain 256): `(material - 512) as usize` saturates to 0, table entry 0 is 4.0, and
    // trunc(max x 4 / 4) is max again -- the same as not scaling.
    if max > 0.0 && material >= AM.iron {
        let mult = if material <= AM.daedric {
            CONDITION_MULTIPLIERS_BY_MATERIAL
                .get((material - AM.iron) as usize)
                .copied()
                // mutation: equivalent - `material` is an ARMOR_MATERIAL value the arms can mint (leather 0 through daedric
                // 521), so this branch runs only for >= iron and the index is inside the ten-entry table: `get` always
                // answers and the fallback is never read. (`>=` vs `>` differs only at iron, whose table entry is 4.0, and
                // trunc(max x 4 / 4) is max: the same as skipping the scale.)
                .unwrap_or(4.0)
        } else {
            // mutation: equivalent - unreachable, see the note above: no armour material exceeds daedric, so this `4.0` never
            // reaches `max` and 4 and 5 answer the same.
            4.0
        };
        max = trunc(max * mult / 4.0);
    }
    max
}

/// The worn piece's material after the mint (`setItemFields` then `armorOfMaterial`, itemTemplates.js:186-205).
fn mint_piece_armour(template: f64, material: f64, ctx: &Ctx) -> Piece {
    Piece {
        group: Group::Armor,
        template,
        material: fold_material(template, material, ctx),
    }
}

/// `armourPiece(templateIndex, { material })` (target.js:489-494) as the target holds it: the item the piece mints to
/// (`armorOfMaterial`, combat/enemyEquipment.js:210), at full condition (`condition` 1).
pub fn mint_armour(template: f64, material: f64, rri: Option<&RriSwitches>) -> Item {
    let ctx = Ctx {
        rri: rri.copied().unwrap_or(RriSwitches {
            enabled: false,
            new_weapons: false,
            new_armor: false,
            realistic_enemy_equipment: false,
        }),
        bow_left_hand: false,
    };
    let material = if rri.is_some() {
        fold_material(template, material, &ctx)
    } else {
        material
    };
    let max = armour_max(template, material);
    Item {
        is_armor: true,
        template_index: Some(template),
        material: Some(material),
        artifact: false,
        max_condition: Some(max),
        current_condition: Some(max),
    }
}

// ---- the classic loadout ---------------------------------------------------------------------------------------

/// The classic loadout's draws (enemyEquipment.js:238-276): the weapons, the left hand, and the six armour pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct Rolled {
    pub right: Option<Piece>,
    pub left: Option<Hand>,
    pub armor_pieces: Vec<PieceRef>,
}

/// `rollEnemyEquipment(entity, variant, playerLevel, rolls)` (enemyEquipment.js:238-276). The city watch's item level
/// is 1. `variant` `None` (JS null) takes the `else` arm with no chance. Each `dice100(chance, rolls())` draws its roll
/// before it is tested, even at a chance of 0.
pub fn roll_enemy_equipment(
    e: &Entity,
    variant: Option<f64>,
    player_level: f64,
    r: &mut dyn Rolls,
) -> Rolled {
    let item_level = if e.is_class && e.mobile_type == Some(KNIGHT_CITYWATCH_ID) {
        1.0
    } else {
        player_level
    };
    let right;
    let mut left = None;
    let mut armor_pieces = Vec::new();
    let mut chance = 0.0;
    if variant == Some(0.0) {
        let t = range_incl(r, weapon("Broadsword"), weapon("Longsword"));
        let m = random_material(item_level, r);
        right = Some(Piece {
            group: Group::Weapons,
            template: t,
            material: m,
        });
        chance = 50.0;
        let shield = range_incl(r, ARMOR_ENUM.buckler, ARMOR_ENUM.round_shield);
        if dice100(chance, r.roll()) {
            left = Some(Hand::Shield(shield));
            let mat = random_armor_material(item_level, r);
            armor_pieces.push(PieceRef {
                piece: shield,
                material: mat,
                shield: true,
            });
        } else if dice100(chance, r.roll()) {
            let t2 = range_incl(r, weapon("Dagger"), weapon("Shortsword"));
            let m2 = random_material(item_level, r);
            left = Some(Hand::Item(Piece {
                group: Group::Weapons,
                template: t2,
                material: m2,
            }));
        }
    } else {
        let t = range_incl(r, weapon("Claymore"), weapon("Battle Axe"));
        let m = random_material(item_level, r);
        right = Some(Piece {
            group: Group::Weapons,
            template: t,
            material: m,
        });
        if variant == Some(1.0) {
            chance = 75.0;
        } else if variant == Some(2.0) {
            chance = 90.0;
        }
    }
    for piece in [
        ARMOR_ENUM.helm,
        ARMOR_ENUM.right_pauldron,
        ARMOR_ENUM.left_pauldron,
        ARMOR_ENUM.cuirass,
        ARMOR_ENUM.greaves,
        ARMOR_ENUM.boots,
    ] {
        if dice100(chance, r.roll()) {
            let mat = random_armor_material(item_level, r);
            armor_pieces.push(PieceRef {
                piece,
                material: mat,
                shield: false,
            });
        }
    }
    Rolled {
        right,
        left,
        armor_pieces,
    }
}

/// `enemyArmorValues(entity, armorPieces)` (enemyEquipment.js:298-325) over the pieces the arms list: the armour
/// values, with the custom classes' body parts when the switches are given.
fn armour_values(e: &Entity, pieces: &[PieceRef], rri: Option<&RriSwitches>) -> [f64; 7] {
    let refs: Vec<ArmourPieceRef> = pieces
        .iter()
        .map(|p| ArmourPieceRef {
            piece: Some(p.piece),
            material: Some(p.material),
            shield: p.shield,
        })
        .collect();
    enemy_armor_values_with(e.is_class, e.armor, &refs, rri)
}

/// `assignEnemyEquipment(entity, variant, playerLevel, rolls)` (enemyEquipment.js:228-231): the classic loadout and its
/// armour values. The delegate's default when Enemy Expansion is off.
pub fn assign_enemy_equipment(
    e: &Entity,
    variant: Option<f64>,
    player_level: f64,
    r: &mut dyn Rolls,
) -> GearOut {
    let rolled = roll_enemy_equipment(e, variant, player_level, r);
    let armor_values = armour_values(e, &rolled.armor_pieces, None);
    GearOut {
        right: rolled.right,
        left: rolled.left,
        armor_pieces: rolled.armor_pieces,
        armor_values,
        poison: None,
    }
}

/// `equipmentVariantFor(careerIndex, isClass, rolls)` (enemyEquipment.js:397-402): the loadout a career gets. A class
/// draws `Range(0, 2)`; a monster with no table row has none.
pub fn equipment_variant_for(
    career_index: Option<f64>,
    is_class: bool,
    r: &mut dyn Rolls,
) -> Option<f64> {
    match career_index {
        Some(c) if c == 7.0 || c == 21.0 => Some(0.0),
        Some(c) if c == 8.0 || c == 12.0 => Some(1.0),
        Some(24.0) => Some(2.0),
        _ => {
            if is_class {
                Some((r.roll() * 2.0).floor())
            } else {
                None
            }
        }
    }
}

// ---- the Roleplay & Realism arm (the Enemy Expansion delegate) ------------------------------------------------

/// `convertOrcish(entity, eq, rolls)` (rriEnemyEquipment.js:434-466): an Orcs-team foe's Ebony-and-up (a Warlord's
/// Mithril-and-up) is Orcish 80% of the time. One roll is drawn only for an Orcs-team foe. The weapons and the armour
/// it names take the Orcish material. The loot `items` of the entity are not on the target, so they are not visited.
fn convert_orcish(e: &Entity, mob: Option<f64>, eq: &mut Rolled, r: &mut dyn Rolls) {
    if e.team != Some("Orcs") {
        return;
    }
    if !dice100(80.0, r.roll()) {
        return;
    }
    let convert_from = if mob == Some(MT.orc_warlord) {
        WM.mithril
    } else {
        WM.ebony
    };
    let orcish = |m: f64| f64::from(to_int32(m) & 0xff) >= convert_from;
    if let Some(p) = eq.right.as_mut() {
        if p.group == Group::Weapons && orcish(p.material) {
            p.material = WM.orcish;
        }
    }
    if let Some(Hand::Item(p)) = eq.left.as_mut() {
        // mutation: equivalent - a `Hand::Item` in `left` is only ever minted as a weapon: `roll_enemy_equipment`'s else
        // branch answers `Hand::Shield` or a `Hand::Item` built by `createWeapon` (group Weapons), never an armour piece.
        if p.group == Group::Weapons && orcish(p.material) {
            p.material = WM.orcish;
        }
    }
    for a in eq.armor_pieces.iter_mut() {
        if orcish(a.material) {
            a.material = AM.orcish;
        }
    }
}

/// `rollEnemyWeaponPoison(mobileType, playerLevel, rolls)` (systems/poisons.js:250-263): a class, an Orc, a Centaur or
/// an Orc Sergeant, above player level 1; 5% (60% for an Assassin); the poison is `128 + Range(0, 8)`.
pub fn roll_enemy_weapon_poison(
    mob: Option<f64>,
    player_level: f64,
    r: &mut dyn Rolls,
) -> Option<f64> {
    if player_level <= 1.0 {
        return None;
    }
    let mob = mob?;
    let is_class = (to_int32(mob) & 128) != 0 && mob != MT.none;
    if !is_class && mob != MT.orc && mob != MT.centaur && mob != MT.orc_sergeant {
        return None;
    }
    let chance = if mob == MT.assassin { 60.0 } else { 5.0 };
    if !dice100(chance, r.roll()) {
        return None;
    }
    Some(POISON_START_VALUE + (r.roll() * 8.0).floor())
}

/// The DEX copy's `dexClassTable(mobileId, propsOf)` (dexEquipment.js:39-45): the class a foe's kit is drawn by. The
/// table's `equipmentTable` names it (`Guard` is the City Watch's); with no table the foe is its own class. `None` is a
/// table naming no class the arm knows.
fn dex_class_table(mobile: f64, mudex: bool) -> Option<f64> {
    if !crate::round::is_integer(mobile) {
        return None;
    }
    let key = format!("{}/{}", u8::from(mudex), mobile as i64);
    // mutation: equivalent - DEX_EQUIPMENT_TABLE is empty (the generated rows are `props.equipmentTable`, and no mod
    // registers one: `buildDexEquipment` finds none, and rust-data.mjs asserts templates 513..526 stay unregistered), so
    // every search answers None for `==` and for `!=` alike, and the pair is the foe's own class either way.
    match DEX_EQUIPMENT_TABLE.iter().find(|(k, _)| *k == key.as_str()) {
        None => Some(mobile),
        Some((_, table)) => {
            let name = table.to_lowercase();
            // mutation: equivalent - this arm runs only when the search answered Some, and DEX_EQUIPMENT_TABLE is empty
            // (no mod table is registered), so `name` is never built from a row and the "guard" test is unreachable.
            if name == "guard" {
                Some(MT.knight_city_watch)
            } else {
                class_by_name(&name)
            }
        }
    }
}

/// `CLASS_BY_NAME` (dexEquipment.js:31-35): the eighteen classes by their lowercased names (the City Watch is "guard").
fn class_by_name(name: &str) -> Option<f64> {
    let m = MT;
    Some(match name {
        "mage" => m.mage,
        "spellsword" => m.spellsword,
        "battlemage" => m.battlemage,
        "sorcerer" => m.sorcerer,
        "healer" => m.healer,
        "nightblade" => m.nightblade,
        "bard" => m.bard,
        "burglar" => m.burglar,
        "rogue" => m.rogue,
        "acrobat" => m.acrobat,
        "thief" => m.thief,
        "assassin" => m.assassin,
        "monk" => m.monk,
        "archer" => m.archer,
        "ranger" => m.ranger,
        "barbarian" => m.barbarian,
        "warrior" => m.warrior,
        "knight" => m.knight,
        _ => return None,
    })
}

/// The arm's class, as its switch tests it (`switch (cls)` in rriEnemyEquipment.js:283-376).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cls {
    Archer,
    Ranger,
    Barbarian,
    Knight,
    CityWatch,
    Monk,
    Spellsword,
    Warrior,
    Rogue,
    Mage,
    Sorcerer,
    Healer,
    Assassin,
    Battlemage,
    Acrobat,
    Bard,
    Burglar,
    Nightblade,
    Thief,
    /// A class the arm does not name (its default arm).
    Unknown,
}

fn cls_of(id: Option<f64>) -> Cls {
    let Some(id) = id else {
        return Cls::Unknown;
    };
    let m = MT;
    let table = [
        (m.archer, Cls::Archer),
        (m.ranger, Cls::Ranger),
        (m.barbarian, Cls::Barbarian),
        (m.knight, Cls::Knight),
        (m.knight_city_watch, Cls::CityWatch),
        (m.monk, Cls::Monk),
        (m.spellsword, Cls::Spellsword),
        (m.warrior, Cls::Warrior),
        (m.rogue, Cls::Rogue),
        (m.mage, Cls::Mage),
        (m.sorcerer, Cls::Sorcerer),
        (m.healer, Cls::Healer),
        (m.assassin, Cls::Assassin),
        (m.battlemage, Cls::Battlemage),
        (m.acrobat, Cls::Acrobat),
        (m.bard, Cls::Bard),
        (m.burglar, Cls::Burglar),
        (m.nightblade, Cls::Nightblade),
        (m.thief, Cls::Thief),
    ];
    table
        .iter()
        .find(|(k, _)| *k == id)
        .map_or(Cls::Unknown, |(_, c)| *c)
}

/// The arm's piece for one slot of the armour pass (rriEnemyEquipment.js:378-382): the DEX copy's template (its coin is
/// drawn only past the first two tests), the material (drawn whether or not a piece is minted), then the add.
fn armour_slot(
    t: &mut Table,
    r: &mut dyn Rolls,
    ctx: &Ctx,
    item_level: f64,
    career: Option<&Career>,
    slot: &str,
) {
    let template = dex_armour_template(slot, career, &ctx.rri, r);
    let material = random_armor_material(item_level, r);
    if template != -1.0 {
        let p = mint_piece_armour(template, material, ctx);
        add(t, r, ctx, p, true);
    }
}

/// `DEX_RRICompat.GetArmorTemplateIndex` (dexEquipment.js:83-90): the classic piece, or with newArmor and plate
/// forbidden a coin between it and the chain set (the chain then the leather), else nothing (-1).
fn dex_armour_template(
    slot: &str,
    career: Option<&Career>,
    rri: &RriSwitches,
    r: &mut dyn Rolls,
) -> f64 {
    let forbidden = forbidden_armors(career);
    if !rri.module(rri.new_armor) || (forbidden & 4) == 0 || coin_flip(r) {
        return classic_piece(slot);
    }
    if (forbidden & 2) == 0 {
        return chain_piece(slot);
    }
    if (forbidden & 1) == 0 {
        return leather_piece(slot);
    }
    -1.0
}

/// `CLASSIC_PIECE` (dexEquipment.js:53-61).
fn classic_piece(slot: &str) -> f64 {
    match slot {
        "ChestArmor" => ARMOR_ENUM.cuirass,
        "LegsArmor" => ARMOR_ENUM.greaves,
        "LeftArm" => ARMOR_ENUM.left_pauldron,
        "RightArm" => ARMOR_ENUM.right_pauldron,
        "Feet" => ARMOR_ENUM.boots,
        "Gloves" => ARMOR_ENUM.gauntlets,
        "Head" => ARMOR_ENUM.helm,
        // mutation: equivalent - the arm's armour pass calls `armour_slot` with exactly these seven names (assign_class's
        // ChestArmor, LegsArmor, Feet, Head, RightArm, LeftArm, Gloves, rriEnemyEquipment.js:383-399), so this arm is
        // unreachable and -1 and 0 answer the same nothing.
        _ => -1.0,
    }
}

/// `CHAIN_PIECE` (dexEquipment.js:62-70); the RRI item indices of rriEnemyEquipment.js:53-68 (`RRI_ITEM`).
fn chain_piece(slot: &str) -> f64 {
    match slot {
        "ChestArmor" => 515.0,
        "LegsArmor" => 516.0,
        "LeftArm" => 517.0,
        "RightArm" => 518.0,
        "Feet" => 519.0,
        "Gloves" => 524.0,
        "Head" => 522.0,
        // mutation: equivalent - `chain_piece` is reached only from `dex_armour_template` with the same seven slot names the
        // armour pass uses (assign_class), so this arm is unreachable and -1 and 0 answer the same nothing.
        _ => -1.0,
    }
}

/// `LEATHER_PIECE` (dexEquipment.js:71-79).
fn leather_piece(slot: &str) -> f64 {
    match slot {
        "ChestArmor" => 520.0,
        "LegsArmor" => 521.0,
        "LeftArm" => 525.0,
        "RightArm" => 526.0,
        "Feet" => 523.0,
        "Gloves" => 524.0,
        "Head" => 522.0,
        // mutation: equivalent - `leather_piece` is reached only from `dex_armour_template` with the seven slot names the
        // armour pass uses (assign_class), so this arm is unreachable and -1 and 0 answer the same nothing.
        _ => -1.0,
    }
}

/// `mintClothing(female, templateIndex, rolls)` (rriEnemyEquipment.js:185-195): the robes of the sex, a variant drawn
/// when the template has variants. The player is absent, so the sex is male (`female` false) and the robes are the
/// men's (createItemRows.js:36).
fn mint_clothing(r: &mut dyn Rolls, template: f64) -> Piece {
    let variants = ITEM_TEMPLATE_FACTS
        .iter()
        // mutation: equivalent - the arm mints only MENS_PLAIN_ROBES (163), whose row exists (variants 2), so the fallback
        // is never read; and a `!=` search instead lands on row 0 (variants 12), which still draws exactly one roll below.
        .find(|(k, _)| *k as f64 == template)
        .and_then(|(_, f)| f.variants)
        // mutation: equivalent - the row for 163 carries variants 2, so `and_then` answers Some and no default is read.
        .unwrap_or(0.0);
    // mutation: equivalent - the row carries variants 2, so `> 0` and `> 1` both draw; the drawn variant is discarded
    // (a `Piece` holds no variant), so the range's lower end only has to keep the draw, which 0 and 1 both do.
    if variants > 0.0 {
        let _ = range_excl(r, 0.0, variants);
    }
    Piece {
        group: Group::MensClothing,
        template,
        // mutation: equivalent - a clothing Piece's material is never read: `enemy_armor_values_with` reads a material only
        // for a non-shield armour piece, and the robes are MensClothing, which `enemyArmorValues` skips (a clothing piece is
        // not "Armor"); so 0 and 1 answer the same `Piece`.
        material: 0.0,
    }
}

/// `mintWeapon(templateIndex, material, rolls)` (rriEnemyEquipment.js:163-176): a custom weapon by its SetItem writes,
/// a classic one by `createWeapon`; neither draws a roll (only the arrow does, and no arm mints one here).
fn mint_weapon(template: f64, material: f64) -> Piece {
    Piece {
        group: Group::Weapons,
        template,
        material,
    }
}

/// `createWeapon(templateIndex, material, rolls)` (enemyEquipment.js:146-180): the arrow draws its stack (one roll).
fn create_weapon(template: f64, material: f64, r: &mut dyn Rolls) -> Piece {
    if template == ARROW_TEMPLATE {
        // mutation: equivalent - `stackCount` is a number on a throwaway object the arm drops (createWeapon's answer is
        // read only for an arrow's draw), so the multiplier's value never reaches a Piece; 20 and 21 both draw one roll.
        let _ = (r.roll() * 20.0).floor();
    }
    mint_weapon(template, material)
}

/// The arm's weapon-choice helpers (rriEnemyEquipment.js:71-119).
fn random_bow(r: &mut dyn Rolls) -> f64 {
    range_excl(r, weapon("Short Bow"), weapon("Long Bow") + 1.0)
}

fn random_longblade(r: &mut dyn Rolls) -> f64 {
    range_excl(r, weapon("Broadsword"), weapon("Longsword") + 1.0)
}

fn random_shortblade(r: &mut dyn Rolls) -> f64 {
    if dice100(40.0, r.roll()) {
        weapon("Shortsword")
    } else {
        range_excl(r, weapon("Dagger"), weapon("Wakazashi") + 1.0)
    }
}

/// `oneOf(rolls, array)`: `array[range(rolls, 0, length)]`, one roll.
fn one_of(r: &mut dyn Rolls, array: &[f64]) -> f64 {
    array[range_excl(r, 0.0, array.len() as f64) as usize]
}

fn random_blunt(r: &mut dyn Rolls, newer: bool) -> f64 {
    let blunt = [weapon("Mace"), weapon("Flail"), weapon("Warhammer")];
    let blunt_new = [weapon("Mace"), weapon("Flail"), weapon("Warhammer"), 514.0];
    if newer {
        one_of(r, &blunt_new)
    } else {
        one_of(r, &blunt)
    }
}

fn random_axe(r: &mut dyn Rolls, newer: bool) -> f64 {
    let axe = [weapon("Battle Axe"), weapon("War Axe")];
    let axe_new = [weapon("Battle Axe"), weapon("War Axe"), 513.0];
    if newer {
        one_of(r, &axe_new)
    } else {
        one_of(r, &axe)
    }
}

fn random_axe_or_blade(r: &mut dyn Rolls, newer: bool) -> f64 {
    if coin_flip(r) {
        random_axe(r, newer)
    } else {
        random_longblade(r)
    }
}

fn random_blunt_or_blade(r: &mut dyn Rolls, newer: bool) -> f64 {
    if coin_flip(r) {
        random_blunt(r, newer)
    } else {
        random_longblade(r)
    }
}

fn random_big_weapon(r: &mut dyn Rolls) -> f64 {
    let mut w = range_excl(r, weapon("Claymore"), weapon("War Axe") + 1.0);
    if w == weapon("Dai-Katana") && dice100(90.0, r.roll()) {
        w = weapon("Claymore");
    }
    w
}

fn secondary_weapon(r: &mut dyn Rolls, newer: bool) -> f64 {
    match range_excl(r, 0.0, 4.0) as i64 {
        0 => weapon("Dagger"),
        1 => weapon("Shortsword"),
        2 => {
            if newer {
                513.0
            } else {
                weapon("Short Bow")
            }
        }
        _ => weapon("Short Bow"),
    }
}

fn combat_class_weapon(cls: Cls, r: &mut dyn Rolls, newer: bool) -> f64 {
    match cls {
        Cls::Barbarian => random_big_weapon(r),
        Cls::Knight => {
            if coin_flip(r) {
                random_blunt(r, newer)
            } else {
                random_longblade(r)
            }
        }
        Cls::CityWatch => random_axe_or_blade(r, newer),
        Cls::Monk => random_blunt(r, newer),
        _ => random_longblade(r),
    }
}

/// `DEX_RRICompat`'s arm, the class branch of `assignRriEnemyEquipment` (rriEnemyEquipment.js:283-376 with the copy's
/// reads, dexEquipment.js:94-99: `unknownArmed`, `equipsSecondary`). The class's kit, its armour pass, then the worn
/// set and the armour values (the class clamp to 60).
fn assign_class(
    e: &Entity,
    mobile: f64,
    cls_id: Option<f64>,
    variant: Option<f64>,
    player_level: f64,
    ctx: &Ctx,
    r: &mut dyn Rolls,
) -> GearOut {
    let cls = cls_of(cls_id);
    let newer = ctx.rri.module(ctx.rri.new_weapons);
    let item_level = if mobile == MT.knight_city_watch {
        1.0
    } else {
        e.level.unwrap_or(player_level)
    };
    let chance = 50.0;
    let mut armored = 100.0;
    let mut t = Table::new();
    match cls {
        Cls::Archer | Cls::Ranger => {
            let w = random_bow(r);
            let m = random_material(item_level, r);
            let bow = create_weapon(w, m, r);
            add(&mut t, r, ctx, bow, true);
            let w2 = if mobile == MT.ranger {
                random_longblade(r)
            } else {
                random_shortblade(r)
            };
            let m2 = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w2, m2), false);
            // The arrow pile: its stack (CreateWeapon, one roll) and `range(rolls, 4, 17)` (one roll). Never worn.
            let _ = create_weapon(ARROW_TEMPLATE, WM.iron, r);
            // mutation: equivalent - the pile's `stackCount` is discarded (`items.push(arrowPile)` in the JS, nothing in the
            // port), so only the one drawn roll matters: 4..17, 5..17 and 4..18 all draw exactly one roll.
            let _ = range_excl(r, 4.0, 17.0);
            armored = 60.0;
        }
        Cls::Barbarian
        | Cls::Knight
        | Cls::CityWatch
        | Cls::Monk
        | Cls::Spellsword
        | Cls::Warrior
        | Cls::Rogue => {
            if variant == Some(0.0) {
                let w = combat_class_weapon(cls, r, newer);
                let m = random_material(item_level, r);
                add(&mut t, r, ctx, mint_weapon(w, m), true);
                if dice100(chance, r.roll()) {
                    let shield = random_shield(r);
                    let mat = random_armor_material(item_level, r);
                    add(&mut t, r, ctx, mint_piece_armour(shield, mat, ctx), true);
                } else if dice100(chance, r.roll()) {
                    let w2 = secondary_weapon(r, newer);
                    let m2 = random_material(item_level, r);
                    add(&mut t, r, ctx, mint_weapon(w2, m2), true);
                }
                if !(cls == Cls::Knight || cls == Cls::Warrior) {
                    armored = 80.0;
                }
            } else {
                let w = random_big_weapon(r);
                let m = random_material(item_level, r);
                add(&mut t, r, ctx, mint_weapon(w, m), true);
                if !(cls == Cls::Knight || cls == Cls::Warrior) {
                    armored = 90.0;
                }
            }
            if cls == Cls::Barbarian {
                armored = 30.0;
            }
        }
        Cls::Mage | Cls::Sorcerer | Cls::Healer => {
            let m = random_material(item_level, r);
            let staff = create_weapon(weapon("Staff"), m, r);
            add(&mut t, r, ctx, staff, true);
            if dice100(chance, r.roll()) {
                let w = random_shortblade(r);
                let m2 = random_material(item_level, r);
                add(&mut t, r, ctx, mint_weapon(w, m2), false);
            }
            let robes = mint_clothing(r, MENS_PLAIN_ROBES);
            add(&mut t, r, ctx, robes, true);
            armored = 35.0;
        }
        Cls::Assassin => {
            let w = random_axe_or_blade(r, newer);
            let m = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w, m), true);
            let w2 = random_axe_or_blade(r, newer);
            let m2 = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w2, m2), false);
            armored = 65.0;
        }
        Cls::Battlemage => {
            let w = random_blunt_or_blade(r, newer);
            let m = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w, m), true);
            let w2 = random_blunt_or_blade(r, newer);
            let m2 = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w2, m2), false);
            armored = 75.0;
        }
        Cls::Acrobat | Cls::Bard | Cls::Burglar | Cls::Nightblade | Cls::Thief => {
            let w = random_shortblade(r);
            let m = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w, m), true);
            if dice100(chance, r.roll()) {
                let w2 = secondary_weapon(r, newer);
                let m2 = random_material(trunc(item_level / 2.0), r);
                add(&mut t, r, ctx, mint_weapon(w2, m2), true);
            }
            armored = 50.0;
        }
        Cls::Unknown => {
            // The copy's `unknownArmed` (dexEquipment.js:97): a longblade, armored 50.
            let w = random_longblade(r);
            let m = random_material(item_level, r);
            add(&mut t, r, ctx, mint_weapon(w, m), true);
            // mutation: equivalent - `cls_of`'s table names every class id (128..=146), and `dex_class_table` answers the
            // foe's own id because the DEX table is empty (see the note there); so `cls_id` is never None and `Cls::Unknown`
            // is never selected: this arm's armoured value feeds no armour-pass decision.
            armored = 50.0;
        }
    }

    // The armour pass (rriEnemyEquipment.js:383-399): the torso, the legs, the feet, the head, then the arms and gloves.
    // A barbarian's legs and head draw a second chance, only when the first fails (JS `||`).
    let barbarian = mobile == MT.barbarian;
    let career = e.career;
    if dice100(armored, r.roll()) {
        armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "ChestArmor");
    }
    armored -= 10.0;
    if dice100(armored, r.roll()) || (barbarian && dice100(armored + 50.0, r.roll())) {
        armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "LegsArmor");
    }
    armored -= 10.0;
    if dice100(armored, r.roll()) {
        armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "Feet");
    }
    armored -= 10.0;
    if dice100(armored, r.roll()) || (barbarian && dice100(armored + 50.0, r.roll())) {
        armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "Head");
    }
    armored -= 20.0;
    // mutation: equivalent - `armored` starts at 100, 90, 80, 75, 65, 60, 50, 35 or 30 and the four steps below subtract
    // 10+10+10+20, so the value here is start - 50: 50, 40, 30, 25, 15, 10, 0, -15 or -20. None is 1, so `> 0` and `> 1`
    // admit exactly the same classes (the sneaky arm's 0 and the barbarian's -20 stay out either way).
    if armored > 0.0 {
        if dice100(armored, r.roll()) {
            armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "RightArm");
        }
        if dice100(armored, r.roll()) {
            armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "LeftArm");
        }
        if dice100(armored, r.roll()) {
            armour_slot(&mut t, r, ctx, item_level, career.as_ref(), "Gloves");
        }
    }

    // The table as the last EquipItem left it: the worn pieces in add order, the two hands.
    let mut armor_pieces = Vec::new();
    for (i, p) in t.items.iter().enumerate() {
        let worn = t.slots.contains(&Some(i));
        if worn && p.group == Group::Armor {
            armor_pieces.push(PieceRef {
                piece: p.template,
                material: p.material,
                shield: (ARMOR_ENUM.buckler..=ARMOR_ENUM.tower_shield).contains(&p.template),
            });
        }
    }
    let right = t.at(EQUIP_SLOTS.right_hand);
    let left = t.at(EQUIP_SLOTS.left_hand).map(Hand::Item);
    let armor_values = armour_values(e, &armor_pieces, Some(&ctx.rri));
    GearOut {
        right,
        left,
        armor_pieces,
        armor_values,
        poison: None,
    }
}

/// `random_shield` (rriEnemyEquipment.js:81): `range(rolls, Buckler, Round_Shield + 1)`.
fn random_shield(r: &mut dyn Rolls) -> f64 {
    range_excl(r, ARMOR_ENUM.buckler, ARMOR_ENUM.round_shield + 1.0)
}

/// `assignRriEnemyEquipment(entity, variant, playerLevel, { read })` (rriEnemyEquipment.js:240-257) through the Enemy
/// Expansion copy (`createDexEquipmentAssigner`, dexEquipment.js:104-107). `None` where the realistic switch is off
/// (the caller then runs ItemHelper's arm). A monster runs the classic loadout, then the poison and the Orcish pass; a
/// class runs its own arm. `mudex` is the table set the copy reads (`Meaner Monsters` beside DEX, dexInstall.js:190).
pub fn assign_rri_enemy_equipment(
    e: &Entity,
    variant: Option<f64>,
    player_level: f64,
    mudex: bool,
    boot: &Boot,
    r: &mut dyn Rolls,
) -> Option<GearOut> {
    if !boot.rri.module(boot.rri.realistic_enemy_equipment) {
        return None;
    }
    let ctx = Ctx {
        rri: boot.rri,
        bow_left_hand: boot.bow_left_hand,
    };
    if !e.is_class {
        let mut eq = roll_enemy_equipment(e, variant, player_level, r);
        let poison = if eq.right.is_some() {
            roll_enemy_weapon_poison(e.mobile_type, player_level, r)
        } else {
            None
        };
        convert_orcish(e, e.mobile_type, &mut eq, r);
        let armor_values = armour_values(e, &eq.armor_pieces, Some(&boot.rri));
        return Some(GearOut {
            right: eq.right,
            left: eq.left,
            armor_pieces: eq.armor_pieces,
            armor_values,
            poison,
        });
    }
    let mob = e.mobile_type?;
    let cls_id = dex_class_table(mob, mudex);
    Some(assign_class(e, mob, cls_id, variant, player_level, &ctx, r))
}

// ---- gearEnemy ---------------------------------------------------------------------------------------------------

/// The entity `gearEnemy` hands the arms (target.js:559): the target's fields with `armor` = `armorValues[0] ?? 0`.
pub fn entity_of(t: &Target) -> Entity {
    Entity {
        mobile_type: t.mobile_type,
        is_class: t.is_class == Some(true),
        level: t.level,
        // mutation: equivalent - every Target the arms read comes from `make_target`, which fills seven armour values
        // (`f.armor_values.unwrap_or_else(|| vec![0.0; 7])`), so `first()` is always Some and the fallback is never read.
        armor: t.armor_values.first().copied().unwrap_or(0.0),
        career: if t.has_career { Some(t.career) } else { None },
        team: t.basics.and_then(|b| b.team),
    }
}

/// `equipArmour(target, pieces)` (target.js:503-523) for the descriptors `gearEnemy` passes (no `group`, so each mints
/// through `armourPiece`). Each goes to its body part's slot (a shield to the left hand) when that slot is empty.
pub fn equip_armour_descriptors(
    target: &mut Target,
    descs: &[(f64, f64)],
    rri: Option<&RriSwitches>,
) {
    let items: Vec<Item> = descs
        .iter()
        .map(|(template, material)| mint_armour(*template, *material, rri))
        .collect();
    crate::target::equip_armour_with(target, &items, false, rri);
}

/// `gearEnemy(target, { playerLevel, rolls })` (target.js:555-567). The loadout is the variant's (a career's, or a
/// class's `Range(0, 2)`); under Enemy Expansion the delegate's arm answers first, else the classic loadout. The pieces
/// are worn (`equipArmour`), and the target's armour values are the loadout's. A target with no variant is unchanged.
/// `player_level` `None` is `target.level ?? 1` (the JS default).
pub fn gear_enemy(target: &mut Target, boot: &Boot, player_level: Option<f64>, r: &mut dyn Rolls) {
    // mutation: equivalent - every Target the gear vectors read comes from `make_target`, which sets `level` (`Some(level)`,
    // default 1), so `target.level` is always Some and the `1.0` fallback is never read.
    let pl = player_level.unwrap_or_else(|| target.level.unwrap_or(1.0));
    let Some(variant) =
        equipment_variant_for(target.career_index, target.is_class == Some(true), r)
    else {
        return;
    };
    let e = entity_of(target);
    // mutation: equivalent - `assign_rri_enemy_equipment` (the only reader) passes `mudex` straight to `dex_class_table`,
    // whose `!=` search over the empty DEX_EQUIPMENT_TABLE answers None for either bit, and the class is the foe's own id
    // in both cases; so the two rows are the same table set, as the module doc says (`dexInstall.js:190` with no DEX rows).
    let mudex = boot.enemy_expansion && boot.meaner_monsters;
    let delegated = if boot.enemy_expansion {
        assign_rri_enemy_equipment(&e, Some(variant), pl, mudex, boot, r)
    } else {
        None
    };
    let eq = match delegated {
        Some(eq) => eq,
        None => assign_enemy_equipment(&e, Some(variant), pl, r),
    };
    let descs: Vec<(f64, f64)> = eq
        .armor_pieces
        .iter()
        .map(|a| (a.piece, a.material))
        .collect();
    equip_armour_descriptors(target, &descs, Some(&boot.rri));
    target.armor_values = eq.armor_values.to_vec();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value::{Null, Num, Obj, Str};

    fn item(group: &str, template: f64, slot: Option<f64>) -> Value {
        let mut it = Value::Obj(vec![]);
        it.set("group", Str(group.to_owned()));
        it.set("templateIndex", Num(template));
        it.set("equipSlot", slot.map_or(Null, Num));
        it
    }

    fn ctx() -> Ctx {
        Ctx {
            rri: crate::boot::RriSwitches::shipped(),
            bow_left_hand: false,
        }
    }

    #[test]
    fn a_worn_mark_names_a_slot_only_when_it_is_a_real_one() {
        // An integer in the table's 0..26 names its slot; a fraction, a slot past the table, a nullish mark and a
        // non-number name none (`createEquipTable` is `new Array(27)`, so only those keys are slots).
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(19.0))), Some(19));
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(0.0))), Some(0));
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(26.0))), Some(26));
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(19.5))), None);
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(27.0))), None);
        assert_eq!(slot_index(&item("Weapons", 121.0, Some(-1.0))), None);
        assert_eq!(slot_index(&item("Weapons", 121.0, None)), None);
        let mut text = Obj(vec![]);
        text.set("group", Str("Weapons".to_owned()));
        text.set("equipSlot", Str("19".to_owned()));
        assert_eq!(slot_index(&text), None);
    }

    /// LOCAL INVARIANT: `wearLeavers`' two guards and its left-hand bump, read through the whole-item form. A nullish
    /// item and a None slot take nothing off; a piece put in the left hand bumps a two-hander held right.
    #[test]
    fn the_leavers_read_the_hand_and_the_table() {
        let mut held = item("Weapons", 123.0, Some(19.0));
        held.set("equipSlot", Num(19.0));
        let table = table_of_worn(&[held.clone()]);
        let shield = item("Armor", 112.0, None);
        // A shield in the left hand bumps the held two-hander (systems/equip.js:408-412).
        assert_eq!(
            leavers_for(&table, &shield, EQUIP_SLOTS.left_hand, &ctx()),
            vec![19.0, 21.0]
        );
        // Nothing for a nullish item, and nothing for the None slot.
        assert!(leavers_for(&table, &Value::Null, EQUIP_SLOTS.right_hand, &ctx()).is_empty());
        assert!(leavers_for(&table, &shield, EQUIP_SLOTS.none, &ctx()).is_empty());
        // A shield in an empty table's left hand takes only that slot.
        let empty = table_of_worn(&[]);
        assert_eq!(
            leavers_for(&empty, &shield, EQUIP_SLOTS.left_hand, &ctx()),
            vec![21.0]
        );
    }

    #[test]
    fn a_worn_list_makes_its_table_and_hands_decide_the_slots() {
        let worn = [
            item("Weapons", 123.0, Some(19.0)),
            item("Armor", 112.0, Some(21.0)),
        ];
        let table = table_of_worn(&worn);
        assert_eq!(table.slots[19].as_ref(), Some(&worn[0]));
        assert_eq!(table.slots[21].as_ref(), Some(&worn[1]));
        // A one-hander in the main hand takes only the right-hand occupant off.
        let one = item("Weapons", 121.0, None);
        assert_eq!(
            leavers_for(&table, &one, EQUIP_SLOTS.right_hand, &ctx()),
            vec![19.0]
        );
        // A two-hander clears both hands, in `wearLeavers`' order (left, then right, then its own).
        let two = item("Weapons", 123.0, None);
        assert_eq!(
            leavers_for(&table, &two, EQUIP_SLOTS.right_hand, &ctx()),
            vec![21.0, 19.0, 19.0]
        );
        // A shield is never a main-hand piece.
        let shield = item("Armor", 112.0, None);
        assert!(!can_hold_main_hand(&shield, &ctx()));
        assert!(can_hold_main_hand(&one, &ctx()));
    }

    /// LOCAL INVARIANT: the Piece form of the hand law (`item_hands`), which the arms read, agrees with the whole-item form
    /// and reads the bow setting: 129/130 are LeftOnly with `BowLeftHandWithSwitching` and Both without
    /// (characters/equipTable.js:43-51). The vectors run the shipped boot only (both hands), so this pins the other setting;
    /// a minted bow takes the same branch either way, so the rest of the row set is pinned once.
    #[test]
    fn the_piece_hand_law_reads_the_bow_setting() {
        let both = ctx();
        let left_bow = Ctx {
            bow_left_hand: true,
            ..both
        };
        let piece = |group: Group, template: f64| Piece {
            group,
            template,
            material: 0.0,
        };
        for bow in [129.0, 130.0] {
            assert_eq!(item_hands(&piece(Group::Weapons, bow), &both), HAND_BOTH);
            assert_eq!(
                item_hands(&piece(Group::Weapons, bow), &left_bow),
                HAND_LEFT_ONLY
            );
        }
        // The classic rows beside it, and a group with no hands at all.
        assert_eq!(
            item_hands(&piece(Group::Weapons, 113.0), &both),
            HAND_EITHER
        );
        assert_eq!(item_hands(&piece(Group::Weapons, 115.0), &both), HAND_BOTH);
        assert_eq!(
            item_hands(&piece(Group::Armor, 109.0), &both),
            HAND_LEFT_ONLY
        );
        assert_eq!(item_hands(&piece(Group::Armor, 102.0), &both), 0);
    }

    /// LOCAL INVARIANT: the player-facing hand law over every row the game's tables hold, at both bow settings, so the
    /// Forge's hand guard and the arms' `getItemHands` cannot drift apart on a row a GUI can offer. The arms' own reading
    /// is pinned by the maketarget vectors; this pins the whole-item form beside it.
    #[test]
    fn the_hand_law_over_every_row() {
        let both = ctx();
        let left_bow = Ctx {
            bow_left_hand: true,
            ..both
        };
        let hands =
            |group: &str, template: f64, c: &Ctx| item_hands_of(&item(group, template, None), c);
        // RightOnly / Either / Both of the classic weapon rows.
        assert_eq!(hands("Weapons", 113.0, &both), HAND_EITHER); // Dagger
        assert_eq!(hands("Weapons", 115.0, &both), HAND_BOTH); // Staff
        assert_eq!(hands("Weapons", 123.0, &both), HAND_BOTH); // Dai-katana
                                                               // The two bows read the setting (characters/equipTable.js:43-51, ItemEquipTable.cs:633-635).
        assert_eq!(hands("Weapons", 129.0, &both), HAND_BOTH);
        assert_eq!(hands("Weapons", 130.0, &both), HAND_BOTH);
        assert_eq!(hands("Weapons", 129.0, &left_bow), HAND_LEFT_ONLY);
        assert_eq!(hands("Weapons", 130.0, &left_bow), HAND_LEFT_ONLY);
        // The three explicit departures ahead of the generated row.
        assert_eq!(hands("Weapons", 560.0, &both), HAND_BOTH); // Thunderlock
        assert_eq!(hands("Weapons", 562.0, &both), HAND_EITHER); // Pistolet
        assert_eq!(hands("Weapons", 563.0, &both), HAND_EITHER); // Hand Wraps
                                                                 // Shields are LeftOnly, and a group with no hands is None.
        assert_eq!(hands("Armor", 109.0, &both), HAND_LEFT_ONLY);
        assert_eq!(hands("Armor", 102.0, &both), 0);
        assert_eq!(hands("Jewellery", 135.0, &both), 0);
        assert_eq!(hands("Weapons", 999.0, &both), 0);
        // A custom class's hands answer before the classic row (rriItems.js:626; 513 is the Archer's Axe, Either).
        let rri = Ctx {
            rri: crate::boot::RriSwitches {
                enabled: true,
                new_weapons: true,
                new_armor: true,
                realistic_enemy_equipment: true,
            },
            bow_left_hand: false,
        };
        assert_eq!(hands("Weapons", 513.0, &rri), HAND_EITHER);
        assert_eq!(hands("Armor", 515.0, &rri), 0);
        // `hands_named` keeps no name it does not know: a class row with no hands is None.
        assert_eq!(hands_named("NoHands"), 0);
    }
}
