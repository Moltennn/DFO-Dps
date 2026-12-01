//! Ported from `test/lootCarryCombos.test.js` §234-320: the two LOCAL combos - a durability break with a carried
//! off-hand line, and a CWS row beside carried percentage lines. Both are local differentials (the vendored row walk is
//! not compared), so they are ported as the port's own invariants.
//!
//! LOCAL INVARIANTS on the fight trace. The JS marked §3 and §4 "LOCAL only"; the trace fields (`broke`, `hand`,
//! `equippedAfter`, `blowDamage`, `cwsCasts`) are the observable, and the per-item remainder is shown through the melee
//! stream it drives, not read directly.

mod ported_common;

use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{create_tier_cache, simulate_fight_cached, FightRolls};
use dfo_core::spells::{spells_by_index_map, Spellbook};
use ported_common::*;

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

fn item(cond: f64, extra: &[(&str, Value)]) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    for (k, v) in extra {
        it.set(k, v.clone());
    }
    it
}

fn cws(cond: f64, params: &[f64]) -> Value {
    item(
        cond,
        &[(
            "enchantments",
            arr(params
                .iter()
                .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
                .collect()),
        )],
    )
}

fn eff(type_: f64, sub_type: f64, magnitude: f64) -> Value {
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

fn spell_of(index: f64, effect: Value) -> Value {
    obj([
        ("name", s(&format!("Spell {index}"))),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(vec![effect])),
    ])
}

fn fight_target() -> Value {
    let mut t = reference_foe(30.0, "tough");
    t.set("group", s("humanoid"));
    t
}

struct Half(f64);
impl Rolls for Half {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

fn run(
    ch: &Value,
    item: &Value,
    extra: &[(&str, Value)],
    standard: &Spellbook,
    carry: Option<bool>,
) -> Value {
    let mut args = obj([
        ("target", fight_target()),
        ("health", n(1e7)),
        ("weapon", dfo_core::model_blow::weapon_of(item, false)),
        ("trace", b(true)),
    ]);
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    if let Some(c) = carry {
        args.set("carry", b(c));
    }
    let mut cws_rolls = Half(0.5);
    let mut condition = Half(0.1);
    simulate_fight_cached(
        ch,
        &args,
        standard,
        &mut create_tier_cache(),
        FightRolls {
            cws: Some(&mut cws_rolls),
            condition: Some(&mut condition),
        },
    )
    .expect("a fight")
}

#[test]
fn a_durability_break_unequips_the_broken_hand_and_the_survivor_leads() {
    // LOCAL (lootCarryCombos 3): a main hand that breaks on its first CWS bill is unequipped and the surviving off hand
    // leads every later blow; the fight does not stop. And the carry changes the survivor's stream after the break
    // (same seed, carry off), which is non-vacuous.
    let standard = spells_by_index_map([spell_of(1.0, eff(4.0, 0.0, 10.0))]);
    let main = cws(10.0, &[1.0]);
    let mut off = item(1000.0, &[]);
    off.set(
        "affixes",
        arr(vec![obj([
            ("id", s("slayer")),
            ("param", s("humanoid")),
            ("value", n(25.0)),
        ])]),
    );
    off.set("equipSlot", n(21.0));
    let mut ch = desc().sim(Some(main.clone()));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let extra = [
        ("dual", b(true)),
        ("durability", b(true)),
        ("maxBlows", n(40.0)),
    ];
    let found = (0..40).find_map(|seed| {
        let r = run(
            &ch,
            &main,
            &[
                ("dual", b(true)),
                ("durability", b(true)),
                ("maxBlows", n(40.0)),
                ("seed", n(f64::from(seed))),
            ],
            &standard,
            Some(true),
        );
        let breaks_main = r
            .get("breaks")
            .items()
            .iter()
            .any(|b| b.get("hand").is_str("main"));
        let any_broke = r
            .get("trace")
            .items()
            .iter()
            .any(|e| e.get("broke").truthy());
        (breaks_main && any_broke).then_some(f64::from(seed))
    });
    let seed = found.expect("a seed in 0..39 breaks the main hand and keeps the fight going");
    let r = run(
        &ch,
        &main,
        &[
            ("dual", b(true)),
            ("durability", b(true)),
            ("maxBlows", n(40.0)),
            ("seed", n(seed)),
        ],
        &standard,
        Some(true),
    );
    let trace = r.get("trace").items();
    let idx = trace
        .iter()
        .position(|e| e.get("broke").truthy())
        .expect("the trace records the break");
    assert_eq!(
        trace[idx].get("hand"),
        &s("main"),
        "the broken hand is the main hand"
    );
    let after = &trace[idx + 1..];
    assert!(
        after.len() >= 3,
        "the fight continues after the break ({} blows)",
        after.len()
    );
    assert!(
        after.iter().all(|e| e.get("hand").is_str("main")),
        "the survivor is the lead hand"
    );
    assert_eq!(trace[idx].get("equippedAfter").get("main"), &b(false));
    assert_eq!(trace[idx].get("equippedAfter").get("off"), &b(true));
    assert!(
        !r.get("endedByBreak").truthy(),
        "no throw and no early stop"
    );
    // LOCAL non-vacuity: the carry changes the survivor's stream after the break.
    let floor = run(
        &ch,
        &main,
        &[
            ("dual", b(true)),
            ("durability", b(true)),
            ("maxBlows", n(40.0)),
            ("seed", n(seed)),
        ],
        &standard,
        Some(false),
    );
    let floor_trace = floor.get("trace").items();
    let f_idx = floor_trace
        .iter()
        .position(|e| e.get("broke").truthy())
        .expect("a break");
    let floor_after = &floor_trace[f_idx + 1..];
    let dmg: Vec<f64> = after.iter().map(|e| f(e.get("blowDamage"))).collect();
    let floor_dmg: Vec<f64> = floor_after.iter().map(|e| f(e.get("blowDamage"))).collect();
    assert_ne!(
        dmg, floor_dmg,
        "carry changes the survivor stream after the break"
    );
    let _ = extra;
}

#[test]
fn a_cws_row_beside_a_carried_line_does_not_touch_the_carry() {
    // LOCAL (lootCarryCombos 4): a fight with a CWS row has the same melee `blowDamage`/`hit` sequence as the same seed
    // without one (a cast neither reads nor advances the carry), the control makes no cast, and the carried stream
    // differs from the floor stream (the carry is live, non-vacuous).
    let standard = spells_by_index_map([spell_of(1.0, eff(4.0, 0.0, 10.0))]);
    let base = item(
        1000.0,
        &[(
            "affixes",
            arr(vec![obj([
                ("id", s("slayer")),
                ("param", s("humanoid")),
                ("value", n(25.0)),
            ])]),
        )],
    );
    let with_row = {
        let mut it = base.clone();
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
        );
        it
    };
    let ch_row = desc().sim(Some(with_row.clone()));
    let ch_none = desc().sim(Some(base.clone()));
    let common = [("seed", n(5.0)), ("maxBlows", n(60.0)), ("carry", b(true))];
    let row_run = run(&ch_row, &with_row, &common, &standard, None);
    let no_row = run(&ch_none, &base, &common, &standard, None);
    let mut floor_extra: Vec<(&str, Value)> = common.to_vec();
    floor_extra.retain(|(k, _)| *k != "carry");
    let no_row_floor = run(&ch_none, &base, &floor_extra, &standard, Some(false));
    let casts: f64 = row_run
        .get("trace")
        .items()
        .iter()
        .map(|r| f(r.get("cwsCasts")))
        .sum();
    assert!(casts > 0.0, "the CWS row casts in this fight: {casts}");
    let none_casts: f64 = no_row
        .get("trace")
        .items()
        .iter()
        .map(|r| f(r.get("cwsCasts")))
        .sum();
    assert_eq!(none_casts, 0.0, "the control fight has no CWS cast");
    assert_eq!(
        row_run.get("blows"),
        no_row.get("blows"),
        "both fights make the same number of blows"
    );
    let row_dmg: Vec<f64> = row_run
        .get("trace")
        .items()
        .iter()
        .map(|r| f(r.get("blowDamage")))
        .collect();
    let none_dmg: Vec<f64> = no_row
        .get("trace")
        .items()
        .iter()
        .map(|r| f(r.get("blowDamage")))
        .collect();
    assert_eq!(
        row_dmg, none_dmg,
        "the melee blows are the same with and without a CWS row"
    );
    let row_hit: Vec<bool> = row_run
        .get("trace")
        .items()
        .iter()
        .map(|r| r.get("hit").truthy())
        .collect();
    let none_hit: Vec<bool> = no_row
        .get("trace")
        .items()
        .iter()
        .map(|r| r.get("hit").truthy())
        .collect();
    assert_eq!(row_hit, none_hit, "and they land the same");
    let floor_dmg: Vec<f64> = no_row_floor
        .get("trace")
        .items()
        .iter()
        .map(|r| f(r.get("blowDamage")))
        .collect();
    assert_ne!(
        none_dmg, floor_dmg,
        "the carried stream differs from the floor stream here"
    );
}
