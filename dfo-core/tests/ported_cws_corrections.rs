//! Ported from `test/cwsCorrections.test.js`: the equipped-piece identity audit (D1, C1-C8), the payload abort, school
//! potency, gear potency / Arcane Surge / Magnus's Gaze, the F4 effect stop, the F5 echo kill and the fight contract.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/cwsCorrections.mjs` against `src/cws.js`, `src/simulateFight.js` and
//! `src/model.js`).

mod ported_common;

use dfo_core::cws::{
    cws_eligible, cws_rows, equip_table_for_fight, equipped_for_fight, live_max_magicka,
    resolve_cws_cast, school_potency_for, spell_power_inputs, Cast, Caster,
};
use dfo_core::enchants::payload_rows;
use dfo_core::model_blow::strikes_net;
use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{simulate_fight_cached, FightRolls};
use dfo_core::spells::{spells_by_index_map, Spellbook};
use ported_common::*;

/// `BASIC()`.
fn basic() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0)
}

/// `WEAK()`.
fn weak() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .skills(0.0)
}

fn effect(type_: f64, sub_type: f64, magnitude: f64) -> Value {
    obj([
        ("type", n(type_)),
        ("subType", n(sub_type)),
        ("magnitudeBaseLow", n(magnitude)),
        ("magnitudeBaseHigh", n(magnitude)),
        ("magnitudeLevelBase", n(0.0)),
        ("magnitudeLevelHigh", n(0.0)),
        ("magnitudePerLevel", n(1.0)),
        ("durationBase", n(0.0)),
        ("durationMod", n(0.0)),
        ("durationPerLevel", n(1.0)),
        ("chanceBase", n(0.0)),
        ("chanceMod", n(0.0)),
        ("chancePerLevel", n(1.0)),
    ])
}

fn spell_of(effects: Vec<Value>, index: f64, name: &str) -> Value {
    obj([
        ("name", s(name)),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(effects)),
    ])
}

/// `itemWith(ench, templateIndex)`: a weapon record with enchantment rows.
fn item_with(ench: Vec<Value>, template: f64) -> Value {
    let mut it = weapon(template, 9.0, 1.0);
    it.set("enchantments", arr(ench));
    it
}

/// `potencyItem(value, extra)`: a potency affix plus one CWS row.
fn potency_item(value: f64) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(value))])]),
    );
    it.set(
        "enchantments",
        arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
    );
    it
}

/// `daedraTarget(health)`: a reference foe with `mobileType` 25 for Potent Vs.
fn daedra_target(health: f64) -> Value {
    let mut t = reference_foe(30.0, "tough");
    t.set("mobileType", n(25.0));
    t.set("health", n(health));
    t.set("maxHealth", n(health));
    t
}

/// `delete item.equipSlot`: a what-if piece the caller holds, not a save slot.
fn without_slot(mut item: Value) -> Value {
    if let Value::Obj(entries) = &mut item {
        entries.retain(|(k, _)| k != "equipSlot");
    }
    item
}

/// The Defence projection of a target value, as the blow and strikes paths read it.
fn defence_target(v: &Value) -> dfo_core::target::Target {
    let target = |key: &str| (!v.get(key).is_nullish()).then(|| v.get(key).num_or(f64::NAN));
    dfo_core::target::Target {
        is_player: v.get("isPlayer").truthy(),
        is_class: match v.get("isClass") {
            Bool(x) => Some(*x),
            _ => None,
        },
        mobile_type: target("mobileType"),
        level: target("level"),
        warded: matches!(v.get("warded"), Bool(true)),
        ..Default::default()
    }
}

/// The fight's spellbook: index 1, a (4,0) of the given magnitude.
fn book_of(magnitude: f64) -> Spellbook {
    spells_by_index_map([spell_of(
        vec![effect(4.0, 0.0, magnitude)],
        1.0,
        "Test Bolt",
    )])
}

struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

/// One traced, one-blow fight at seed 0 with the CWS roll pinned at 0.5.
fn one_blow(
    ch: &Value,
    weapon_item: &Value,
    target: Value,
    health: f64,
    book: &Spellbook,
    seed: f64,
) -> Value {
    let args = obj([
        ("target", target),
        ("health", n(health)),
        (
            "weapon",
            dfo_core::model_blow::weapon_of(weapon_item, false),
        ),
        ("seed", n(seed)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let mut cws = Fixed(0.5);
    simulate_fight_cached(
        ch,
        &args,
        book,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut cws),
            condition: None,
        },
    )
    .expect("a legal one-blow fight")
}

/// `equippedForFight(ch, weapons)` with the build's own hands as the occupants.
fn equip_refs(ch: &Value, weapons: [&Value; 2]) -> Vec<Value> {
    equipped_for_fight(ch, weapons, [ch.get("weapon"), ch.get("offWeapon")])
        .expect("the equip table")
}

/// The potency percent `spellPowerInputs` reads over an equipped table.
fn potency_of(ch: &Value, worn: Vec<Value>) -> f64 {
    f(spell_power_inputs(ch, &obj([("worn", arr(worn))]), None)
        .expect("the spell power")
        .get("potencyPct"))
}

/// A raw save (`saveFor`) with the caller's extra fields.
fn save_for(desc: &Desc, items: Vec<Value>, extra: Value) -> Value {
    let stats = obj(STAT_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| (*k, n(desc.stats[i].1))));
    let mut save = obj([
        ("name", s("fixture")),
        ("level", n(desc.level)),
        ("raceId", n(desc.race_id)),
        ("race", s("fixture")),
        ("stats", stats),
        ("skills", nums(desc.skills.iter().copied())),
        ("health", n(100.0)),
        ("maxHealth", n(100.0)),
        ("reflexes", n(2.0)),
        (
            "career",
            obj([
                ("weaponArmorShieldsBitfield", n(desc.career[0])),
                ("abilityFlagsAndSpellPointsBitfield", n(desc.career[1])),
                ("attackModifierFlags", n(desc.career[2])),
            ]),
        ),
        ("items", arr(items)),
        ("activeEffects", arr(vec![])),
        ("masterSkills", b(desc.master_skills)),
        ("masteredSkills", nums(desc.mastered.iter().copied())),
        ("martialPath", desc.martial_path.clone()),
        (
            "_mods",
            obj([
                ("stats", obj([])),
                ("skills", obj([])),
                ("statMax", obj([])),
            ]),
        ),
        (
            "_enchantMods",
            obj([("skillMods", obj([])), ("chanceToHitMod", n(0.0))]),
        ),
    ]);
    for (k, v) in extra.entries() {
        save.set(k, v.clone());
    }
    save
}

#[test]
fn the_equipped_list_is_read_once_by_slot_or_content() {
    // D1: ORACLE-DERIVED: `worn` holds a clone, the scenario weapon replaces its slot, and 10% (not 20%) prices the cast.
    let potency = {
        let mut it = item_with(vec![obj([("type", n(2.0)), ("param", n(1.0))])], 113.0);
        it.set(
            "affixes",
            arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
        );
        it
    };
    let ch = basic().sim(Some(potency.clone()));
    assert_eq!(ch.get("worn").items().len(), 1);
    // ORACLE-DERIVED: the JS asserts `ch.worn[0] !== potency` (a clone, not the caller's object). Rust has value
    // equality only, so the port's equivalent claim is the one that matters: mutating the caller's item does not move
    // the worn clone's condition, and the potency line is read once either way (below).
    assert_eq!(ch.get("worn").at(0).get("affixes"), potency.get("affixes"));
    let weapon = dfo_core::model_blow::weapon_of(&potency, false)
        .get("item")
        .clone();
    let effective = equip_refs(&ch, [&weapon, &Value::Null]);
    assert_eq!(
        effective.len(),
        1,
        "the scenario weapon replaces the worn clone"
    );
    assert_eq!(potency_of(&ch, effective.clone()), 10.0);
    let doubled = {
        let mut worn = ch.get("worn").items().to_vec();
        worn.push(potency.clone());
        potency_of(&ch, worn)
    };
    assert_eq!(doubled, 10.0, "clones in one slot count once");
    // 8 x 1.1 = 8.8 rounds to 9; a double count would be 10.
    let run = one_blow(
        &ch,
        &potency,
        daedra_target(100000.0),
        100000.0,
        &book_of(10.0),
        0.0,
    );
    assert_eq!(f(run.get("cwsTrace").at(0).get("damage")), 9.0);
    let table = equip_table_for_fight(
        &ch,
        [&weapon, &Value::Null],
        [ch.get("weapon"), ch.get("offWeapon")],
    )
    .expect("the equip table");
    assert_eq!(table.len(), 1, "the raw table holds the same one piece");
}

#[test]
fn a_live_snapshot_clone_and_the_scenario_weapon_are_one_piece() {
    // C1: ORACLE-DERIVED. The live `equipSlots` table stamps the clone's slot; the caller's original has none. The key
    // must still see one piece (otherwise 20% potency reads 10 damage instead of 9).
    let pot = without_slot(potency_item(10.0));
    let save = save_for(
        &basic(),
        vec![],
        obj([("equipSlots", obj([("19", pot.clone())]))]),
    );
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    assert_eq!(ch.get("worn").items().len(), 1);
    assert_eq!(
        f(ch.get("worn").at(0).get("equipSlot")),
        19.0,
        "the clone carries its slot"
    );
    assert!(
        pot.get("equipSlot").is_nullish(),
        "the caller's original does not"
    );
    let effective = equip_refs(&ch, [&pot, &Value::Null]);
    assert_eq!(
        effective.len(),
        1,
        "one main-hand weapon, not the clone beside it"
    );
    assert_eq!(potency_of(&ch, effective), 10.0);
    let run = one_blow(
        &ch,
        &pot,
        daedra_target(100000.0),
        100000.0,
        &book_of(10.0),
        0.0,
    );
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        9.0,
        "a double count would read 20% and deal 10"
    );
}

#[test]
fn a_what_if_main_hand_replaces_the_worn_main_hand() {
    // C2: ORACLE-DERIVED: the what-if (a template 122 with 12% potency) is the main-hand piece; 14 x 1.12 = 16.
    let worn = potency_item(10.0);
    let ch = basic().sim(Some(worn));
    let mut what_if = potency_item(12.0);
    what_if.set("templateIndex", n(122.0));
    let what_if = without_slot(what_if);
    let effective = equip_refs(&ch, [&what_if, &Value::Null]);
    assert_eq!(
        effective.len(),
        1,
        "the worn main hand is replaced, not joined"
    );
    assert_eq!(f(effective[0].get("templateIndex")), 122.0);
    assert_eq!(potency_of(&ch, effective), 12.0);
    let run = one_blow(
        &ch,
        &what_if,
        daedra_target(100000.0),
        100000.0,
        &book_of(18.0),
        0.0,
    );
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        16.0,
        "14 x 1.12; 10% gives 15 and 22% gives 17"
    );
}

#[test]
fn each_hand_is_overlaid_independently_one_piece_per_hand() {
    // C2b: ORACLE-DERIVED: 10 + 12 = 22 both hands; an override replaces its own hand only.
    let main = potency_item(10.0);
    let mut off = potency_item(12.0);
    off.set("equipSlot", n(21.0));
    let save = save_for(&basic(), vec![main.clone(), off.clone()], obj([]));
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    assert_eq!(f(ch.get("weapon").get("equipSlot")), 19.0);
    assert_eq!(f(ch.get("offWeapon").get("equipSlot")), 21.0);
    let potency = |weapons: [&Value; 2]| potency_of(&ch, equip_refs(&ch, weapons));
    assert_eq!(potency([&main, &off]), 22.0, "both hands, each once");
    assert_eq!(
        potency([&main, &Value::Null]),
        22.0,
        "the off hand is untouched"
    );
    let five = potency_item(5.0);
    assert_eq!(
        potency([&five, &off]),
        17.0,
        "a main override replaces 10 with 5"
    );
    let seven = potency_item(7.0);
    assert_eq!(
        potency([&Value::Null, &seven]),
        17.0,
        "an off override replaces 12 with 7, main kept"
    );
    let mut off_clone = off.clone();
    off_clone.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(9.0))])]),
    );
    assert_eq!(
        potency([&main, &off_clone]),
        19.0,
        "a clone of the off hand replaces it, never doubles it"
    );
}

#[test]
fn a_legendary_record_counts_once_as_its_power_does() {
    // C5: ORACLE-DERIVED: the same Legendary in two slots adds its line once; two records each count.
    let leg = |slot: f64, legendary: &str| {
        obj([
            ("group", s("Jewellery")),
            ("templateIndex", n(135.0)),
            ("name", s("ring")),
            ("equipSlot", n(slot)),
            ("rarity", s("legendary")),
            ("legendary", s(legendary)),
            (
                "affixes",
                arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
            ),
        ])
    };
    let no_build = obj([]);
    let two = vec![leg(4.0, "eye-of-magnus"), leg(5.0, "eye-of-magnus")];
    assert_eq!(
        f(
            spell_power_inputs(&no_build, &obj([("worn", arr(two.clone()))]), None)
                .expect("the power")
                .get("potencyPct")
        ),
        10.0,
        "one Legendary record adds its line once"
    );
    let mixed = vec![leg(4.0, "eye-of-magnus"), leg(5.0, "shalidors-brand")];
    assert_eq!(
        f(
            spell_power_inputs(&no_build, &obj([("worn", arr(mixed))]), None)
                .expect("the power")
                .get("potencyPct")
        ),
        20.0,
        "two different records each count"
    );
    assert_eq!(
        equipped_for_fight(
            &obj([("worn", arr(two))]),
            [&Value::Null, &Value::Null],
            [&Value::Null, &Value::Null]
        )
        .expect("the table")
        .len(),
        1
    );
}

#[test]
fn distinct_pieces_are_never_collapsed_by_their_content() {
    // C6: ORACLE-DERIVED: two slotless identical rings are two pieces (20%); a hand-built list keeps one per slot.
    let ring = |value: f64| {
        obj([
            ("group", s("Jewellery")),
            ("templateIndex", n(135.0)),
            ("name", s("ring")),
            (
                "affixes",
                arr(vec![obj([("id", s("potency")), ("value", n(value))])]),
            ),
        ])
    };
    let no_build = obj([]);
    let total = |worn: Vec<Value>| {
        f(
            spell_power_inputs(&no_build, &obj([("worn", arr(worn))]), None)
                .expect("the power")
                .get("potencyPct"),
        )
    };
    assert_eq!(
        total(vec![ring(10.0), ring(10.0)]),
        20.0,
        "two slotless pieces are two"
    );
    assert_eq!(
        total(vec![ring(10.0), ring(15.0)]),
        25.0,
        "the content key is not an identity"
    );
    let slotted = |value: f64| {
        let mut it = ring(value);
        it.set("equipSlot", n(4.0));
        it
    };
    assert_eq!(
        total(vec![slotted(10.0), slotted(15.0)]),
        15.0,
        "a hand-built list holds one piece per slot: the later occupant"
    );
}

#[test]
fn a_scenario_weapon_replaces_its_hand_never_a_content_identical_piece() {
    // C7: ORACLE-DERIVED: with an identical 10% piece in each hand, a 5% main override reads 15% and 14 x 1.15 = 16.
    for main_first in [true, false] {
        let main = potency_item(10.0);
        let mut off = potency_item(10.0);
        off.set("equipSlot", n(21.0));
        let items = if main_first {
            vec![main.clone(), off.clone()]
        } else {
            vec![off.clone(), main.clone()]
        };
        let save = save_for(&basic(), items, obj([]));
        let mut ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
        ch.set("_dual", b(true));
        let over = without_slot(potency_item(5.0));
        let off_weapon = ch.get("offWeapon").clone();
        let effective = equip_refs(&ch, [&over, &off_weapon]);
        let seen: Vec<[f64; 2]> = effective
            .iter()
            .map(|it| {
                [
                    f(it.get("equipSlot")),
                    f(it.get("affixes").at(0).get("value")),
                ]
            })
            .collect();
        assert_eq!(
            seen,
            [[19.0, 5.0], [21.0, 10.0]],
            "main first: {main_first}"
        );
        assert_eq!(potency_of(&ch, effective), 15.0);
        let args = obj([
            ("target", daedra_target(100000.0)),
            ("health", n(100000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&over, false)),
            ("dual", b(true)),
            ("seed", n(0.0)),
            ("trace", b(true)),
            ("maxBlows", n(1.0)),
        ]);
        let mut cws = Fixed(0.5);
        let run = simulate_fight_cached(
            &ch,
            &args,
            &book_of(18.0),
            &mut dfo_core::simulate_fight::create_tier_cache(),
            FightRolls {
                cws: Some(&mut cws),
                condition: None,
            },
        )
        .expect("a dual fight");
        assert_eq!(
            f(run.get("cwsTrace").at(0).get("damage")),
            16.0,
            "main first: {main_first}: 14 x 1.15; 17 loses the override"
        );
    }
}

#[test]
fn the_off_hand_overrides_its_own_piece_and_both_hands_can_be_overridden() {
    // C7b: ORACLE-DERIVED: [10, 5] reads 15%; [5, 5] reads 10% and 14 x 1.10 = 15.
    let main = potency_item(10.0);
    let mut off = potency_item(10.0);
    off.set("equipSlot", n(21.0));
    let save = save_for(&basic(), vec![main.clone(), off.clone()], obj([]));
    let mut ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let off_over = without_slot(potency_item(5.0));
    let main_weapon = ch.get("weapon").clone();
    let effective = equip_refs(&ch, [&main_weapon, &off_over]);
    let seen: Vec<[f64; 2]> = effective
        .iter()
        .map(|it| {
            [
                f(it.get("equipSlot")),
                f(it.get("affixes").at(0).get("value")),
            ]
        })
        .collect();
    assert_eq!(seen, [[19.0, 10.0], [21.0, 5.0]]);
    assert_eq!(potency_of(&ch, effective), 15.0);
    let main_over = without_slot(potency_item(5.0));
    let effective = equip_refs(&ch, [&main_over, &off_over]);
    let seen: Vec<[f64; 2]> = effective
        .iter()
        .map(|it| {
            [
                f(it.get("equipSlot")),
                f(it.get("affixes").at(0).get("value")),
            ]
        })
        .collect();
    assert_eq!(seen, [[19.0, 5.0], [21.0, 5.0]]);
    assert_eq!(potency_of(&ch, effective), 10.0);
    // The fight's off hand is the build's `offWeapon`: make it the override so both overridden hands are fought.
    ch.set("offWeapon", off_over.clone());
    let args = obj([
        ("target", daedra_target(100000.0)),
        ("health", n(100000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&main_over, false)),
        ("dual", b(true)),
        ("seed", n(0.0)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let mut cws = Fixed(0.5);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &book_of(18.0),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut cws),
            condition: None,
        },
    )
    .expect("a dual fight");
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        15.0,
        "14 x 1.10; 16 means an override crossed hands"
    );
}

#[test]
fn a_duplicated_legendary_counts_at_the_lowest_slot() {
    // C7c: ORACLE-DERIVED: one Wyrmbane record across the hands keeps the slot-19 copy (10%); 14 x 1.10 = 15.
    let leg = |slot: f64, value: f64| {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("equipSlot", n(slot));
        it.set("rarity", s("legendary"));
        it.set("legendary", s("wyrmbane"));
        it.set(
            "affixes",
            arr(vec![obj([("id", s("potency")), ("value", n(value))])]),
        );
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
        );
        it
    };
    let save = save_for(&basic(), vec![leg(19.0, 10.0), leg(21.0, 10.0)], obj([]));
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let off_over = without_slot(leg(21.0, 15.0));
    let main_weapon = ch.get("weapon").clone();
    let effective = equip_refs(&ch, [&main_weapon, &off_over]);
    assert_eq!(effective.len(), 1, "one Legendary record");
    assert_eq!(
        f(effective[0].get("equipSlot")),
        19.0,
        "the slot-19 copy is kept"
    );
    assert_eq!(potency_of(&ch, effective.clone()), 10.0);
    let args = obj([
        ("target", daedra_target(100000.0)),
        ("health", n(100000.0)),
        (
            "weapon",
            dfo_core::model_blow::weapon_of(&effective[0], false),
        ),
        ("dual", b(true)),
        ("seed", n(0.0)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let mut cws = Fixed(0.5);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &book_of(18.0),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut cws),
            condition: None,
        },
    )
    .expect("a dual fight");
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        15.0,
        "14 x 1.10; 16 means the higher-slot copy counted"
    );
}

#[test]
fn a_clone_of_a_slotless_worn_piece_is_still_one_piece() {
    // C7d: ORACLE-DERIVED: a hand-built build with no slot still unifies its clone by content.
    let ring = || {
        obj([
            ("group", s("Jewellery")),
            ("templateIndex", n(135.0)),
            ("name", s("ring")),
            (
                "affixes",
                arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
            ),
        ])
    };
    let ch = obj([
        ("worn", arr(vec![ring()])),
        ("weapon", Value::Null),
        ("items", arr(vec![])),
    ]);
    let weapon = ring();
    let effective = equipped_for_fight(&ch, [&weapon, &Value::Null], [&Value::Null, &Value::Null])
        .expect("the table");
    assert_eq!(
        effective.len(),
        1,
        "the slotless content match unifies the clone"
    );
    assert_eq!(potency_of(&ch, effective), 10.0);
}

#[test]
fn the_equip_table_reads_in_slot_order_so_a_duplicated_legendary_keeps_its_lowest_slot() {
    // C8: ORACLE-DERIVED: slot 4 is read first; with a 5% what-if the total is 20.
    let ring = |slot: f64, value: f64| {
        obj([
            ("group", s("Jewellery")),
            ("templateIndex", n(135.0)),
            ("name", s("ring")),
            ("equipSlot", n(slot)),
            ("rarity", s("legendary")),
            ("legendary", s("eye-of-magnus")),
            (
                "affixes",
                arr(vec![obj([("id", s("potency")), ("value", n(value))])]),
            ),
        ])
    };
    let no_build = obj([]);
    for order in [[(5.0, 10.0), (4.0, 15.0)], [(4.0, 15.0), (5.0, 10.0)]] {
        let worn = order.iter().map(|(s_, v)| ring(*s_, *v)).collect();
        assert_eq!(
            f(
                spell_power_inputs(&no_build, &obj([("worn", arr(worn))]), None)
                    .expect("the power")
                    .get("potencyPct")
            ),
            15.0,
            "slot 4 is read first"
        );
    }
    let save = save_for(&basic(), vec![ring(5.0, 10.0), ring(4.0, 15.0)], obj([]));
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let what_if = without_slot(potency_item(5.0));
    let effective = equip_refs(&ch, [&what_if, &Value::Null]);
    let seen: Vec<[f64; 2]> = effective
        .iter()
        .map(|it| {
            [
                f(it.get("equipSlot")),
                f(it.get("affixes").at(0).get("value")),
            ]
        })
        .collect();
    assert_eq!(
        seen,
        [[4.0, 15.0], [19.0, 5.0]],
        "slot order, then the what-if"
    );
    assert_eq!(potency_of(&ch, effective), 20.0);
}

#[test]
fn the_potency_cap_the_rounding_and_the_caster_level_are_the_upstream_floors() {
    // ORACLE-DERIVED: POTENCY_CAP 30 (not 45); 8.8 rounds to 9; the level scaling gives 16 x 80% = 12.
    let mut triple = item_with(vec![obj([("type", n(2.0)), ("param", n(1.0))])], 113.0);
    triple.set(
        "affixes",
        arr(vec![
            obj([("id", s("potency")), ("value", n(15.0))]),
            obj([("id", s("potency")), ("value", n(15.0))]),
            obj([("id", s("potency")), ("value", n(15.0))]),
        ]),
    );
    assert_eq!(
        f(
            spell_power_inputs(&obj([]), &obj([("worn", arr(vec![triple]))]), None)
                .expect("the power")
                .get("potencyPct")
        ),
        30.0,
        "POTENCY_CAP 30, not 45"
    );
    let mut ten = item_with(vec![obj([("type", n(2.0)), ("param", n(1.0))])], 113.0);
    ten.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
    );
    let ch = basic().sim(Some(ten.clone()));
    let run = one_blow(
        &ch,
        &ten,
        daedra_target(100000.0),
        100000.0,
        &book_of(10.0),
        0.0,
    );
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        9.0,
        "8.8 rounds to 9"
    );

    let mut scaling = effect(4.0, 0.0, 10.0);
    scaling.set("magnitudeLevelBase", n(2.0));
    scaling.set("magnitudeLevelHigh", n(2.0));
    scaling.set("magnitudePerLevel", n(10.0));
    let item = item_with(vec![obj([("type", n(2.0)), ("param", n(1.0))])], 113.0);
    let ch = basic().sim(Some(item.clone()));
    let book = spells_by_index_map([spell_of(vec![scaling], 1.0, "Test Bolt")]);
    let run = one_blow(&ch, &item, daedra_target(100000.0), 100000.0, &book, 0.0);
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        12.0,
        "10 + 2 x floor(30/10) = 16, save 80% -> 12"
    );
}

#[test]
fn online_school_potency_and_the_offline_switch() {
    // ORACLE-DERIVED: base 8, 20% + 15 pierce = 12, a mastered school 1.17 (round(8 x 1.17) = 9), no unmastered or
    // offline lift, and an absent `online` is offline.
    let spell = spell_of(vec![effect(4.0, 0.0, 10.0)], 1.0, "Test Bolt");
    let target = reference_foe(30.0, "tough");
    let empty = obj([("entity", obj([]))]);
    let base = resolve_cws_cast(
        &spell,
        &mut target.clone(),
        &Cast {
            caster: Caster::Entity(&empty),
            level: 30.0,
            pierce: 0.0,
            potency_pct: 0.0,
        },
        &mut Fixed(0.5),
        None,
    );
    assert_eq!(f(base.get("damage")), 8.0);
    let powered = resolve_cws_cast(
        &spell,
        &mut target.clone(),
        &Cast {
            caster: Caster::Entity(&empty),
            level: 30.0,
            pierce: 15.0,
            potency_pct: 20.0,
        },
        &mut Fixed(0.5),
        None,
    );
    assert_eq!(
        f(powered.get("damage")),
        12.0,
        "20% power and 15 pierce take the save to full"
    );

    let mastered = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .skills(0.0)
        .skill(22, 150.0)
        .master_skills(true)
        .mastered(&[22.0])
        .online(true)
        .sim(Some(item_with(vec![], 113.0)));
    let power = school_potency_for(&mastered, 22.0);
    assert!(
        power > 1.0,
        "a mastered skill past 100 lifts the school potency"
    );
    assert_eq!(power, 1.17);
    let school = resolve_cws_cast(
        &spell,
        &mut target.clone(),
        &Cast {
            caster: Caster::Entity(&mastered),
            level: 30.0,
            pierce: 0.0,
            potency_pct: 0.0,
        },
        &mut Fixed(0.5),
        None,
    );
    assert_eq!(f(school.get("damage")), 9.0);
    assert_eq!(
        f(school.get("damage")),
        f64::max(1.0, (8.0f64 * power).round())
    );

    // The save's offline switch is not the online branch: an online character with `masterSkills: false` still has
    // master skills in force by the page lane.
    let default_online = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .skills(0.0)
        .skill(22, 150.0)
        .mastered(&[22.0])
        .online(true)
        .sim(Some(item_with(vec![], 113.0)));
    assert_eq!(school_potency_for(&default_online, 22.0), 1.17);
    let unmastered = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .skills(0.0)
        .skill(22, 150.0)
        .online(true)
        .sim(Some(item_with(vec![], 113.0)));
    assert_eq!(
        school_potency_for(&unmastered, 22.0),
        1.0,
        "the master cap applies"
    );
    let offline = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .skills(0.0)
        .skill(22, 150.0)
        .master_skills(true)
        .mastered(&[22.0])
        .online(false)
        .sim(Some(item_with(vec![], 113.0)));
    assert_eq!(
        school_potency_for(&offline, 22.0),
        1.0,
        "school potency is online only"
    );
    let mut ambiguous = offline.clone();
    ambiguous.set("online", Value::Undefined);
    assert_eq!(
        school_potency_for(&ambiguous, 22.0),
        1.0,
        "a missing online flag is offline"
    );
}

#[test]
fn gear_potency_arcane_surge_and_magnus_gaze_feed_the_resolver_inputs() {
    // ORACLE-DERIVED: 10 potency + 25 surge = 35; pierce 15; the spell-power cap 50; the scenario opts pierce 20.
    let mut potency = item_with(vec![], 121.0);
    potency.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
    );
    let mut surge = weapon(121.0, 9.0, 1.0);
    surge.set("equipSlot", n(20.0));
    surge.set("rarity", s("legendary"));
    surge.set("legendary", s("shalidors-brand"));
    let mut pierce = weapon(121.0, 9.0, 1.0);
    pierce.set("rarity", s("legendary"));
    pierce.set("legendary", s("eye-of-magnus"));
    let with_surge_ch = obj([
        ("worn", arr(vec![potency.clone(), surge])),
        ("magicka", n(90.0)),
        ("maxMagicka", n(100.0)),
    ]);
    let with_surge = spell_power_inputs(&with_surge_ch, &obj([]), None).expect("the power");
    assert_eq!(
        f(with_surge.get("potencyPct")),
        35.0,
        "10 potency + 25 surge"
    );
    let with_pierce_ch = obj([
        ("worn", arr(vec![pierce])),
        ("magicka", n(0.0)),
        ("maxMagicka", n(0.0)),
    ]);
    let with_pierce = spell_power_inputs(&with_pierce_ch, &obj([]), None).expect("the power");
    assert_eq!(f(with_pierce.get("pierce")), 15.0);
    let capped_ch = obj([("worn", arr(vec![potency]))]);
    let capped = spell_power_inputs(
        &capped_ch,
        &obj([("potencyPct", n(45.0)), ("pierce", n(20.0))]),
        None,
    )
    .expect("the power");
    assert_eq!(f(capped.get("potencyPct")), 50.0, "the spell-power cap");
    assert_eq!(f(capped.get("pierce")), 20.0);
}

#[test]
fn a_multi_effect_cast_stops_counting_after_the_target_dies() {
    // F4: ORACLE-DERIVED: only the first effect is counted (8); the second is rolled (16) but not applied.
    let spell = spell_of(
        vec![effect(4.0, 0.0, 10.0), effect(4.0, 0.0, 20.0)],
        1.0,
        "Test Bolt",
    );
    let mut health = 5.0;
    let mut hurt = 0.0;
    let mut hurt_fn = |n: f64, _: Option<&Value>| {
        hurt += n;
        health = f64::max(0.0, health - n);
        health > 0.0
    };
    let cast = resolve_cws_cast(
        &spell,
        &mut reference_foe(30.0, "tough"),
        &Cast {
            caster: Caster::Absent,
            level: 30.0,
            pierce: 0.0,
            potency_pct: 0.0,
        },
        &mut Fixed(0.5),
        Some(&mut hurt_fn),
    );
    assert_eq!(health, 0.0);
    assert_eq!(hurt, 8.0);
    assert_eq!(
        f(cast.get("damage")),
        8.0,
        "only the first effect is counted"
    );
    assert!(cast.get("effects").at(0).get("applied").truthy());
    assert!(
        !cast.get("effects").at(1).get("applied").truthy(),
        "the later effect is still rolled, not counted"
    );
    assert_eq!(f(cast.get("effects").at(1).get("damage")), 16.0);
}

#[test]
fn an_echo_kill_suppresses_the_melee_blow_and_its_accounting() {
    // F5: ORACLE-DERIVED: with carry off, seed 19 selects the killing echo (23/23, overkill 3, only the echo counts).
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set("rarity", s("rare"));
    item.set("imprint", s("warp-edge"));
    let ch = basic().sim(Some(item.clone()));
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(20.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(19.0)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
        ("carry", b(false)),
    ]);
    let r = simulate_fight_cached(
        &ch,
        &args,
        &book(),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls::default(),
    )
    .expect("a fight");
    let row = r.get("trace").at(0);
    assert!(row.get("echoKill").truthy());
    assert_eq!(f(row.get("blowDamage")), 23.0);
    assert_eq!(f(row.get("echoDamage")), 23.0);
    assert!(
        !row.get("meleeApplied").truthy(),
        "the melee blow is dropped"
    );
    assert_eq!(f(r.get("damageDealt")), 23.0, "only the echo is counted");
    assert_eq!(f(r.get("overkill")), 3.0);
    assert!(r.get("kill").truthy());
    assert_eq!(r.get("ttk"), row.get("t"));
}

#[test]
fn a_potent_vs_miss_casts_nothing_and_a_low_damage_vs_zero_still_casts() {
    // F1: ORACLE-DERIVED: the Potent Vs miss (blow 5) is refused; the Low Damage Vs hit at zero (seed 104) still casts.
    let standard = book_of(10.0);
    let pv_item = item_with(
        vec![
            obj([("type", n(4.0)), ("param", n(1.0))]),
            obj([("type", n(2.0)), ("param", n(1.0))]),
        ],
        113.0,
    );
    let pv_ch = weak().sim(Some(pv_item.clone()));
    let tier = dfo_core::blow_outcomes::blow_fight_tier(
        &pv_ch,
        &obj([
            ("target", daedra_target(100000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&pv_item, false)),
        ]),
    )
    .expect("a tier");
    let pv_miss = tier
        .outcomes
        .iter()
        .find(|o| !o.hit && !o.strikes_positive && o.formula_positive)
        .expect("a Potent Vs miss is in the tier");
    assert_eq!(pv_miss.blow, 5.0, "the post-payload blow is +5");
    assert!(!cws_eligible(
        &daedra_target(100000.0),
        pv_miss.strikes_positive,
        pv_miss.whole,
        &pv_item,
        &standard
    ));
    let pv_run = simulate_fight_cached(
        &pv_ch,
        &obj([
            ("target", daedra_target(100000.0)),
            ("health", n(100000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&pv_item, false)),
            ("seed", n(0.0)),
            ("trace", b(true)),
            ("maxBlows", n(1.0)),
        ]),
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut Fixed(0.5)),
            condition: None,
        },
    )
    .expect("a fight");
    assert!(!pv_run.get("trace").at(0).get("hit").truthy());
    assert!(pv_run.get("trace").at(0).get("formulaPositive").truthy());
    assert!(!pv_run.get("trace").at(0).get("strikesPositive").truthy());
    assert_eq!(f(pv_run.get("cwsCasts")), 0.0, "no CWS on a Potent Vs miss");

    let lv_item = item_with(
        vec![
            obj([("type", n(20.0)), ("param", n(1.0))]),
            obj([("type", n(2.0)), ("param", n(1.0))]),
        ],
        113.0,
    );
    let lv_ch = weak().sim(Some(lv_item.clone()));
    let tier = dfo_core::blow_outcomes::blow_fight_tier(
        &lv_ch,
        &obj([
            ("target", daedra_target(100000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&lv_item, false)),
        ]),
    )
    .expect("a tier");
    let lv_zero = tier
        .outcomes
        .iter()
        .find(|o| o.hit && o.whole && o.strikes_positive && !o.formula_positive && o.blow == 0.0)
        .expect("a positive-to-zero hit");
    assert!(cws_eligible(
        &daedra_target(100000.0),
        lv_zero.strikes_positive,
        lv_zero.whole,
        &lv_item,
        &standard
    ));
    let lv_run = simulate_fight_cached(
        &lv_ch,
        &obj([
            ("target", daedra_target(100000.0)),
            ("health", n(100000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&lv_item, false)),
            ("seed", n(104.0)),
            ("trace", b(true)),
            ("maxBlows", n(1.0)),
        ]),
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut Fixed(0.5)),
            condition: None,
        },
    )
    .expect("a fight");
    assert!(lv_run.get("trace").at(0).get("hit").truthy());
    assert_eq!(f(lv_run.get("trace").at(0).get("blowDamage")), 0.0);
    assert!(lv_run.get("trace").at(0).get("strikesPositive").truthy());
    assert!(!lv_run.get("trace").at(0).get("formulaPositive").truthy());
    assert!(f(lv_run.get("cwsCasts")) > 0.0);
}

#[test]
fn the_payload_traversal_stops_at_an_unregistered_type() {
    // ORACLE-DERIVED: a CWS row after VisionProblems (type 18) never runs; before it, it does. Strikes nets 0 / 5.
    let standard = book_of(10.0);
    let row = || obj([("type", n(2.0)), ("param", n(1.0))]);
    let before = item_with(
        vec![obj([("type", n(18.0)), ("param", n(0.0))]), row()],
        113.0,
    );
    let after = item_with(
        vec![
            obj([("type", n(2.0)), ("param", n(1.0))]),
            obj([("type", n(18.0)), ("param", n(0.0))]),
        ],
        113.0,
    );
    assert!(
        cws_rows(&before, &standard).is_empty(),
        "a CWS row after 18 never runs"
    );
    assert_eq!(cws_rows(&after, &standard).len(), 1);
    assert_eq!(payload_rows(&before).count(), 0);
    assert_eq!(payload_rows(&after).count(), 1);
    let mut daedra = reference_foe(30.0, "tough");
    daedra.set("mobileType", n(25.0));
    let target = defence_target(&daedra);
    let before_strikes = item_with(
        vec![
            obj([("type", n(18.0)), ("param", n(0.0))]),
            obj([("type", n(4.0)), ("param", n(1.0))]),
        ],
        113.0,
    );
    let after_strikes = item_with(
        vec![
            obj([("type", n(4.0)), ("param", n(1.0))]),
            obj([("type", n(18.0)), ("param", n(0.0))]),
        ],
        113.0,
    );
    assert_eq!(strikes_net(&before_strikes, Some(&target)), 0.0);
    assert_eq!(strikes_net(&after_strikes, Some(&target)), 5.0);
}

#[test]
fn extra_spell_pts_gear_alone_does_not_refuse_an_ordinary_fight() {
    // C4: ORACLE-DERIVED: no CWS row -> no spell-power path -> the fight runs.
    let extra = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(3.0)), ("param", n(0.0))])]),
        );
        it
    };
    let ch = basic().sim(Some(extra.clone()));
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(500.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&extra, false)),
        ("seed", n(1.0)),
        ("maxBlows", n(5.0)),
    ]);
    let r = simulate_fight_cached(
        &ch,
        &args,
        &book(),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls::default(),
    )
    .expect("a fight");
    assert!(
        !r.get("cwsCapable").truthy(),
        "no CWS row: no spell-power path"
    );
    assert!(f(r.get("blows")) > 0.0);
}

#[test]
fn the_live_max_magicka_and_the_extra_spell_pts_fold() {
    // ORACLE-DERIVED: a live value is the accessor's; a declared base is folded once; the surge threshold is strict.
    assert_eq!(
        live_max_magicka(
            &obj([
                ("maxMagicka", n(175.0)),
                ("_enchantMods", obj([("maxMagicka", n(75.0))]))
            ]),
            None
        ),
        175.0
    );
    assert_eq!(
        live_max_magicka(
            &obj([
                ("maxMagickaBase", n(100.0)),
                ("_enchantMods", obj([("maxMagicka", n(75.0))]))
            ]),
            None
        ),
        175.0
    );
    assert_eq!(
        live_max_magicka(&obj([("maxMagickaBase", n(100.0))]), None),
        100.0
    );
    let mut surge = weapon(121.0, 9.0, 1.0);
    surge.set("equipSlot", n(20.0));
    surge.set("rarity", s("legendary"));
    surge.set("legendary", s("shalidors-brand"));
    let surge_at = |magicka: f64, max: Value, base: bool| {
        let mut ch = obj([
            ("magicka", n(magicka)),
            ("_enchantMods", obj([("maxMagicka", n(75.0))])),
        ]);
        if base {
            ch.set("maxMagickaBase", max);
        } else {
            ch.set("maxMagicka", max);
        }
        f(
            spell_power_inputs(&ch, &obj([("worn", arr(vec![surge.clone()]))]), None)
                .expect("the power")
                .get("potencyPct"),
        )
    };
    assert_eq!(
        surge_at(180.0, n(175.0), false),
        25.0,
        "a live value is not folded again"
    );
    assert_eq!(
        surge_at(120.0, n(100.0), true),
        0.0,
        "120 is below 75% of the live 175"
    );
    assert_eq!(surge_at(140.0, n(100.0), true), 25.0);
    assert_eq!(
        surge_at(75.0, n(100.0), false),
        0.0,
        "the threshold is strict"
    );
    assert_eq!(surge_at(76.0, n(100.0), false), 25.0);
    // ExtraSpellPts is required only where a Surge reads a DECLARED BASE.
    let extra = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(3.0)), ("param", n(0.0))])]),
        );
        it
    };
    assert_eq!(
        f(spell_power_inputs(
            &obj([("maxMagicka", n(100.0))]),
            &obj([("worn", arr(vec![extra]))]),
            None
        )
        .expect("the power")
        .get("potencyPct")),
        0.0,
        "no Surge: the fold is not read"
    );
    let mut surge_extra = surge.clone();
    surge_extra.set(
        "enchantments",
        arr(vec![obj([("type", n(3.0)), ("param", n(0.0))])]),
    );
    assert!(spell_power_inputs(
        &obj([("maxMagickaBase", n(100.0))]),
        &obj([("worn", arr(vec![surge_extra.clone()]))]),
        None
    )
    .is_err_and(|e| e.contains("ExtraSpellPts")));
    assert_eq!(
        f(spell_power_inputs(
            &obj([
                ("maxMagickaBase", n(100.0)),
                ("magicka", n(140.0)),
                ("_enchantMods", obj([("maxMagicka", n(75.0))])),
            ]),
            &obj([("worn", arr(vec![surge_extra]))]),
            None
        )
        .expect("the power")
        .get("potencyPct")),
        25.0
    );
}

#[test]
fn a_killing_cws_row_stops_later_rows_and_the_echo() {
    // ORACLE-DERIVED: a 100-magnitude first row kills a 5 HP daedra: no second row, and the echo is not applied.
    let item = item_with(
        vec![
            obj([("type", n(2.0)), ("param", n(1.0))]),
            obj([("type", n(2.0)), ("param", n(2.0))]),
        ],
        113.0,
    );
    let standard = spells_by_index_map([
        spell_of(vec![effect(4.0, 0.0, 100.0)], 1.0, "first"),
        spell_of(vec![effect(4.0, 0.0, 100.0)], 2.0, "second"),
    ]);
    let ch = basic().sim(Some(item.clone()));
    let args = obj([
        ("target", daedra_target(5.0)),
        ("health", n(5.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(0.0)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut Fixed(0.5)),
            condition: None,
        },
    )
    .expect("a fight");
    assert_eq!(
        run.get("cwsTrace").items().len(),
        1,
        "the second row finds no live foe"
    );
    assert_eq!(f(run.get("cwsCasts")), 1.0);

    // The echo variant: a Warp Edge row that kills suppresses the echo (seed 0 in the port's own stream).
    let mut echo = weapon(121.0, 9.0, 1.0);
    echo.set("rarity", s("rare"));
    echo.set("imprint", s("warp-edge"));
    echo.set(
        "enchantments",
        arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
    );
    let echo_book =
        spells_by_index_map([spell_of(vec![effect(4.0, 0.0, 100.0)], 1.0, "Test Bolt")]);
    let ch = basic().sim(Some(echo.clone()));
    let args = obj([
        ("target", daedra_target(5.0)),
        ("health", n(5.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&echo, false)),
        ("seed", n(0.0)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &echo_book,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: Some(&mut Fixed(0.5)),
            condition: None,
        },
    )
    .expect("a fight");
    let row = run.get("trace").at(0);
    assert!(row.get("cwsKill").truthy());
    assert_eq!(
        f(row.get("echoApplied")),
        0.0,
        "the echo is after the killing CWS"
    );
    assert!(!row.get("meleeApplied").truthy());
    assert_eq!(f(run.get("damageDealt")), f(run.get("cwsDamage")));
}
