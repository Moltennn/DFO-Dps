//! Ported from `test/lootCarry.test.js` §247-270: `carry:false` preserves the pre-change seeded floor stream (the literal
//! captured before the carry change), and `carry:true` (the default) differs from it.
//!
//! LOCAL INVARIANT on the recorded seeded stream. The reference compared against `LITERAL` (a run captured before the change);
//! the same literal is reproduced here (printed by the reference at `last-js`).

mod ported_common;

use dfo_core::simulate_fight::simulate_fight;
use ported_common::*;

#[test]
fn explicit_carry_false_preserves_the_original_seeded_floor_stream() {
    // ORACLE-DERIVED: seed 119 (0x77), a 25% humanoid slayer line, health 5000: ttk 269.4661224489796, 295 blows,
    // 5017 damage, no echo; the default carry differs from it and equals an explicit carry:true.
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "affixes",
        arr(vec![obj([
            ("id", s("slayer")),
            ("param", s("humanoid")),
            ("value", n(25.0)),
        ])]),
    );
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0)
        .sim(Some(item.clone()));
    let mut target = reference_foe(30.0, "tough");
    target.set("group", s("humanoid"));
    let args = obj([
        ("target", target),
        ("health", n(5000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(0x77 as f64)),
        ("trace", b(true)),
    ]);
    let compact = |carry: Option<bool>| {
        let mut a = args.clone();
        if let Some(c) = carry {
            a.set("carry", b(c));
        }
        let r = simulate_fight(&ch, &a, &book()).expect("a fight");
        obj([
            ("seed", r.get("seed").clone()),
            ("ttk", r.get("ttk").clone()),
            ("kills", r.get("kill").clone()),
            ("blows", r.get("blows").clone()),
            ("damageDealt", r.get("damageDealt").clone()),
            ("meleeDamage", r.get("meleeDamage").clone()),
            ("echoDamage", r.get("echoDamage").clone()),
        ])
    };
    let off = compact(Some(false));
    let literal = obj([
        ("seed", n(119.0)),
        ("ttk", n(269.4661224489796)),
        ("kills", b(true)),
        ("blows", n(295.0)),
        ("damageDealt", n(5017.0)),
        ("meleeDamage", n(5017.0)),
        ("echoDamage", n(0.0)),
    ]);
    assert_eq!(off, literal, "carry:false is the recorded floor stream");
    let on = compact(None);
    let on_true = compact(Some(true));
    assert_eq!(on, on_true, "the default is carry:true");
    assert_ne!(on, literal, "carry moves the stream");
    // The exact carry-on card, so the port's own stream is pinned too.
    assert_eq!(f(on.get("ttk")), 265.8048979591837);
    assert_eq!(f(on.get("blows")), 291.0);
    assert_eq!(f(on.get("damageDealt")), 5007.0);
}

#[test]
fn the_carried_firmament_mean_converges_to_the_exact_share() {
    // ORACLE-DERIVED (lootCarry 3b): over ~19,000 positive bases under a 30% Firmament blow, the carried stream's mean is
    // within 1/n of the exact share (116.96505473045892 vs 116.96505986946893) and the floor stream is lower
    // (116.52094146667352). The stream here is the port's LCG; the property, not the sample, is what the JS pins.
    use dfo_core::model_blow::{create_carry_state, weapon_blow, weapon_of, Carry};
    let tgt = reference_foe(30.0, "tough");
    let item = weapon(121.0, 9.0, 1.0);
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(34, 0.0)
        .sim(Some(item.clone()));
    let w = weapon_of(&item, false);
    let target = dfo_core::blow_outcomes::defence_target(&tgt);
    let mut g = lcg(0x9004);
    let bases: Vec<f64> = (0..20000)
        .map(|i| {
            if i % 37 == 0 {
                0.0
            } else {
                60.0 + (g() * 61.0).floor()
            }
        })
        .filter(|b| *b > 0.0)
        .collect();
    let mut state = create_carry_state();
    let mut carried = 0.0;
    let mut floor = 0.0;
    let mut exact = 0.0;
    for b in &bases {
        let mut carry = Carry {
            state: Some(&mut state),
            weapon_key: 1,
            loot_key: 1,
        };
        carried += weapon_blow(
            &ch,
            &w,
            *b,
            Some(&target),
            &obj([("firmamentDamagePct", n(30.0))]),
            &mut carry,
        );
        let mut none = Carry::default();
        floor += weapon_blow(
            &ch,
            &w,
            *b,
            Some(&target),
            &obj([("firmamentDamagePct", n(30.0))]),
            &mut none,
        );
        exact += b + (b * 30.0) / 100.0;
    }
    let n = bases.len() as f64;
    assert!(
        (carried / n - exact / n).abs() < 1.0 / n,
        "Firmament carried mean is the exact share"
    );
    assert!(
        carried > floor + 0.3 * n,
        "the floor stream is lower: {carried} vs {floor}"
    );
}

#[test]
fn the_estimate_path_is_untouched_and_consumes_no_remainder() {
    // ORACLE-DERIVED (lootCarry 4): `carried: true` takes the exact share (100 + 25% = 125); a supplied carry state is
    // ignored (nothing is written); and the card floors (perSwing < carriedPerSwing).
    use dfo_core::model_blow::{create_carry_state, weapon_blow, weapon_of, Carry};
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "affixes",
        arr(vec![obj([
            ("id", s("slayer")),
            ("param", s("humanoid")),
            ("value", n(25.0)),
        ])]),
    );
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(34, 0.0)
        .sim(Some(item.clone()));
    let w = weapon_of(&item, false);
    let mut tgt = reference_foe(30.0, "tough");
    tgt.set("group", s("humanoid"));
    let target = dfo_core::blow_outcomes::defence_target(&tgt);
    let mut state = create_carry_state();
    let estimate = weapon_blow(
        &ch,
        &w,
        100.0,
        Some(&target),
        &obj([("carried", b(true))]),
        &mut Carry {
            state: Some(&mut state),
            weapon_key: 1,
            loot_key: 1,
        },
    );
    assert!(near_eps(estimate, 125.0, 1e-12), "{estimate}");
    assert!(state.is_empty(), "the estimate pass writes nothing");
    let card = analyze(
        &ch,
        &obj([
            ("target", tgt),
            ("core", s("overhaul")),
            ("weapon", w),
            ("swing", s("StrikeLeft")),
        ]),
    );
    assert!(
        card.per_swing < card.totals.carried_per_swing,
        "the card floors ({} < {})",
        card.per_swing,
        card.totals.carried_per_swing
    );
}

#[test]
fn a_base_zero_blow_takes_no_elemental_flat_under_carry() {
    // ORACLE-DERIVED (lootCarry 8): a landed atom whose pre-percentage base is 0 has blow 0 both floored and carried -
    // a 0 card never becomes a positive elemental blow.
    use dfo_core::blow_outcomes::blow_fight_tier;
    use dfo_core::model_blow::{create_carry_state, weapon_of, Carry};
    let mut item = weapon(121.0, 0.0, 1.0);
    item.set(
        "affixes",
        arr(vec![obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(10.0)),
        ])]),
    );
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 0.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(34, 0.0)
        .sim(Some(item.clone()));
    let tier = blow_fight_tier(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(5000.0)),
            ("healthShare", n(0.75)),
            ("weapon", weapon_of(&item, false)),
            ("carry", b(true)),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .expect("a tier");
    let zeros: Vec<_> = tier
        .outcomes
        .iter()
        .filter(|o| o.hit && o.blow_base == Some(0.0))
        .collect();
    assert!(
        !zeros.is_empty(),
        "the fixture produces a landed atom with a pre-percentage base of 0"
    );
    let resolve = tier.carry_resolve.as_ref().expect("a carry resolve");
    for atom in zeros {
        assert_eq!(
            atom.blow, 0.0,
            "the enumerated outcome of a base-0 blow is 0"
        );
        let mut state = create_carry_state();
        let carried = resolve.resolve(
            atom,
            &mut Carry {
                state: Some(&mut state),
                weapon_key: 1,
                loot_key: 1,
            },
        );
        assert_eq!(
            carried.blow, 0.0,
            "the carried outcome of a base-0 blow stays 0"
        );
    }
}
