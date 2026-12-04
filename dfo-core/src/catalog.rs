//! The GUI's catalogues: stable ids and display names for everything a build editor offers.
//!
//! Every id here is the game's own (template indices, material ids, registry names); a GUI shows `name` and sends
//! `id` back into [`crate::build`] / [`crate::edit`]. Nothing is re-invented: each function reads the generated
//! table or the port's own module. Order is the table's, so the list is stable across runs.
//!
//! **Careers.** The repository has no player-class catalogue (the design's Q1), so [`careers`] answers the
//! theory record only: what a hand-made build starts from. An import may supply any typed `CareerRecord`.

use std::sync::OnceLock;

use crate::build::{CareerRecord, ItemSpec, Rarity};
use crate::generated::armor_materials::ARMOR_MATERIAL;
use crate::generated::data::{
    BOSS_TRAITS, BOSS_TRAIT_TEXT, MARTIAL_PATHS, RACE_NAMES, SKILL_NAMES, WEAPONS,
};
use crate::generated::enchant_data::{ENCHANTMENT_PARAM_NAMES, ENCHANTMENT_PRICE_ROWS};
use crate::generated::equip::EQUIP_SLOT_NAMES;
use crate::generated::equip_rules::{SLOT_RULES, WEAPON_HANDS};
use crate::generated::firmament::{FIRM_EDGES, FIRM_NODES, SIGNS, START_KEYS};
use crate::generated::gem_grades::{ALL_GEM_IDS, GEM_GRADES, GEM_IDS, GEM_ROW_GRADES};
use crate::generated::loot_rarity::{
    AFFIX_KINDS, AFFIX_KIND_NAMES, AFFIX_PARAM_NUM, AFFIX_PARAM_STR, AFFIX_RANGES,
};
use crate::value::Value;

/// A weapon the editor offers: its template id, display name, skill id, hand law word and socket count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponEntry {
    pub template: u16,
    pub name: &'static str,
    pub skill: Option<u8>,
    /// `RightOnly` / `LeftOnly` / `Either` / `Both`, or `None` for a piece with no hands.
    pub hands: Option<&'static str>,
    pub sockets: u8,
}

/// One piece a slot accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateEntry {
    pub template: u16,
    pub name: &'static str,
    pub group: &'static str,
}

/// One affix kind a group and rarity can roll, with its params and its value band.
#[derive(Debug, Clone, PartialEq)]
pub struct AffixEntry {
    pub kind: &'static str,
    /// `Some` for a technique line (a proc with no prefix/suffix), `None` for the rest.
    pub slot: Option<&'static str>,
    /// The param namespace: names, skill ids, or none.
    pub params: AffixParams,
    /// The rarity's `(low, high)` band.
    pub band: (f64, f64),
}

/// The params an affix kind takes.
#[derive(Debug, Clone, PartialEq)]
pub enum AffixParams {
    Name(&'static [&'static str]),
    Id(&'static [f64]),
    None,
}

/// A gem line for a weapon or for other gear.
#[derive(Debug, Clone, PartialEq)]
pub struct GemLine {
    pub gem: &'static str,
    pub target: &'static str,
    pub kind: &'static str,
    pub param: Option<&'static str>,
    /// The line's value at each grade, in `GEM_GRADES` order where the row gives one.
    pub values: &'static [f64],
}

/// A Legendary record that fits a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegendaryEntry {
    pub id: &'static str,
    pub name: &'static str,
}

/// One enchantment price row. `kind`/`param` are the typed `i16` pair an [`crate::build::Enchantment`] carries.
#[derive(Debug, Clone, PartialEq)]
pub struct EnchantmentEntry {
    /// The type's display name (`Cast When Used`, ...).
    pub kind: &'static str,
    pub kind_id: i16,
    pub param: i16,
    pub name: String,
    pub cost: f64,
}

/// A weapon imprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImprintEntry {
    pub id: String,
    pub name: String,
}

/// A Firmament star with its canvas position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeEntry {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub ring: &'static str,
    pub sector: &'static str,
    pub x: f64,
    pub y: f64,
}

/// A sign or a preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedEntry {
    pub id: &'static str,
    pub name: &'static str,
}

/// A Firmament preset: its id and display name (both owned, since the preset table is parsed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetEntry {
    pub id: String,
    pub name: String,
}

/// A race, path, skill or trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyedEntry {
    pub id: &'static str,
    pub name: &'static str,
}

/// A race: its typed id and display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaceEntry {
    pub id: crate::build::RaceId,
    pub name: &'static str,
}

/// A skill: its typed id (0..=34) and display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillEntry {
    pub id: u8,
    pub name: &'static str,
}

/// An equip slot: its typed value and display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotEntry {
    pub slot: crate::build::Slot,
    pub name: &'static str,
}

/// A target the scenario can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetEntry {
    pub id: &'static str,
    pub name: &'static str,
}

/// Every target kind, grouped as the CLI's `--target` groups them.
#[derive(Debug, Clone, PartialEq)]
pub struct Targets {
    pub reference: Vec<TargetEntry>,
    pub gate: TargetEntry,
    pub encounters: Vec<TargetEntry>,
}

fn template_name_of(template: i64) -> &'static str {
    crate::forge_gear::template_name(template as f64).unwrap_or("")
}

fn skill_id_of(template: i64) -> Option<u8> {
    crate::save::weapon_skill(&Value::Num(template as f64)).map(|id| id as u8)
}

fn hands_of(template: i64) -> Option<&'static str> {
    WEAPON_HANDS
        .iter()
        .find(|(t, _)| *t == template)
        .map(|(_, hands)| *hands)
}

/// The weapons the editor offers, in the generated table's order.
pub fn weapons() -> &'static [WeaponEntry] {
    static TABLE: OnceLock<Vec<WeaponEntry>> = OnceLock::new();
    TABLE.get_or_init(|| {
        WEAPONS
            .iter()
            .filter(|(_, w)| !w.name.is_empty() && w.max > 0.0)
            .map(|(template, w)| WeaponEntry {
                template: *template as u16,
                name: w.name,
                skill: skill_id_of(*template),
                hands: hands_of(*template),
                sockets: crate::gear_lines::sockets_for(&Value::Num(*template as f64)) as u8,
            })
            .collect()
    })
}

/// The templates a slot accepts, in table order.
pub fn items_for(slot: crate::build::Slot) -> Vec<TemplateEntry> {
    let name = EQUIP_SLOT_NAMES
        .iter()
        .find(|(_, id)| *id == f64::from(slot.0))
        .map(|(name, _)| *name)
        .unwrap_or("None");
    let mut out = Vec::new();
    if slot == crate::build::Slot::right_hand() || slot == crate::build::Slot::left_hand() {
        for (template, w) in WEAPONS {
            if w.name.is_empty() || w.max <= 0.0 {
                continue;
            }
            let hands = hands_of(*template);
            let holds = if slot == crate::build::Slot::right_hand() {
                matches!(hands, Some("Either" | "RightOnly" | "Both"))
            } else {
                matches!(hands, Some("Either" | "LeftOnly" | "Both"))
            };
            if holds {
                out.push(TemplateEntry {
                    template: *template as u16,
                    name: w.name,
                    group: "Weapons",
                });
            }
        }
        // The off hand also takes a shield: the armor table's `LeftHand` rows. The right hand's loop above has
        // no `RightHand` armor row, so the armour pass below only adds anything for the left hand.
    }
    for (template, rule) in SLOT_RULES.armor {
        if rule.slot == name {
            out.push(TemplateEntry {
                template: *template as u16,
                name: template_name_of(*template),
                group: "Armor",
            });
        }
    }
    for (template, rule) in SLOT_RULES.jewellery {
        if rule.pair.contains(&name) {
            out.push(TemplateEntry {
                template: *template as u16,
                name: template_name_of(*template),
                group: "Jewellery",
            });
        }
    }
    for (template, rule) in SLOT_RULES.mens_clothing {
        let fits = rule.slot == Some(name) || rule.pair.is_some_and(|p| p.contains(&name));
        if fits {
            out.push(TemplateEntry {
                template: *template as u16,
                name: template_name_of(*template),
                group: "MensClothing",
            });
        }
    }
    for (template, rule) in SLOT_RULES.womens_clothing {
        let fits = rule.slot == Some(name) || rule.pair.is_some_and(|p| p.contains(&name));
        if fits {
            out.push(TemplateEntry {
                template: *template as u16,
                name: template_name_of(*template),
                group: "WomensClothing",
            });
        }
    }
    out
}

/// The materials a group's ladder holds, as `(id, name)` in ladder order.
pub fn materials(group: &str) -> Vec<(u16, &'static str)> {
    use crate::generated::data::MATERIALS;
    match group {
        "Weapons" => MATERIALS
            .iter()
            .enumerate()
            .map(|(i, name)| (i as u16, *name))
            .collect(),
        "Armor" => vec![
            (ARMOR_MATERIAL.leather as u16, "Leather"),
            (ARMOR_MATERIAL.chain as u16, "Chain"),
            (ARMOR_MATERIAL.chain2 as u16, "Chain (fine)"),
            (ARMOR_MATERIAL.iron as u16, "Iron"),
            (ARMOR_MATERIAL.steel as u16, "Steel"),
            (ARMOR_MATERIAL.silver as u16, "Silver"),
            (ARMOR_MATERIAL.elven as u16, "Elven"),
            (ARMOR_MATERIAL.dwarven as u16, "Dwarven"),
            (ARMOR_MATERIAL.mithril as u16, "Mithril"),
            (ARMOR_MATERIAL.adamantium as u16, "Adamantium"),
            (ARMOR_MATERIAL.ebony as u16, "Ebony"),
            (ARMOR_MATERIAL.orcish as u16, "Orcish"),
            (ARMOR_MATERIAL.daedric as u16, "Daedric"),
        ],
        _ => vec![(0, "None")],
    }
}

/// The three rarity bands of an affix kind. Each generated struct has the same three fields.
fn bands(kind: &str) -> Option<[&'static [f64]; 3]> {
    macro_rules! bands {
        ($row:expr) => {
            Some([$row.magic, $row.rare, $row.legendary])
        };
    }
    match kind {
        "damage" => bands!(AFFIX_RANGES.damage),
        "armor" => bands!(AFFIX_RANGES.armor),
        "weight" => bands!(AFFIX_RANGES.weight),
        "stat" => bands!(AFFIX_RANGES.stat),
        "resist" => bands!(AFFIX_RANGES.resist),
        "skill" => bands!(AFFIX_RANGES.skill),
        "elemental" => bands!(AFFIX_RANGES.elemental),
        "leech" => bands!(AFFIX_RANGES.leech),
        "thorns" => bands!(AFFIX_RANGES.thorns),
        "focus" => bands!(AFFIX_RANGES.focus),
        "slayer" => bands!(AFFIX_RANGES.slayer),
        "standing" => bands!(AFFIX_RANGES.standing),
        "warmth" => bands!(AFFIX_RANGES.warmth),
        "dry" => bands!(AFFIX_RANGES.dry),
        "castSpeed" => bands!(AFFIX_RANGES.cast_speed),
        "potency" => bands!(AFFIX_RANGES.potency),
        "wellspring" => bands!(AFFIX_RANGES.wellspring),
        "technique" => bands!(AFFIX_RANGES.technique),
        _ => None,
    }
}

fn rarity_band(kind: &str, rarity: Rarity) -> Option<(f64, f64)> {
    let bands = bands(kind)?;
    let band = match rarity {
        Rarity::Common => return None,
        Rarity::Magic => bands[0],
        Rarity::Rare => bands[1],
        Rarity::Legendary => bands[2],
    };
    band.first().copied().zip(band.get(1).copied())
}

fn kind_groups(kind: &str) -> &'static [&'static str] {
    match kind {
        "damage" => AFFIX_KINDS.damage.groups,
        "armor" => AFFIX_KINDS.armor.groups,
        "weight" => AFFIX_KINDS.weight.groups,
        "stat" => AFFIX_KINDS.stat.groups,
        "resist" => AFFIX_KINDS.resist.groups,
        "skill" => AFFIX_KINDS.skill.groups,
        "elemental" => AFFIX_KINDS.elemental.groups,
        "leech" => AFFIX_KINDS.leech.groups,
        "thorns" => AFFIX_KINDS.thorns.groups,
        "focus" => AFFIX_KINDS.focus.groups,
        "slayer" => AFFIX_KINDS.slayer.groups,
        "standing" => AFFIX_KINDS.standing.groups,
        "warmth" => AFFIX_KINDS.warmth.groups,
        "dry" => AFFIX_KINDS.dry.groups,
        "castSpeed" => AFFIX_KINDS.cast_speed.groups,
        "potency" => AFFIX_KINDS.potency.groups,
        "wellspring" => AFFIX_KINDS.wellspring.groups,
        "technique" => AFFIX_KINDS.technique.groups,
        _ => &[],
    }
}

fn kind_slot(kind: &str) -> Option<&'static str> {
    match kind {
        "damage" => Some(AFFIX_KINDS.damage.slot),
        "armor" => Some(AFFIX_KINDS.armor.slot),
        "weight" => Some(AFFIX_KINDS.weight.slot),
        "stat" => Some(AFFIX_KINDS.stat.slot),
        "resist" => Some(AFFIX_KINDS.resist.slot),
        "skill" => Some(AFFIX_KINDS.skill.slot),
        "elemental" => Some(AFFIX_KINDS.elemental.slot),
        "leech" => Some(AFFIX_KINDS.leech.slot),
        "thorns" => Some(AFFIX_KINDS.thorns.slot),
        "focus" => Some(AFFIX_KINDS.focus.slot),
        "slayer" => Some(AFFIX_KINDS.slayer.slot),
        "standing" => Some(AFFIX_KINDS.standing.slot),
        "warmth" => Some(AFFIX_KINDS.warmth.slot),
        "dry" => Some(AFFIX_KINDS.dry.slot),
        "castSpeed" => Some(AFFIX_KINDS.cast_speed.slot),
        "potency" => Some(AFFIX_KINDS.potency.slot),
        "wellspring" => Some(AFFIX_KINDS.wellspring.slot),
        // A technique line has no prefix/suffix slot.
        "technique" => None,
        _ => None,
    }
}

/// The affix kinds `group` can roll at `rarity`, with their params and bands.
pub fn affixes(group: &str, rarity: Rarity) -> Vec<AffixEntry> {
    AFFIX_KIND_NAMES
        .iter()
        .filter_map(|kind| {
            if !kind_groups(kind).contains(&group) {
                return None;
            }
            let band = rarity_band(kind, rarity)?;
            let params = if let Some((_, names)) = AFFIX_PARAM_STR.iter().find(|(k, _)| k == kind) {
                AffixParams::Name(names)
            } else if let Some((_, ids)) = AFFIX_PARAM_NUM.iter().find(|(k, _)| k == kind) {
                AffixParams::Id(ids)
            } else {
                AffixParams::None
            };
            Some(AffixEntry {
                kind,
                slot: kind_slot(kind),
                params,
                band,
            })
        })
        .collect()
}

/// The bare gem ids (`ruby`, ...), in table order.
pub fn gems() -> &'static [&'static str] {
    GEM_IDS
}

/// Every gem id the editor may socket, grade-prefixed ones included.
pub fn all_gems() -> &'static [&'static str] {
    ALL_GEM_IDS
}

/// The grades a gem comes in.
pub fn gem_grades() -> &'static [&'static str] {
    GEM_GRADES
}

/// The grades a socketed line's value table holds.
pub fn gem_row_grades() -> &'static [&'static str] {
    GEM_ROW_GRADES
}

/// The gem line `gem` lays on a weapon (`target` = `"weapon"`) or other gear.
pub fn gem_line(gem: &str, weapon: bool) -> Option<GemLine> {
    let target = if weapon { "weapon" } else { "other" };
    crate::generated::loot_rarity::GEM_LINE_ROWS
        .iter()
        .find(|(g, t, _, _, _)| *g == gem && *t == target)
        .map(|(gem, target, kind, param, values)| GemLine {
            gem,
            target,
            kind,
            param: *param,
            values,
        })
}

/// The Legendary records that fit `template`, in the registry's order.
pub fn legendaries_for(template: u16) -> Vec<LegendaryEntry> {
    let group = crate::forge_gear::item_group(f64::from(template)).unwrap_or("");
    crate::gear_profile::legendaries_for(
        &Value::Num(f64::from(template)),
        &Value::Str(group.to_owned()),
    )
    .into_iter()
    .map(|record| LegendaryEntry {
        id: record.get("id").as_str().unwrap_or(""),
        name: record.get("name").as_str().unwrap_or(""),
    })
    .collect()
}

/// Every enchantment price row, with its type's name and the param's label.
pub fn enchantments() -> Vec<EnchantmentEntry> {
    ENCHANTMENT_PRICE_ROWS
        .iter()
        .map(|(kind, param, cost)| EnchantmentEntry {
            kind: enchantment_kind_name(*kind),
            kind_id: *kind as i16,
            param: *param as i16,
            name: enchantment_param_label(*kind, *param),
            cost: *cost,
        })
        .collect()
}

fn enchantment_kind_name(id: f64) -> &'static str {
    crate::generated::enchant_data::ENCHANTMENT_TYPE_ID
        .iter()
        .find(|(_, v)| *v == id)
        .map(|(k, _)| *k)
        .unwrap_or("None")
}

fn enchantment_param_label(kind: f64, param: f64) -> String {
    ENCHANTMENT_PARAM_NAMES
        .iter()
        .find(|(t, p, _)| *t == kind && *p == param)
        .map(|(_, _, name)| (*name).to_owned())
        .unwrap_or_else(|| crate::value::number_to_string(param))
}

/// The imprints a template accepts, in the registry's order.
pub fn imprints_for(template: u16) -> Vec<ImprintEntry> {
    let records = crate::imprints::imprints_for(&Value::Num(f64::from(template)));
    let out = records
        .items()
        .iter()
        .map(|record| ImprintEntry {
            id: record.get("id").as_str().unwrap_or("").to_owned(),
            name: record.get("name").as_str().unwrap_or("").to_owned(),
        })
        .collect();
    out
}

/// The Firmament stars, with canvas positions.
pub fn firmament_nodes() -> Vec<NodeEntry> {
    FIRM_NODES
        .iter()
        .map(|(_, node)| NodeEntry {
            key: node.key,
            name: node.name,
            kind: node.kind,
            ring: node.ring,
            sector: node.sector,
            x: node.x,
            y: node.y,
        })
        .collect()
}

/// The Firmament's edges, as `(a, b)` pairs.
pub fn firmament_edges() -> Vec<(&'static str, &'static str)> {
    FIRM_EDGES.iter().map(|edge| (edge.a, edge.b)).collect()
}

/// The birthsigns.
pub fn signs() -> Vec<NamedEntry> {
    SIGNS
        .iter()
        .map(|sign| NamedEntry {
            id: sign.id,
            name: sign.name,
        })
        .collect()
}

/// The birthsign start keys.
pub fn start_keys() -> &'static [&'static str] {
    START_KEYS
}

/// The Firmament presets (`longblade`, ...).
pub fn presets() -> Vec<PresetEntry> {
    crate::firmament::build_ids()
        .into_iter()
        .filter_map(|id| {
            let id = id.as_str().map(str::to_owned)?;
            let name = crate::firmament::build_by_id(&Value::Str(id.clone()))
                .and_then(|b| b.get("name").as_str().map(str::to_owned))
                .unwrap_or_else(|| id.clone());
            Some(PresetEntry { id, name })
        })
        .collect()
}

/// The eight races.
pub fn races() -> Vec<RaceEntry> {
    RACE_NAMES
        .iter()
        .map(|(id, name)| RaceEntry {
            id: crate::build::RaceId(*id as u8),
            name,
        })
        .collect()
}

/// The fifteen martial paths.
pub fn martial_paths() -> Vec<KeyedEntry> {
    macro_rules! paths {
        ($($field:ident => $name:literal),* $(,)?) => {
            vec![$(KeyedEntry { id: $name, name: MARTIAL_PATHS.$field.name }),*]
        };
    }
    paths! {
        blademaster => "blademaster",
        warblade => "warblade",
        vanguard => "vanguard",
        ranger => "ranger",
        bladedancer => "bladedancer",
        bloodletter => "bloodletter",
        cutthroat => "cutthroat",
        assassin => "assassin",
        shadowdancer => "shadowdancer",
        juggernaut => "juggernaut",
        woodsman => "woodsman",
        berserker => "berserker",
        crusader => "crusader",
        brawler => "brawler",
        windrunner => "windrunner",
    }
}

/// The 35 skills, in id order.
pub fn skills() -> Vec<SkillEntry> {
    SKILL_NAMES
        .iter()
        .enumerate()
        .map(|(id, name)| SkillEntry { id: id as u8, name })
        .collect()
}

/// The boss traits, with their descriptions.
pub fn traits() -> Vec<KeyedEntry> {
    BOSS_TRAITS
        .iter()
        .map(|name| KeyedEntry { id: name, name })
        .collect()
}

/// The boss trait's description.
pub fn trait_text(name: &str) -> Option<&'static str> {
    match name {
        "warded" => Some(BOSS_TRAIT_TEXT.warded),
        "flameproof" => Some(BOSS_TRAIT_TEXT.flameproof),
        "frostproof" => Some(BOSS_TRAIT_TEXT.frostproof),
        "venomproof" => Some(BOSS_TRAIT_TEXT.venomproof),
        "stormproof" => Some(BOSS_TRAIT_TEXT.stormproof),
        "spellproof" => Some(BOSS_TRAIT_TEXT.spellproof),
        "bladeturning" => Some(BOSS_TRAIT_TEXT.bladeturning),
        "stoneskin" => Some(BOSS_TRAIT_TEXT.stoneskin),
        "curbing" => Some(BOSS_TRAIT_TEXT.curbing),
        "wrathful" => Some(BOSS_TRAIT_TEXT.wrathful),
        "thorned" => Some(BOSS_TRAIT_TEXT.thorned),
        _ => None,
    }
}

/// Every target kind the scenario can name.
pub fn targets() -> Targets {
    Targets {
        reference: vec![
            TargetEntry {
                id: "soft",
                name: "Soft reference foe",
            },
            TargetEntry {
                id: "tough",
                name: "Tough reference foe",
            },
            TargetEntry {
                id: "armoured",
                name: "Armoured reference foe",
            },
            TargetEntry {
                id: "human",
                name: "Human reference foe",
            },
        ],
        // A relay boss is a CLI `--boss` preset; no `TargetSpec` carries one, so the catalogue does not offer it.
        // A bare boss is built from its own fields (`TargetSpec::Boss`).
        gate: TargetEntry {
            id: "gate",
            name: "The Gate",
        },
        encounters: crate::encounters::ENCOUNTERS
            .iter()
            .map(|e| TargetEntry {
                id: e.id,
                name: e.name,
            })
            .collect(),
    }
}

/// The shipped game builds (`--game-build`).
pub fn game_builds() -> Vec<KeyedEntry> {
    crate::model_blow::GAME_BUILDS
        .iter()
        .map(|id| KeyedEntry { id, name: id })
        .collect()
}

/// The 27 equip slots, in table order (the `None` slot is the table's sentinel, not offered).
pub fn slots() -> Vec<SlotEntry> {
    EQUIP_SLOT_NAMES
        .iter()
        .filter(|(name, _)| *name != "None")
        .map(|(name, id)| SlotEntry {
            slot: crate::build::Slot(*id as u8),
            name,
        })
        .collect()
}

/// The careers a hand-made build offers: the theory record only (there is no player-class catalogue in the
/// repository; see the design's Q1). A build's "Custom" editor edits [`crate::build::CareerField`]s directly.
pub fn careers() -> Vec<CareerRecord> {
    vec![CareerRecord::theory()]
}

/// Convenience for a test or a caller that wants a whole item at the catalogue's defaults.
pub fn default_item(template: u16) -> ItemSpec {
    ItemSpec::minted(template, 0, Rarity::Common, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for w in weapons() {
            assert!(seen.insert(w.template), "template {} repeats", w.template);
        }
        let mut gems = std::collections::BTreeSet::new();
        for g in all_gems() {
            assert!(gems.insert(*g), "gem {g} repeats");
        }
        let mut skills = std::collections::BTreeSet::new();
        for s in self::skills() {
            assert!(skills.insert(s.id));
        }
    }

    #[test]
    fn names_are_never_empty() {
        for w in weapons() {
            assert!(!w.name.is_empty(), "template {} has no name", w.template);
        }
        for path in martial_paths() {
            assert!(!path.name.is_empty() && !path.id.is_empty());
        }
        for race in races() {
            assert!(!race.name.is_empty());
        }
        for node in firmament_nodes() {
            assert!(!node.name.is_empty() && !node.key.is_empty());
        }
    }

    #[test]
    fn every_catalogue_weapon_validates() {
        for weapon in weapons() {
            let item = default_item(weapon.template);
            assert!(
                item.mint().is_ok(),
                "template {} ({}) does not mint: {:?}",
                weapon.template,
                weapon.name,
                item.mint()
            );
        }
    }

    #[test]
    fn every_slot_has_its_templates() {
        for slot in 0u8..=26 {
            // No panic on any slot, even the unknowns.
            let _ = items_for(crate::build::Slot(slot));
        }
        assert!(!items_for(crate::build::Slot::right_hand()).is_empty());
    }

    #[test]
    fn materials_follow_the_group_ladder() {
        assert_eq!(materials("Weapons").len(), 10);
        assert!(materials("Armor").len() >= 10);
        assert_eq!(materials("Jewellery"), vec![(0, "None")]);
    }

    #[test]
    fn common_carries_no_affixes() {
        assert!(affixes("Weapons", Rarity::Common).is_empty());
        assert!(!affixes("Weapons", Rarity::Rare).is_empty());
    }

    #[test]
    fn the_targets_and_slots_are_named() {
        let targets = targets();
        assert_eq!(targets.reference.len(), 4);
        assert_eq!(targets.encounters.len(), 3);
        assert_eq!(slots().len(), 27);
        // The slots carry their typed value, not just a name.
        let right = slots().into_iter().find(|s| s.name == "RightHand").unwrap();
        assert_eq!(right.slot, crate::build::Slot::right_hand());
        assert_eq!(game_builds().len(), 2);
    }

    #[test]
    fn the_left_hand_offers_the_shields() {
        let left = items_for(crate::build::Slot::left_hand());
        for template in [109u16, 110, 111, 112] {
            assert!(
                left.iter().any(|entry| entry.template == template),
                "shield {template} is not offered in the off hand"
            );
        }
        // A shield is never offered in the main hand.
        let right = items_for(crate::build::Slot::right_hand());
        assert!(!right.iter().any(|entry| entry.template == 109));
    }

    #[test]
    fn every_items_for_entry_mints() {
        for slot in (0u8..=26).map(crate::build::Slot) {
            for entry in items_for(slot) {
                let item = default_item(entry.template);
                assert!(
                    item.mint().is_ok(),
                    "slot {slot:?} offers template {} ({}) that does not mint",
                    entry.template,
                    entry.name
                );
            }
        }
    }

    /// Review finding 7: every catalogue entry the editor offers validates when worn in its slot.
    #[test]
    fn every_items_for_entry_validates() {
        use crate::build::{Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity, Severity};
        use crate::scenario::{Hands, ScenarioSpec};
        for slot in (0u8..=26).map(crate::build::Slot) {
            for entry in items_for(slot) {
                let mut gear = Gear::empty();
                gear.slots.insert(
                    slot,
                    ItemSpec::minted(entry.template, 0, Rarity::Common, vec![]),
                );
                let mut scenario = ScenarioSpec::theory();
                // A left-hand piece is priced as the off hand; an empty main hand keeps the hand law happy.
                scenario.hands = if slot == crate::build::Slot::left_hand() {
                    Hands::Dual
                } else {
                    Hands::Main
                };
                let build = Build {
                    name: "catalogue".to_owned(),
                    notes: String::new(),
                    character: CharacterSpec::theory(),
                    gear,
                    firmament: FirmamentSpec::none(),
                    scenario,
                    stash: vec![],
                };
                let errors: Vec<_> = crate::build::validate(&build)
                    .into_iter()
                    .filter(|i| i.severity == Severity::Error)
                    .collect();
                assert!(
                    errors.is_empty(),
                    "slot {slot:?} offers template {} ({}) that does not validate: {errors:?}",
                    entry.template,
                    entry.name
                );
            }
        }
    }

    #[test]
    fn the_typed_catalogues_name_their_ids() {
        for race in races() {
            assert!((1..=8).contains(&race.id.0), "{race:?}");
            assert!(!race.name.is_empty());
        }
        for skill in skills() {
            assert!(skill.id < 35);
            assert!(!skill.name.is_empty());
        }
        // Enchantments carry the typed `i16` pair an `Enchantment` holds.
        for entry in enchantments() {
            let _ = crate::build::Enchantment {
                kind: entry.kind_id,
                param: entry.param,
            };
        }
    }

    #[test]
    fn the_trait_text_matches_the_table() {
        for trait_name in traits() {
            assert!(
                trait_text(trait_name.id).is_some(),
                "{} has no text",
                trait_name.id
            );
        }
    }

    #[test]
    fn the_career_catalogue_is_the_hand_made_default() {
        let careers = careers();
        assert_eq!(careers.len(), 1);
        assert_eq!(careers[0].name, "Longblade");
    }
}
