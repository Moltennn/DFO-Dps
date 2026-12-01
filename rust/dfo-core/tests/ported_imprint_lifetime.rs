//! Ported from `test/imprintLifetime.test.js` (G4): a what-if edit belongs to the main-hand item, rides the breaking blow
//! and dies with the main-hand carrier; an off-hand break leaves the main carrier's; character-level scenario inputs
//! survive. And the known limitation that a priced CWS spell-power edit is not read.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/imprintLifetime.mjs` against `src/simulateFight.js`).

mod ported_common;

use dfo_core::loot::power_of;
use dfo_core::model_blow::weapon_of;
use dfo_core::simulate_fight::simulate_fight_cached;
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

/// `g(cond, extra)`: the 121 katana at 1000 max and an exact condition.
fn g(cond: f64, extra: &[(&str, Value)]) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    for (k, v) in extra {
        it.set(k, v.clone());
    }
    it
}

/// `FOE()` / `FOE({ mobileType: 25 })`.
fn foe(mobile: Option<f64>) -> Value {
    let mut t = reference_foe(30.0, "tough");
    if let Some(m) = mobile {
        t.set("mobileType", n(m));
    }
    t
}

/// The `run({...})` fixture: a pair, seed, 6 blows, condition roll 0.1, 1e8 health.
struct Run<'a> {
    main_cond: f64,
    off_cond: f64,
    main_extra: &'a [(&'a str, Value)],
    off_extra: &'a [(&'a str, Value)],
    scenario: &'a [(&'a str, Value)],
    seed: f64,
    blows: f64,
    target: Value,
}

impl Default for Run<'_> {
    fn default() -> Self {
        Run {
            main_cond: 1000.0,
            off_cond: 1000.0,
            main_extra: &[],
            off_extra: &[],
            scenario: &[],
            seed: 0.0,
            blows: 6.0,
            target: foe(None),
        }
    }
}

fn run(r: &Run) -> Value {
    let main = g(r.main_cond, r.main_extra);
    let mut ch = desc().sim(Some(main.clone()));
    let mut off = g(r.off_cond, r.off_extra);
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let mut args = obj([
        ("target", r.target.clone()),
        ("health", n(1e8)),
        ("weapon", weapon_of(&main, false)),
        ("seed", n(r.seed)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(r.blows)),
        ("dual", b(true)),
    ]);
    for (k, v) in r.scenario {
        // `standard` is the spellbook, not a scenario input; the rest are the what-if edits.
        if *k != "standard" {
            args.set(k, v.clone());
        }
    }
    // `conditionRolls: () => 0.1`: a fixed roll source.
    let mut condition = Fixed(0.1);
    let (cws_opt, condition_opt): (
        Option<&mut dyn dfo_core::rolls::Rolls>,
        Option<&mut dyn dfo_core::rolls::Rolls>,
    ) = (None, Some(&mut condition));
    let mut cache = dfo_core::simulate_fight::create_tier_cache();
    let out = simulate_fight_cached(
        &ch,
        &args,
        &spells_of(r.scenario),
        &mut cache,
        dfo_core::simulate_fight::FightRolls {
            cws: cws_opt,
            condition: condition_opt,
        },
    )
    .expect("a legal fight");
    let _ = &mut args;
    out
}

struct Fixed(f64);
impl dfo_core::rolls::Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

/// A spellbook from a `standard` scenario key (a map is written as an object of records).
fn spells_of(scenario: &[(&str, Value)]) -> Spellbook {
    match scenario.iter().find(|(k, _)| *k == "standard") {
        Some((_, v)) => spells_by_index_map(v.items().iter().cloned()),
        None => Spellbook::default(),
    }
}

/// `seedsWhere(make, count)`: the first `count` seeds whose run satisfies the predicate.
fn seeds_where(mut make: impl FnMut(f64) -> Option<Value>, count: usize) -> Vec<(f64, Value)> {
    let mut out = Vec::new();
    for s in 0..500u32 {
        if out.len() == count {
            break;
        }
        let seed = s as f64;
        if let Some(v) = make(seed) {
            out.push((seed, v));
        }
    }
    assert_eq!(out.len(), count, "{count} qualifying seeds");
    out
}

fn blows(row: &Value) -> Vec<f64> {
    row.get("trace")
        .items()
        .iter()
        .map(|e| f(e.get("blowDamage")))
        .collect()
}

fn broke(row: &Value, i: usize) -> bool {
    row.get("trace").at(i).get("broke").truthy()
}

fn strikes(row: &Value, i: usize) -> f64 {
    f(row.get("trace").at(i).get("strikesDamage"))
}

fn bounds_has(row: &Value, v: f64) -> bool {
    row.get("bounds").items().iter().any(|b| f(b) == v)
}

/// `sameAfterBreak(a, b, from)`: post-break blows equal, blow for blow.
fn same_after_break(a: &Value, b: &Value, from: usize) -> bool {
    let (a, b) = (blows(a), blows(b));
    let n = a.len().min(b.len());
    (from..n).all(|i| a[i] == b[i])
}

/// `carriedAfterBreak`: the +8 venom delta on landed blows only, and at least one such blow.
fn carried_after_break(priced: &Value, control: &Value, from: usize) -> usize {
    let (a, b) = (blows(priced), blows(control));
    let n = a.len().min(b.len());
    let mut gained = 0;
    for i in from..n {
        let d = a[i] - b[i];
        assert!(
            d == 0.0 || d == 8.0,
            "blow {i}: delta {d} is only a miss or the +8 venom"
        );
        if d == 8.0 {
            gained += 1;
        }
    }
    assert!(gained > 0, "the survivor still carries the edit");
    gained
}

#[test]
fn a_priced_imprint_rides_the_breaking_blow_and_dies_with_the_main_carrier() {
    // ORACLE-DERIVED: seeds 0, 1, 2; priced == equipped; keeps the imprint over the control; identical post-break.
    let fang = power_of(&s("tsaesci-fang"));
    let cases = seeds_where(
        |seed| {
            let priced = run(&Run {
                main_cond: 1.0,
                scenario: &[("imprints", arr(vec![fang.clone()]))],
                seed,
                ..Default::default()
            });
            let equipped = run(&Run {
                main_cond: 1.0,
                main_extra: &[("rarity", s("rare")), ("imprint", s("tsaesci-fang"))],
                seed,
                ..Default::default()
            });
            let control = run(&Run {
                main_cond: 1.0,
                seed,
                ..Default::default()
            });
            let ok = broke(&priced, 0)
                && broke(&equipped, 0)
                && broke(&control, 0)
                && strikes(&priced, 0) > 0.0
                && strikes(&control, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([
                ("priced", priced),
                ("equipped", equipped),
                ("control", control),
            ]))
        },
        3,
    );
    for (seed, case) in &cases {
        let (priced, equipped, control) = (
            case.get("priced"),
            case.get("equipped"),
            case.get("control"),
        );
        assert_eq!(
            blows(priced)[0],
            blows(equipped)[0],
            "seed {seed}: breaking blow priced == equipped"
        );
        assert!(
            blows(priced)[0] > blows(control)[0],
            "seed {seed}: the breaking blow keeps the imprint"
        );
        assert!(
            same_after_break(priced, control, 1),
            "seed {seed}: priced post-break"
        );
        assert!(
            same_after_break(equipped, control, 1),
            "seed {seed}: equipped post-break"
        );
    }
}

#[test]
fn a_priced_potent_vs_rides_the_breaking_blow_and_dies_with_the_main_carrier() {
    // ORACLE-DERIVED.
    let cases = seeds_where(
        |seed| {
            let priced = run(&Run {
                main_cond: 1.0,
                scenario: &[("potentVs", n(5.0))],
                seed,
                target: foe(Some(25.0)),
                ..Default::default()
            });
            let equipped = run(&Run {
                main_cond: 1.0,
                main_extra: &[(
                    "enchantments",
                    arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
                )],
                seed,
                target: foe(Some(25.0)),
                ..Default::default()
            });
            let control = run(&Run {
                main_cond: 1.0,
                seed,
                target: foe(Some(25.0)),
                ..Default::default()
            });
            let ok = broke(&priced, 0)
                && broke(&equipped, 0)
                && broke(&control, 0)
                && strikes(&priced, 0) > 0.0
                && strikes(&control, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([
                ("priced", priced),
                ("equipped", equipped),
                ("control", control),
            ]))
        },
        3,
    );
    for (seed, case) in &cases {
        let (priced, equipped, control) = (
            case.get("priced"),
            case.get("equipped"),
            case.get("control"),
        );
        assert_eq!(blows(priced)[0], blows(equipped)[0], "seed {seed}");
        assert!(
            blows(priced)[0] > blows(control)[0],
            "seed {seed}: keeps Potent Vs"
        );
        assert!(same_after_break(priced, control, 1));
        assert!(same_after_break(equipped, control, 1));
    }
}

#[test]
fn a_priced_loot_flat_rides_the_breaking_blow_and_dies_with_the_main_carrier() {
    // ORACLE-DERIVED.
    let cases = seeds_where(
        |seed| {
            let priced = run(&Run {
                main_cond: 1.0,
                scenario: &[("loot", obj([("pct", n(0.0)), ("flat", n(6.0))]))],
                seed,
                ..Default::default()
            });
            let equipped = run(&Run {
                main_cond: 1.0,
                main_extra: &[(
                    "affixes",
                    arr(vec![obj([
                        ("id", s("elemental")),
                        ("param", s("fire")),
                        ("value", n(6.0)),
                    ])]),
                )],
                seed,
                ..Default::default()
            });
            let control = run(&Run {
                main_cond: 1.0,
                seed,
                ..Default::default()
            });
            let ok = broke(&priced, 0)
                && broke(&equipped, 0)
                && broke(&control, 0)
                && strikes(&priced, 0) > 0.0
                && strikes(&control, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([
                ("priced", priced),
                ("equipped", equipped),
                ("control", control),
            ]))
        },
        3,
    );
    for (seed, case) in &cases {
        let (priced, equipped, control) = (
            case.get("priced"),
            case.get("equipped"),
            case.get("control"),
        );
        assert_eq!(blows(priced)[0], blows(equipped)[0], "seed {seed}");
        assert!(
            blows(priced)[0] > blows(control)[0],
            "seed {seed}: keeps the loot flat"
        );
        assert!(same_after_break(priced, control, 1));
        assert!(same_after_break(equipped, control, 1));
    }
}

#[test]
fn an_off_hand_break_leaves_the_priced_edits_on_the_surviving_main_hand() {
    // ORACLE-DERIVED: the main blow carries +8 before, the off blow never did, and both survivors keep it after.
    let fang = power_of(&s("tsaesci-fang"));
    let cases = seeds_where(
        |seed| {
            let priced = run(&Run {
                off_cond: 1.0,
                scenario: &[("imprints", arr(vec![fang.clone()]))],
                seed,
                ..Default::default()
            });
            let equipped = run(&Run {
                off_cond: 1.0,
                main_extra: &[("rarity", s("rare")), ("imprint", s("tsaesci-fang"))],
                seed,
                ..Default::default()
            });
            let control = run(&Run {
                off_cond: 1.0,
                seed,
                ..Default::default()
            });
            let ok = broke(&priced, 1)
                && broke(&control, 1)
                && strikes(&priced, 0) > 0.0
                && strikes(&control, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([
                ("priced", priced),
                ("equipped", equipped),
                ("control", control),
            ]))
        },
        3,
    );
    for (seed, case) in &cases {
        let (priced, equipped, control) = (
            case.get("priced"),
            case.get("equipped"),
            case.get("control"),
        );
        // pre-break: the main carries the edit, the off hand never did.
        assert_eq!(
            blows(priced)[0] - blows(control)[0],
            8.0,
            "seed {seed}: the main blow carries the edit"
        );
        assert_eq!(
            blows(priced)[1],
            blows(control)[1],
            "seed {seed}: the off blow never carried it"
        );
        carried_after_break(priced, control, 2);
        carried_after_break(equipped, control, 2);
    }
}

#[test]
fn a_priced_execute_imprint_is_in_the_thresholds_before_the_carrier_breaks_and_gone_after() {
    // ORACLE-DERIVED: the .25 threshold is live while worn (priced or equipped), gone after the break.
    let ex = power_of(&s("night-mothers-embrace"));
    let active = run(&Run {
        scenario: &[("imprints", arr(vec![ex.clone()]))],
        blows: 2.0,
        ..Default::default()
    });
    assert!(bounds_has(&active, 0.25), "the what-if threshold is live");
    let equipped_active = run(&Run {
        main_extra: &[
            ("rarity", s("rare")),
            ("imprint", s("night-mothers-embrace")),
        ],
        blows: 2.0,
        ..Default::default()
    });
    assert!(
        bounds_has(&equipped_active, 0.25),
        "an equipped Rare imprint is the same"
    );
    let cases = seeds_where(
        |seed| {
            let pr = run(&Run {
                main_cond: 1.0,
                scenario: &[("imprints", arr(vec![ex.clone()]))],
                seed,
                ..Default::default()
            });
            let eq = run(&Run {
                main_cond: 1.0,
                main_extra: &[
                    ("rarity", s("rare")),
                    ("imprint", s("night-mothers-embrace")),
                ],
                seed,
                ..Default::default()
            });
            let ok = broke(&pr, 0) && broke(&eq, 0) && strikes(&pr, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([("priced", pr), ("equipped", eq)]))
        },
        1,
    );
    let case = &cases[0].1;
    assert!(
        !bounds_has(case.get("priced"), 0.25),
        "the carrier's threshold is gone"
    );
    assert!(
        !bounds_has(case.get("equipped"), 0.25),
        "and the equipped carrier's too"
    );
}

#[test]
fn an_equipped_imprint_on_the_surviving_hand_is_its_own_item_and_stays() {
    // ORACLE-DERIVED: the main was plain (breaking blow == control), the off hand's own imprint survives.
    let cases = seeds_where(
        |seed| {
            let equipped = run(&Run {
                main_cond: 1.0,
                off_extra: &[("rarity", s("rare")), ("imprint", s("tsaesci-fang"))],
                seed,
                ..Default::default()
            });
            let control = run(&Run {
                main_cond: 1.0,
                seed,
                ..Default::default()
            });
            let ok = broke(&equipped, 0)
                && broke(&control, 0)
                && strikes(&equipped, 0) > 0.0
                && strikes(&control, 0) > 0.0;
            if !ok {
                return None;
            }
            Some(obj([("equipped", equipped), ("control", control)]))
        },
        3,
    );
    for (seed, case) in &cases {
        let (equipped, control) = (case.get("equipped"), case.get("control"));
        assert_eq!(
            blows(equipped)[0],
            blows(control)[0],
            "seed {seed}: the main was plain"
        );
        carried_after_break(equipped, control, 1);
    }
}

#[test]
fn character_level_potency_and_pierce_survive_the_carrier_break() {
    // ORACLE-DERIVED: every post-break cast reads the scenario's 30% potency and 7 pierce.
    let standard = Spellbook::default();
    let cases = seeds_where(
        |seed| {
            let r = run(&Run {
                main_cond: 1.0,
                off_extra: &[(
                    "enchantments",
                    arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
                )],
                scenario: &[("potencyPct", n(30.0)), ("pierce", n(7.0))],
                seed,
                blows: 6.0,
                ..Default::default()
            });
            let has_post = r
                .get("cwsTrace")
                .items()
                .iter()
                .any(|c| f(c.get("swing")) >= 2.0);
            if broke(&r, 0) && has_post {
                Some(r)
            } else {
                None
            }
        },
        1,
    );
    let _ = standard;
    let priced = &cases[0].1;
    let post: Vec<_> = priced
        .get("cwsTrace")
        .items()
        .iter()
        .filter(|c| f(c.get("swing")) >= 2.0)
        .collect();
    assert!(!post.is_empty(), "the survivor cast");
    for row in post {
        assert_eq!(
            f(row.get("potencyPct")),
            30.0,
            "the scenario potency survives"
        );
        assert_eq!(f(row.get("pierce")), 7.0, "the scenario pierce survives");
    }
}

#[test]
fn a_priced_cws_spell_power_edit_is_still_not_read() {
    // ORACLE-DERIVED (known limitation): an equipped Rare imprint reaches the cast (pierce 15); a priced one does not (0).
    let spell = obj([
        ("name", s("S1")),
        ("index", n(1.0)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(4.0)),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(10.0)),
                ("magnitudeBaseHigh", n(10.0)),
                ("magnitudeLevelBase", n(0.0)),
                ("magnitudeLevelHigh", n(0.0)),
                ("magnitudePerLevel", n(1.0)),
                ("durationBase", n(0.0)),
                ("durationMod", n(0.0)),
                ("durationPerLevel", n(1.0)),
                ("chanceBase", n(0.0)),
                ("chanceMod", n(0.0)),
                ("chancePerLevel", n(1.0)),
            ])]),
        ),
    ]);
    let standard = obj([("1", spell)]);
    let cws = arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]);
    let eye = power_of(&s("eye-of-magnus"));
    let equipped = run(&Run {
        main_extra: &[
            ("enchantments", cws.clone()),
            ("rarity", s("rare")),
            ("imprint", s("eye-of-magnus")),
        ],
        scenario: &[("standard", standard.clone())],
        blows: 2.0,
        ..Default::default()
    });
    let priced = run(&Run {
        main_extra: &[("enchantments", cws.clone())],
        scenario: &[
            ("imprints", arr(vec![eye.clone()])),
            ("standard", standard.clone()),
        ],
        blows: 2.0,
        ..Default::default()
    });
    assert_eq!(
        f(equipped.get("cwsTrace").at(0).get("pierce")),
        15.0,
        "an equipped Rare imprint reaches the cast"
    );
    assert_eq!(
        f(priced.get("cwsTrace").at(0).get("pierce")),
        0.0,
        "a priced imprint still does not"
    );
    // With the carrier broken on the blow, the equipped imprint is gone before the payload.
    let eq_break = run(&Run {
        main_cond: 1.0,
        main_extra: &[
            ("enchantments", cws.clone()),
            ("rarity", s("rare")),
            ("imprint", s("eye-of-magnus")),
        ],
        scenario: &[("standard", standard.clone())],
        blows: 4.0,
        ..Default::default()
    });
    let pr_break = run(&Run {
        main_cond: 1.0,
        main_extra: &[("enchantments", cws)],
        scenario: &[("imprints", arr(vec![eye])), ("standard", standard)],
        blows: 4.0,
        ..Default::default()
    });
    assert!(broke(&eq_break, 0) && broke(&pr_break, 0));
    assert!(eq_break
        .get("cwsTrace")
        .items()
        .iter()
        .all(|c| f(c.get("pierce")) == 0.0));
    assert!(pr_break
        .get("cwsTrace")
        .items()
        .iter()
        .all(|c| f(c.get("pierce")) == 0.0));
}
