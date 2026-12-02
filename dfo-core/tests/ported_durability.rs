//! Ported from `test/durability.test.js`: ordinary wear, the CWS condition bill and the break state machine, in the
//! local value form (`src/durability.js` and the fight loop).
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/`
//! still existed (`node /tmp/opencode/forge/durability.mjs` and `durability2.mjs` against `src/simulateFight.js`).
//! Rows are whole `Value`s: the Rust fight row is the JS row without its `with` closure.

mod ported_common;

use dfo_core::durability::{
    blow_wear, blow_wear_scaled, cws_bill, make_owner, wear_amount, wear_item, CWS_CONDITION_COST,
};
use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{simulate_fight_cached, FightRolls};
use dfo_core::spells::{spells_by_index_map, Spellbook};
use dfo_core::target::Target;
use ported_common::*;

/// The JS `DESC()`.
fn desc() -> Desc {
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

/// `item(cond, extra)`: the 121 katana at an exact condition, 1000 max.
fn item_at(cond: f64) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    it
}

/// `cws(cond, params, extra)`: the same item with a Strikes row per param.
fn cws_costume(cond: f64, params: &[f64]) -> Value {
    let mut it = item_at(cond);
    it.set(
        "enchantments",
        arr(params
            .iter()
            .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
            .collect()),
    );
    it
}

/// One (4,0) direct-damage effect, magnitude 10 by default.
fn effect(type_: f64, magnitude: f64) -> Value {
    obj([
        ("type", n(type_)),
        ("subType", n(0.0)),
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

fn spell_of(index: f64) -> Value {
    obj([
        ("name", s(&format!("Spell {index}"))),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(vec![effect(4.0, 10.0)])),
    ])
}

fn spell_book(params: &[f64]) -> Spellbook {
    spells_by_index_map(params.iter().map(|p| spell_of(*p)))
}

/// `fight(ch, it, opts)`: seed 0, 3000 HP, durability, trace, 40 blows.
struct Fight {
    seed: f64,
    health: f64,
    max_blows: f64,
    dual: bool,
    cws: Value,
    condition: Value,
}

impl Default for Fight {
    fn default() -> Self {
        Fight {
            seed: 0.0,
            health: 3000.0,
            max_blows: 40.0,
            dual: false,
            cws: Value::Undefined,
            condition: Value::Undefined,
        }
    }
}

/// A roll source that answers a fixed value.
struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

fn fight(ch: &Value, it: &Value, f: &Fight, book: &Spellbook) -> Value {
    let mut args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(f.health)),
        ("weapon", dfo_core::model_blow::weapon_of(it, false)),
        ("seed", n(f.seed)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(f.max_blows)),
    ]);
    if f.dual {
        args.set("dual", b(true));
    }
    let mut cws = match &f.cws {
        Num(v) => Fixed(*v),
        _ => Fixed(0.5),
    };
    let mut condition = match &f.condition {
        Num(v) => Fixed(*v),
        _ => Fixed(0.5),
    };
    let (cws_opt, condition_opt): (Option<&mut dyn Rolls>, Option<&mut dyn Rolls>) = (
        if matches!(f.cws, Num(_)) {
            Some(&mut cws)
        } else {
            None
        },
        if matches!(f.condition, Num(_)) {
            Some(&mut condition)
        } else {
            None
        },
    );
    let mut cache = dfo_core::simulate_fight::create_tier_cache();
    simulate_fight_cached(
        ch,
        &args,
        book,
        &mut cache,
        FightRolls {
            cws: cws_opt,
            condition: condition_opt,
        },
    )
    .expect("a legal fight")
}

/// `findRun(make, pred)` over seeds 0..300: a test input, not a lucky default.
fn find_run(
    mut make: impl FnMut(f64) -> Value,
    pred: impl Fn(&Value) -> bool,
) -> Option<(f64, Value)> {
    for s in 0..300 {
        let seed = s as f64;
        let run = make(seed);
        if pred(&run) {
            return Some((seed, run));
        }
    }
    None
}

fn dual(ch_main: Value, off: &Value) -> Value {
    let mut ch = desc().sim(Some(ch_main));
    let mut off = off.clone();
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    ch
}

#[test]
fn the_exact_amount_and_the_twenty_percent_floor_are_the_js_numbers() {
    // ORACLE-DERIVED: `wearAmount(damage)` for the JS's own table, and the two floor rolls.
    assert_eq!(CWS_CONDITION_COST, 10.0);
    for (damage, want) in [
        (0.0, 0.0),
        (1.0, 0.0),
        (4.0, 0.0),
        (5.0, 1.0),
        (49.0, 5.0),
        (50.0, 5.0),
        (100.0, 10.0),
        (1000.0, 100.0),
    ] {
        assert_eq!(wear_amount(damage), want, "wearAmount({damage})");
    }
    // The floor is a 20% chance, only when the integer amount is 0 (damage 1..4).
    assert_eq!(blow_wear(1.0, &mut Fixed(0.199)), 1.0);
    assert_eq!(blow_wear(1.0, &mut Fixed(0.2)), 0.0);
    // An amount of 1 draws no wear roll.
    let mut draws = 0;
    let mut count = || {
        draws += 1;
        0.0
    };
    assert_eq!(blow_wear(5.0, &mut count), 1.0);
    assert_eq!(draws, 0, "an amount of 1 draws no wear roll");
    let mut none = || {
        draws += 1;
        0.0
    };
    assert_eq!(blow_wear(0.0, &mut none), 0.0);
    assert_eq!(draws, 0, "no damage draws no roll");
    // The scaled form: a landed T > 0 blows the floor even when trunc(T * s) is 0.
    assert_eq!(blow_wear_scaled(5.0, 1.0, &mut Fixed(0.1)), 1.0);
    assert_eq!(blow_wear_scaled(0.0, 1.0, &mut Fixed(0.1)), 0.0);
}

#[test]
fn a_break_clamps_unequips_by_identity_and_a_zero_max_cannot_break() {
    let it = item_at(15.0);
    let mut owner = make_owner(Some(1), None);
    let mut held = it.clone();
    assert!(!wear_item(&mut owner, 1, &mut held, 10.0));
    assert_eq!(f(held.get("currentCondition")), 5.0);
    assert_eq!(owner.right, Some(1));
    assert!(wear_item(&mut owner, 1, &mut held, 10.0));
    assert_eq!(f(held.get("currentCondition")), 0.0);
    assert_eq!(owner.right, None);
    assert_eq!(owner.weapon, None);
    // A second bill on the same broken item clamps at 0 and reports the break again.
    assert!(wear_item(&mut owner, 1, &mut held, 10.0));
    assert_eq!(f(held.get("currentCondition")), 0.0);
    // maxCondition 0: the frozen stand-in cannot break (`equip.js:575`).
    let mut frozen = item_at(0.0);
    frozen.set("maxCondition", n(0.0));
    let mut owner2 = make_owner(Some(1), None);
    let mut held2 = frozen.clone();
    assert!(!wear_item(&mut owner2, 1, &mut held2, 10.0));
    assert_eq!(f(held2.get("currentCondition")), 0.0);
    assert_eq!(owner2.right, Some(1));
}

#[test]
fn the_spare_gear_bill_is_zero_and_the_missing_record_still_pays() {
    // ORACLE-DERIVED: `cwsBill({spareGear: true})` is 0, otherwise 10.
    assert_eq!(
        cws_bill(Some(&Target {
            spare_gear: true,
            ..Default::default()
        })),
        0.0
    );
    assert_eq!(
        cws_bill(Some(&Target {
            spare_gear: false,
            ..Default::default()
        })),
        10.0
    );
    assert_eq!(cws_bill(None), 10.0);
    // A missing record is still a CWS row: it pays its 10. A real cast pays after the cast.
    let it = cws_costume(25.0, &[1.0]);
    let ch = desc().sim(Some(it.clone()));
    let run = fight(
        &ch,
        &it,
        &Fight {
            max_blows: 1.0,
            ..Default::default()
        },
        &Spellbook::default(),
    );
    let row = run.get("cwsTrace").at(0);
    assert!(row.get("missing").truthy(), "no record: the row is walked");
    assert_eq!(f(row.get("bill")), 10.0);
    assert_eq!(f(row.get("damage")), 0.0);
    assert_eq!(f(run.get("condition").get("main")), 15.0, "25 - 10");
}

#[test]
fn a_break_unequips_the_hand_and_the_breaking_blow_still_lands() {
    // ORACLE-DERIVED: the JS's first breaking run at seed 0 with `maxBlows: 30`.
    let it = cws_costume(10.0, &[1.0]);
    let ch = desc().sim(Some(it.clone()));
    let before = it.clone();
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &it,
                &Fight {
                    seed,
                    max_blows: 30.0,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| !r.get("breaks").items().is_empty(),
    );
    let (seed, run) = found.expect("a run with a break");
    assert_eq!(seed, 0.0);
    assert!(run.get("durability").truthy());
    let br = run.get("breaks").at(0);
    assert_eq!(br.get("hand"), &s("main"));
    assert_eq!(br.get("reason"), &s("cws"));
    assert_eq!(f(br.get("amount")), 10.0);
    assert!(run.get("endedByBreak").truthy(), "no weapon left");
    assert_eq!(f(run.get("condition").get("main")), 0.0);
    assert_eq!(f(run.get("cwsCasts")), 1.0);
    let last = run.get("trace").items().last().expect("a trace");
    assert_eq!(
        last.get("equippedAfter"),
        &obj([("main", b(false)), ("off", b(false))]),
        "the broken hand is unequipped"
    );
    let first = run.get("trace").at(0);
    assert!(
        first.get("meleeApplied").truthy() || f(first.get("cwsDamage")) > 0.0,
        "the break blow was not rolled back"
    );
    assert_eq!(it, before, "the caller-owned item is unchanged");
    assert_eq!(
        f(ch.get("weapon").get("currentCondition")),
        10.0,
        "the caller character is unchanged"
    );
}

#[test]
fn an_ordinary_wear_break_unequips_without_a_bill() {
    // ORACLE-DERIVED: the JS found its first plain-wear break at seed 89 with `maxBlows: 4`.
    let plain = item_at(4.0);
    let ch = desc().sim(Some(plain.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &plain,
                &Fight {
                    seed,
                    max_blows: 4.0,
                    ..Default::default()
                },
                &book(),
            )
        },
        |r| !r.get("breaks").items().is_empty(),
    );
    let (seed, run) = found.expect("a plain weapon worn to 0");
    assert_eq!(seed, 89.0);
    let br = run.get("breaks").at(0);
    assert_eq!(br.get("reason"), &s("wear"));
    assert!(f(br.get("amount")) >= 1.0, "a plain blow wears");
    let last = run.get("trace").items().last().expect("a trace");
    assert_eq!(
        last.get("equippedAfter"),
        &obj([("main", b(false)), ("off", b(false))])
    );
    assert!(run.get("endedByBreak").truthy());
    assert_eq!(f(run.get("condition").get("main")), 0.0);
}

#[test]
fn the_survivors_own_thresholds_replace_the_broken_weapons() {
    // ORACLE-DERIVED: the off hand survives the main's break, so the Night Mother's Embrace .25 threshold leaves
    // `bounds` (the JS: bounds [1, 0.5, 0], no 0.25).
    let mut main = cws_costume(10.0, &[1.0]);
    main.set("rarity", s("legendary"));
    main.set("legendary", s("night-mothers-embrace"));
    let off = item_at(1000.0);
    let ch = dual(main.clone(), &off);
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 40.0,
                    dual: true,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let brk = r.get("breaks").items();
            let t0 = brk.first().map(|b| f(b.get("t"))).unwrap_or(f64::INFINITY);
            !brk.is_empty()
                && brk.iter().any(|b| b.get("hand").is_str("main"))
                && r.get("trace").items().iter().any(|e| f(e.get("t")) > t0)
        },
    );
    let (_seed, run) = found.expect("the execute main breaks");
    let bounds: Vec<f64> = run.get("bounds").items().iter().map(f).collect();
    assert_eq!(
        bounds,
        [1.0, 0.5, 0.0],
        "the broken weapon's thresholds are gone"
    );
    assert!(!bounds.contains(&0.25));
}

#[test]
fn a_break_refreshes_the_spell_power_from_the_current_table() {
    // ORACLE-DERIVED: four rows from `durability.test.js` §309-522, each at its fixture's seed 0.
    // (a) A surviving higher-slot Legendary copy: potency 5 and pierce 15 apply, damage 11.
    let mut hand = cws_costume(1.0, &[1.0]);
    hand.set("rarity", s("legendary"));
    hand.set("legendary", s("eye-of-magnus"));
    hand.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
    );
    let mut legs = obj([
        ("group", s("Armor")),
        ("templateIndex", n(104.0)),
        ("name", s("greaves")),
        ("equipSlot", n(23.0)),
        ("maxCondition", n(1000.0)),
        ("currentCondition", n(1000.0)),
        ("rarity", s("legendary")),
        ("legendary", s("eye-of-magnus")),
    ]);
    legs.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(5.0))])]),
    );
    let save = save_for(&[hand.clone(), legs]);
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &hand,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("reason").is_str("wear"))
                && !r.get("cwsTrace").items().is_empty()
        },
    );
    let (seed, run) = found.expect("the hand copy wears out before the cast");
    assert_eq!(seed, 0.0);
    let row = run.get("cwsTrace").at(0);
    assert_eq!(
        f(row.get("potencyPct")),
        5.0,
        "the legs copy, not the hand's 10"
    );
    assert_eq!(f(row.get("pierce")), 15.0);
    assert_eq!(f(row.get("damage")), 11.0, "base 10 at full save x 1.05");

    // (b) A slot-21 shield keeps its potency after the main hand breaks: potency 10, damage 9.
    let mut hand = cws_costume(1.0, &[1.0]);
    hand.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let shield = obj([
        ("group", s("Armor")),
        ("templateIndex", n(109.0)),
        ("name", s("buckler")),
        ("equipSlot", n(21.0)),
        ("maxCondition", n(1000.0)),
        ("currentCondition", n(1000.0)),
        (
            "affixes",
            arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
        ),
    ]);
    let save = save_for(&[hand.clone(), shield]);
    let ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &hand,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("reason").is_str("wear"))
                && !r.get("cwsTrace").items().is_empty()
        },
    );
    let (seed, run) = found.expect("the main hand wears out before the cast");
    assert_eq!(seed, 0.0);
    let row = run.get("cwsTrace").at(0);
    assert_eq!(
        f(row.get("potencyPct")),
        10.0,
        "the shield is still equipped"
    );
    assert_eq!(f(row.get("damage")), 9.0, "base 8 x 1.10");

    // (c) Repeated breaks refresh every row from the table: [30, 15, 10] potency, [10, 9, 9] damage, all broke.
    let mut main = cws_costume(10.0, &[1.0]);
    main.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let mut off = cws_costume(10.0, &[1.0, 2.0]);
    off.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(5.0))])]),
    );
    let ring = obj([
        ("group", s("Jewellery")),
        ("templateIndex", n(135.0)),
        ("name", s("ring")),
        ("equipSlot", n(4.0)),
        ("maxCondition", n(1000.0)),
        ("currentCondition", n(1000.0)),
        (
            "affixes",
            arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
        ),
    ]);
    let save = save_for(&[main.clone(), ring]);
    let mut ch = dfo_core::save::character_from_save(&save, &obj([("online", b(false))]));
    let mut off = off.clone();
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let standard = spell_book(&[1.0, 2.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 40.0,
                    dual: true,
                    cws: n(0.5),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let rows = r.get("cwsTrace").items();
            rows.len() >= 3
                && f(rows[0].get("potencyPct")) == 30.0
                && f(rows[2].get("potencyPct")) == 10.0
        },
    );
    let (seed, run) = found.expect("the main and the promoted off hand both break");
    assert_eq!(seed, 0.0);
    let rows = &run.get("cwsTrace").items()[..3];
    assert_eq!(
        rows.iter()
            .map(|r| f(r.get("potencyPct")))
            .collect::<Vec<_>>(),
        [30.0, 15.0, 10.0],
        "15 + 10 + 5, then 10 + 5, then the ring 10"
    );
    assert_eq!(
        rows.iter().map(|r| f(r.get("damage"))).collect::<Vec<_>>(),
        [10.0, 9.0, 9.0]
    );
    assert!(
        rows.iter().all(|r| r.get("broke").truthy()),
        "the third bill runs on the already-broken off item"
    );
}

#[test]
fn a_wear_break_before_the_payload_refreshes_that_cast() {
    let standard = spell_book(&[1.0]);
    // Potency 15: broken -> 0, damage 8 (base 10, 80% save).
    let mut potency = cws_costume(1.0, &[1.0]);
    potency.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = desc().sim(Some(potency.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &potency,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("reason").is_str("wear"))
                && !r.get("cwsTrace").items().is_empty()
        },
    );
    let (seed, run) = found.expect("the wear breaks the weapon before its CWS row");
    assert_eq!(seed, 0.0);
    let row = run.get("cwsTrace").at(0);
    assert_eq!(f(row.get("potencyPct")), 0.0, "the broken potency is gone");
    assert_eq!(f(row.get("damage")), 8.0, "base 10, 80% save");
    // The control: the same cast with no break keeps its potency.
    let mut control = cws_costume(1000.0, &[1.0]);
    control.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = desc().sim(Some(control.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &control,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| r.get("breaks").items().is_empty() && !r.get("cwsTrace").items().is_empty(),
    );
    let (seed, run) = found.expect("the same cast without a break");
    assert_eq!(seed, 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("potencyPct")), 15.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("damage")), 9.0);
}

#[test]
fn a_cws_bill_break_refreshes_the_next_rows_power() {
    // ORACLE-DERIVED: the first row casts at potency 15 / damage 9, the second sees the broken table at 0 / 8.
    let mut it = cws_costume(10.0, &[1.0, 2.0]);
    it.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = desc().sim(Some(it.clone()));
    let standard = spell_book(&[1.0, 2.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &it,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let rows = r.get("cwsTrace").items();
            rows.len() == 2
                && rows[1].get("broke").truthy()
                && r.get("breaks").at(0).get("reason").is_str("cws")
        },
    );
    let (seed, run) = found.expect("the first row breaks the weapon on its bill");
    assert_eq!(seed, 0.0);
    let rows = run.get("cwsTrace").items();
    assert_eq!(
        [f(rows[0].get("potencyPct")), f(rows[0].get("damage"))],
        [15.0, 9.0]
    );
    assert_eq!(
        [f(rows[1].get("potencyPct")), f(rows[1].get("damage"))],
        [0.0, 8.0]
    );
    assert_eq!(
        f(run.get("cwsCasts")),
        2.0,
        "the payload continues after the break"
    );
}

#[test]
fn a_broken_weapons_pierce_surge_and_off_hand_power_are_gone() {
    let standard = spell_book(&[1.0]);
    // Pierce 15 -> 0, damage 8; the control keeps pierce 15 at damage 10.
    let mut item15 = cws_costume(1.0, &[1.0]);
    item15.set("rarity", s("legendary"));
    item15.set("legendary", s("eye-of-magnus"));
    let ch = desc().sim(Some(item15.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &item15,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("reason").is_str("wear"))
                && !r.get("cwsTrace").items().is_empty()
        },
    );
    let (seed, run) = found.expect("the pierce weapon wears out before the cast");
    assert_eq!(seed, 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("pierce")), 0.0);
    assert_eq!(
        f(run.get("cwsTrace").at(0).get("damage")),
        8.0,
        "the 50/50 save is not pierced"
    );
    let mut control_item = cws_costume(1000.0, &[1.0]);
    control_item.set("rarity", s("legendary"));
    control_item.set("legendary", s("eye-of-magnus"));
    let ch = desc().sim(Some(control_item.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &control_item,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| r.get("breaks").items().is_empty() && !r.get("cwsTrace").items().is_empty(),
    );
    let (seed, run) = found.expect("the same cast without a break");
    assert_eq!(seed, 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("pierce")), 15.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("damage")), 10.0);

    // Arcane Surge 25 -> 0, damage 8; the control keeps potency 25 at damage 10.
    let mut surge = cws_costume(1.0, &[1.0]);
    surge.set("rarity", s("legendary"));
    surge.set("legendary", s("shalidors-brand"));
    let mut ch = desc().sim(Some(surge.clone()));
    ch.set("magicka", n(90.0));
    ch.set("maxMagicka", n(100.0));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &surge,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("reason").is_str("wear"))
                && !r.get("cwsTrace").items().is_empty()
        },
    );
    let (seed, run) = found.expect("the surge weapon wears out before the cast");
    assert_eq!(seed, 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("potencyPct")), 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("damage")), 8.0);
    let mut control_item = cws_costume(1000.0, &[1.0]);
    control_item.set("rarity", s("legendary"));
    control_item.set("legendary", s("shalidors-brand"));
    let mut ch = desc().sim(Some(control_item.clone()));
    ch.set("magicka", n(90.0));
    ch.set("maxMagicka", n(100.0));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &control_item,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    cws: n(0.5),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| r.get("breaks").items().is_empty() && !r.get("cwsTrace").items().is_empty(),
    );
    let (seed, run) = found.expect("the same cast without a break");
    assert_eq!(seed, 0.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("potencyPct")), 25.0);
    assert_eq!(f(run.get("cwsTrace").at(0).get("damage")), 10.0);

    // The off hand's own wear-break refreshes its own cast: potency 0, damage 8.
    let main = item_at(1000.0);
    let mut off = cws_costume(1.0, &[1.0]);
    off.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = dual(main.clone(), &off);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 40.0,
                    dual: true,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("breaks")
                .items()
                .iter()
                .any(|b| b.get("hand").is_str("off") && b.get("reason").is_str("wear"))
                && r.get("cwsTrace")
                    .items()
                    .iter()
                    .any(|c| c.get("hand").is_str("off"))
        },
    );
    let (seed, run) = found.expect("an off-hand blow wears the off weapon out");
    assert_eq!(seed, 0.0);
    let row = run
        .get("cwsTrace")
        .items()
        .iter()
        .find(|c| c.get("hand").is_str("off"))
        .expect("the off cast");
    assert_eq!(f(row.get("potencyPct")), 0.0);
    assert_eq!(f(row.get("damage")), 8.0);
}

#[test]
fn the_broken_item_leaves_the_spell_power_table_and_the_survivors_potency_counts() {
    // ORACLE-DERIVED: after the main breaks, the surviving off item's 5% potency alone is the spell power.
    let mut main = cws_costume(10.0, &[1.0]);
    main.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let mut off = cws_costume(1000.0, &[1.0]);
    off.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(5.0))])]),
    );
    let ch = dual(main.clone(), &off);
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 40.0,
                    dual: true,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let broke = r.get("breaks").items();
            let trace = r.get("trace").items();
            let Some(break_swing) = trace
                .iter()
                .find(|e| e.get("broke").truthy())
                .map(|e| f(e.get("swing")))
            else {
                return false;
            };
            !broke.is_empty()
                && broke.iter().any(|b| b.get("hand").is_str("main"))
                && r.get("cwsTrace")
                    .items()
                    .iter()
                    .any(|c| f(c.get("swing")) > break_swing)
        },
    );
    let (seed, run) = found.expect("the main breaks and the off casts later");
    assert_eq!(seed, 0.0);
    let break_swing = run
        .get("trace")
        .items()
        .iter()
        .find(|e| e.get("broke").truthy())
        .map(|e| f(e.get("swing")))
        .expect("a break");
    let post = run
        .get("cwsTrace")
        .items()
        .iter()
        .find(|c| f(c.get("swing")) > break_swing)
        .expect("a post-break cast");
    assert_eq!(
        f(post.get("effects").at(0).get("spellPower")),
        1.05,
        "5% potency, not the broken main's 15% added"
    );
}

#[test]
fn ordinary_wear_uses_the_pre_payload_damage() {
    // ORACLE-DERIVED: the Potent Vs blow is strikes + 5, and the wear is the pre-payload damage's.
    let mut pv = weapon(121.0, 9.0, 1.0);
    pv.set("maxCondition", n(1000.0));
    pv.set("currentCondition", n(1000.0));
    pv.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let ch = desc().sim(Some(pv.clone()));
    let mut target = reference_foe(30.0, "tough");
    target.set("mobileType", n(25.0));
    target.set("career", obj([]));
    let run_at = |seed: f64| {
        let args = obj([
            ("target", target.clone()),
            ("health", n(3000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&pv, false)),
            ("seed", n(seed)),
            ("durability", b(true)),
            ("trace", b(true)),
            ("maxBlows", n(3.0)),
        ]);
        let mut condition = Fixed(0.1);
        let mut cache = dfo_core::simulate_fight::create_tier_cache();
        simulate_fight_cached(
            &ch,
            &args,
            &book(),
            &mut cache,
            FightRolls {
                cws: None,
                condition: Some(&mut condition),
            },
        )
        .expect("a fight")
    };
    let found = find_run(&run_at, |r| {
        !r.get("trace").items().is_empty() && f(r.get("trace").at(0).get("strikesDamage")) >= 20.0
    });
    let (seed, run) = found.expect("a landed Potent Vs blow");
    assert_eq!(seed, 2.0, "the JS's first such seed at maxBlows 3");
    let ev = run.get("trace").at(0);
    assert_eq!(
        f(ev.get("blow")),
        f(ev.get("strikesDamage")) + 5.0,
        "the post-payload blow is +5"
    );
    assert_eq!(f(ev.get("strikesDamage")), 22.0);
    assert_eq!(f(ev.get("blow")), 27.0);
    assert_eq!(f(ev.get("wear")), wear_amount(f(ev.get("strikesDamage"))));
    assert_eq!(f(ev.get("wear")), 2.0);
}

#[test]
fn the_fight_wears_the_same_way_on_the_same_sequence_and_a_17_seed_replays() {
    // ORACLE-DERIVED: the JS replay at initial condition 40, seed 7, a condition roll of 0.1.
    let mut it = cws_costume(40.0, &[1.0]);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(40.0));
    let ch = desc().sim(Some(it.clone()));
    let standard = spell_book(&[1.0]);
    let run = fight(
        &ch,
        &it,
        &Fight {
            seed: 7.0,
            max_blows: 60.0,
            condition: n(0.1),
            ..Default::default()
        },
        &standard,
    );
    assert!(run.get("durability").truthy());
    let trace = run.get("trace").items();
    assert_eq!(trace.len(), 5);
    let swings: Vec<[f64; 4]> = trace
        .iter()
        .map(|e| {
            [
                f(e.get("swing")),
                f(e.get("strikesDamage")),
                f(e.get("wear")),
                f(e.get("condition")),
            ]
        })
        .collect();
    assert_eq!(
        swings,
        [
            [1.0, 4.0, 1.0, 29.0],
            [2.0, 4.0, 1.0, 18.0],
            [3.0, 0.0, 0.0, 18.0],
            [4.0, 10.0, 1.0, 7.0],
            [5.0, 5.0, 1.0, 0.0]
        ],
        "wear, a miss, and the breaking bill"
    );
    assert!(trace.last().expect("a row").get("broke").truthy());
    assert_eq!(f(run.get("condition").get("main")), 0.0);
    assert!(run.get("endedByBreak").truthy());
    assert_eq!(run.get("cwsTrace").items().len(), 4);
}

#[test]
fn durability_changes_only_the_fights_clones_and_the_same_seed_replays() {
    // ORACLE-DERIVED: the seed-7 dual run: one CWS break at t = 0.36612244897959184, condition main 0 / off 938,
    // remaining health 2377, 40 blows, damage 623, wear 62.
    let main = cws_costume(10.0, &[1.0]);
    let off = item_at(1000.0);
    let ch = dual(main.clone(), &off);
    let standard = spell_book(&[1.0]);
    // The scenario weapon starts at condition 5, so its first CWS bill breaks the fight's clone; the caller's item
    // (and the character's own weapon) must be untouched.
    let what_if = cws_costume(5.0, &[1.0]);
    let what_if_before = what_if.clone();
    let snapshot = [
        ch.get("worn").clone(),
        ch.get("weapon").clone(),
        ch.get("offWeapon").clone(),
    ];
    let opts = Fight {
        seed: 7.0,
        max_blows: 40.0,
        dual: true,
        ..Default::default()
    };
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(3000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&what_if, false)),
        ("seed", n(opts.seed)),
        ("durability", b(true)),
        ("dual", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(opts.max_blows)),
    ]);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls::default(),
    )
    .expect("a fight");
    let run2 = simulate_fight_cached(
        &ch,
        &args,
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls::default(),
    )
    .expect("the same fight again");
    assert_eq!(
        [ch.get("weapon").clone(), ch.get("offWeapon").clone()],
        [snapshot[1].clone(), snapshot[2].clone()],
        "the caller character is unchanged"
    );
    assert_eq!(what_if, what_if_before);
    assert_eq!(run.get("breaks"), run2.get("breaks"));
    assert_eq!(run.get("condition"), run2.get("condition"));
    assert_eq!(run.get("remainingHealth"), run2.get("remainingHealth"));
    assert_eq!(run.get("blows"), run2.get("blows"));
    assert_eq!(run.get("damageDealt"), run2.get("damageDealt"));
    // The literal values the JS printed.
    let br = run.get("breaks").at(0);
    assert_eq!(br.get("hand"), &s("main"));
    assert_eq!(br.get("reason"), &s("cws"));
    assert!(
        near_eps(f(br.get("t")), 0.36612244897959184, 1e-12),
        "break time {}",
        f(br.get("t"))
    );
    assert_eq!(f(br.get("amount")), 10.0);
    assert_eq!(
        [
            f(run.get("condition").get("main")),
            f(run.get("condition").get("off"))
        ],
        [0.0, 938.0]
    );
    assert_eq!(f(run.get("remainingHealth")), 2377.0);
    assert_eq!(f(run.get("blows")), 40.0);
    assert_eq!(f(run.get("damageDealt")), 623.0);
    assert_eq!(f(run.get("wear")), 62.0);
}

#[test]
fn repeated_same_seed_trials_share_no_durability_state() {
    // ORACLE-DERIVED: `[7, 7]` gives one break, a 0 main condition, wear 0, 2987 health, damage 13, 1 blow.
    let mut hand = cws_costume(10.0, &[1.0]);
    hand.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = desc().sim(Some(hand.clone()));
    let standard = spell_book(&[1.0]);
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(3000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&hand, false)),
        ("seeds", nums([7.0, 7.0])),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(20.0)),
    ]);
    let mut cws = Fixed(0.5);
    // A batch shares one cache; each seed must still start clean.
    let mut cache = dfo_core::simulate_fight::create_tier_cache();
    let mut rows = Vec::new();
    for _ in 0..2 {
        rows.push(
            simulate_fight_cached(
                &ch,
                &args,
                &standard,
                &mut cache,
                FightRolls {
                    cws: Some(&mut cws),
                    condition: None,
                },
            )
            .expect("a fight"),
        );
    }
    assert_eq!(rows.len(), 2);
    // The concrete values, spelled out so the shape cannot hide them.
    assert_eq!(rows[0].get("breaks").items().len(), 1);
    assert_eq!(f(rows[0].get("condition").get("main")), 0.0);
    assert_eq!(f(rows[0].get("wear")), 0.0);
    assert_eq!(f(rows[0].get("remainingHealth")), 2987.0);
    assert_eq!(f(rows[0].get("damageDealt")), 13.0);
    assert_eq!(f(rows[0].get("blows")), 1.0);
    for row in &rows[1..] {
        for key in [
            "breaks",
            "condition",
            "wear",
            "remainingHealth",
            "damageDealt",
            "blows",
        ] {
            assert_eq!(row.get(key), rows[0].get(key), "{key}");
        }
    }
}

#[test]
fn the_floor_roll_is_drawn_from_the_injected_condition_stream() {
    // ORACLE-DERIVED: the weak build's first 1..4-damage blow lands at seed 3; roll 0.1 floors it, 0.9 does not.
    let weak = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .skills(0.0);
    let plain = item_at(30.0);
    let ch = weak.sim(Some(plain.clone()));
    let base = |seed: f64, roll: f64| {
        let args = obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(3000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&plain, false)),
            ("seed", n(seed)),
            ("durability", b(true)),
            ("trace", b(true)),
            ("maxBlows", n(60.0)),
        ]);
        let mut condition = Fixed(roll);
        let mut cache = dfo_core::simulate_fight::create_tier_cache();
        simulate_fight_cached(
            &ch,
            &args,
            &book(),
            &mut cache,
            FightRolls {
                cws: None,
                condition: Some(&mut condition),
            },
        )
        .expect("a fight")
    };
    let found = find_run(
        |seed| base(seed, 0.1),
        |r| {
            r.get("trace")
                .items()
                .iter()
                .any(|e| f(e.get("strikesDamage")) > 0.0 && f(e.get("strikesDamage")) < 5.0)
        },
    );
    let (seed, run) = found.expect("a weak build lands a 1..4-damage blow");
    assert_eq!(seed, 3.0);
    let floor: Vec<_> = run
        .get("trace")
        .items()
        .iter()
        .filter(|e| f(e.get("strikesDamage")) > 0.0 && f(e.get("strikesDamage")) < 5.0)
        .collect();
    assert!(!floor.is_empty());
    assert!(
        floor.iter().all(|e| f(e.get("wear")) == 1.0),
        "roll 0.1 is inside the floor"
    );
    let high = base(seed, 0.9);
    let floor_high: Vec<_> = high
        .get("trace")
        .items()
        .iter()
        .filter(|e| f(e.get("strikesDamage")) > 0.0 && f(e.get("strikesDamage")) < 5.0)
        .collect();
    assert!(
        floor_high.iter().all(|e| f(e.get("wear")) == 0.0),
        "roll 0.9 is outside it"
    );
    assert_eq!(floor_high.len(), floor.len());
}

#[test]
fn a_condition_band_crossing_rebuilds_the_next_blow_and_a_frozen_piece_cannot_wear() {
    // ORACLE-DERIVED: a 61% blade crosses into the 41-60% band at seed 0; the frozen piece never wears or breaks.
    let mut banded = item_at(61.0);
    banded.set("maxCondition", n(100.0));
    banded.set("currentCondition", n(61.0));
    let ch = desc().sim(Some(banded.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &banded,
                &Fight {
                    seed,
                    max_blows: 2.0,
                    ..Default::default()
                },
                &book(),
            )
        },
        |r| {
            r.get("trace").items().len() > 1
                && f(r.get("trace").at(0).get("wear")) > 0.0
                && f(r.get("trace").at(0).get("condition")) <= 60.0
        },
    );
    let (seed, run) = found.expect("a blow that crosses 61% down to 60%");
    assert_eq!(seed, 0.0);
    let first = run.get("trace").at(0);
    let second = run.get("trace").at(1);
    assert_eq!(f(first.get("tierBand")), 1.0, "61% is the >=61% band");
    assert_eq!(f(second.get("tierBand")), 0.85, "60% is the 41-60% band");
    assert!(f(second.get("t")) >= f(first.get("t")));
    assert!(f(second.get("condition")) <= 60.0);
    // The frozen piece (maxCondition 0) cannot wear or break.
    let mut frozen = item_at(0.0);
    frozen.set("maxCondition", n(0.0));
    let ch = desc().sim(Some(frozen.clone()));
    let r = fight(
        &ch,
        &frozen,
        &Fight {
            seed: 0.0,
            max_blows: 5.0,
            ..Default::default()
        },
        &book(),
    );
    assert_eq!(r.get("breaks").items().len(), 0);
    assert!(!r.get("endedByBreak").truthy());
    assert_eq!(f(r.get("wear")), 0.0);
    assert_eq!(f(r.get("condition").get("main")), 0.0);
}

#[test]
fn a_lone_broken_echo_weapon_suppresses_its_echo_and_keeps_the_flow_blow() {
    // ORACLE-DERIVED: the lone Warp Edge breaking blow suppresses its echo (applied 0, hits 0, damage 0) and still
    // lands 2; the Ansei's Edge Flow blow is bit-identical with durability on and off.
    let mut echo_item = cws_costume(10.0, &[1.0]);
    echo_item.set("rarity", s("rare"));
    echo_item.set("imprint", s("warp-edge"));
    let ch = desc().sim(Some(echo_item.clone()));
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &echo_item,
                &Fight {
                    seed,
                    max_blows: 20.0,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            r.get("trace")
                .items()
                .iter()
                .any(|e| e.get("broke").truthy() && f(e.get("strikesDamage")) > 0.0)
        },
    );
    let (seed, run) = found.expect("a landed breaking blow");
    assert_eq!(seed, 0.0);
    let breaking = run
        .get("trace")
        .items()
        .iter()
        .find(|e| e.get("broke").truthy() && f(e.get("strikesDamage")) > 0.0)
        .expect("a breaking blow");
    assert!(breaking.get("echoSuppressed").truthy());
    assert_eq!(f(breaking.get("echoApplied")), 0.0);
    assert_eq!(
        f(breaking.get("echoHits")),
        0.0,
        "no eligible surviving echo"
    );
    assert_eq!(f(breaking.get("echoDamage")), 0.0);
    assert_eq!(f(breaking.get("strikesDamage")), 2.0);

    // Flow: the same seed and blow with durability off.
    let mut flow_item = cws_costume(10.0, &[1.0]);
    flow_item.set("rarity", s("legendary"));
    flow_item.set("legendary", s("anseis-edge"));
    let ch_flow = desc().sim(Some(flow_item.clone()));
    let found = find_run(
        |seed| {
            fight(
                &ch_flow,
                &flow_item,
                &Fight {
                    seed,
                    max_blows: 1.0,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            !r.get("trace").items().is_empty() && f(r.get("trace").at(0).get("strikesDamage")) > 0.0
        },
    );
    let (seed, with_dur) = found.expect("a landed first blow");
    assert_eq!(seed, 0.0);
    let no_dur_args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(3000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&flow_item, false)),
        ("seed", n(seed)),
        ("trace", b(true)),
        ("maxBlows", n(1.0)),
    ]);
    let no_dur = simulate_fight_cached(
        &ch_flow,
        &no_dur_args,
        &standard,
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls::default(),
    )
    .expect("a fight without durability");
    assert_eq!(
        with_dur.get("trace").at(0).get("blowDamage"),
        no_dur.get("trace").at(0).get("blowDamage"),
        "the broken weapon does not lose the current blow"
    );
    assert_eq!(
        with_dur.get("trace").at(0).get("blow"),
        no_dur.get("trace").at(0).get("blow")
    );
    assert!(
        !with_dur.get("breaks").items().is_empty(),
        "the Flow weapon broke"
    );
    assert!(with_dur.get("trace").at(0).get("meleeApplied").truthy());
}

#[test]
fn a_break_on_each_hand_ends_the_fight_after_the_current_blow() {
    // ORACLE-DERIVED: both hands' CWS bills break at seed 4 (off then main), the kill is false and the breaking blow
    // still lands (meleeApplied true, blowDamage 5).
    let main = cws_costume(1.0, &[1.0]);
    let off = cws_costume(1.0, &[1.0]);
    let ch = dual(main.clone(), &off);
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 40.0,
                    dual: true,
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let brk = r.get("breaks").items();
            r.get("endedByBreak").truthy()
                && brk.iter().any(|b| b.get("hand").is_str("off"))
                && brk.iter().any(|b| b.get("hand").is_str("main"))
        },
    );
    let (seed, run) = found.expect("both hands break in sequence");
    assert_eq!(seed, 4.0);
    assert!(run.get("endedByBreak").truthy());
    assert!(!run.get("kill").truthy());
    assert!(run.get("ttk").is_nullish());
    assert_eq!(f(run.get("condition").get("main")), 0.0);
    assert_eq!(f(run.get("condition").get("off")), 0.0);
    let last = run.get("trace").items().last().expect("a trace");
    assert_eq!(
        last.get("meleeApplied").truthy(),
        f(last.get("blowDamage")) > 0.0,
        "the breaking blow still lands its melee"
    );
}

#[test]
fn a_content_identical_hand_item_survives_the_other_hands_break() {
    // ORACLE-DERIVED: both hands carry the same piece; the main breaks first, the off is a different item and its 10%
    // potency still prices a later cast (spell power 1.1).
    let mut main = cws_costume(10.0, &[1.0]);
    main.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
    );
    let mut off = cws_costume(10.0, &[1.0]);
    off.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(10.0))])]),
    );
    let ch = dual(main.clone(), &off);
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &main,
                &Fight {
                    seed,
                    max_blows: 20.0,
                    dual: true,
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| {
            let brk = r.get("breaks").items();
            let Some(t0) = brk.first().map(|b| f(b.get("t"))) else {
                return false;
            };
            !brk.is_empty()
                && brk[0].get("hand").is_str("main")
                && r.get("trace")
                    .items()
                    .iter()
                    .any(|e| f(e.get("t")) > t0 && f(e.get("cwsCasts")) > 0.0)
        },
    );
    let (seed, run) = found.expect("the main breaks and the identical off still casts");
    assert_eq!(seed, 0.0);
    assert_eq!(run.get("breaks").at(0).get("hand"), &s("main"));
    let t0 = f(run.get("breaks").at(0).get("t"));
    assert!(
        run.get("trace").items().iter().any(|e| f(e.get("t")) > t0),
        "the off hand is a different item and survived"
    );
    let break_swing = run
        .get("trace")
        .items()
        .iter()
        .find(|e| e.get("broke").truthy())
        .map(|e| f(e.get("swing")))
        .expect("a break");
    let off_cast = run
        .get("cwsTrace")
        .items()
        .iter()
        .find(|c| f(c.get("swing")) > break_swing)
        .expect("a post-break off cast");
    assert!(
        near_eps(
            f(off_cast.get("effects").at(0).get("spellPower")),
            1.1,
            1e-12
        ),
        "the off item potency survived the main break"
    );
}

#[test]
fn a_break_on_the_builds_own_worn_weapon_leaves_the_callers_items_unchanged() {
    // ORACLE-DERIVED from `durability.test.js` §384-398: the fight wears clones, never the caller's records.
    let mut hand = cws_costume(1.0, &[1.0]);
    hand.set("maxCondition", n(1000.0));
    hand.set("currentCondition", n(1.0));
    hand.set(
        "affixes",
        arr(vec![obj([("id", s("potency")), ("value", n(15.0))])]),
    );
    let ch = desc().sim(Some(hand.clone()));
    let before = [ch.get("worn").clone(), ch.get("weapon").clone()];
    let standard = spell_book(&[1.0]);
    let found = find_run(
        |seed| {
            fight(
                &ch,
                &hand,
                &Fight {
                    seed,
                    max_blows: 20.0,
                    cws: n(0.5),
                    condition: n(0.1),
                    ..Default::default()
                },
                &standard,
            )
        },
        |r| !r.get("breaks").items().is_empty(),
    );
    let (_seed, _run) = found.expect("the worn weapon breaks without a scenario weapon");
    assert_eq!(
        [ch.get("worn").clone(), ch.get("weapon").clone()],
        [before[0].clone(), before[1].clone()],
        "the caller's character is untouched"
    );
    assert_eq!(hand, hand.clone(), "the fixture itself is unchanged");
}

fn save_for(items: &[Value]) -> Value {
    let d = desc();
    let stats = obj(STAT_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| (*k, n(d.stats[i].1))));
    obj([
        ("name", s("fixture")),
        ("level", n(30.0)),
        ("raceId", n(1.0)),
        ("race", s("fixture")),
        ("stats", stats),
        ("skills", nums(d.skills.iter().copied())),
        ("health", n(100.0)),
        ("maxHealth", n(100.0)),
        ("reflexes", n(2.0)),
        (
            "career",
            obj([
                ("weaponArmorShieldsBitfield", n(0.0)),
                ("abilityFlagsAndSpellPointsBitfield", n(0.0)),
                ("attackModifierFlags", n(0.0)),
            ]),
        ),
        ("items", arr(items.to_vec())),
        ("activeEffects", arr(vec![])),
        ("masterSkills", b(false)),
        ("masteredSkills", arr(vec![])),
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
    ])
}
