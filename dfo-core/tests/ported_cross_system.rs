//! Ported from `test/crossSystem.test.js` §100-166 (the local halves of D and E): the Pistolet pair composes its two hands
//! (the pair's capped blow is their mean), and in a dual build the imprint rides the main hand only while Potent Vs still
//! prices under a backstab. Every literal was printed by the JavaScript (`node /tmp/opencode/forge/cross.mjs`).
//!
//! A, B and C are lost: their assertions compare a sampled upstream mean (the vendored game's whole blow after its host
//! steps), so there is no local expectation to pin.

mod ported_common;

use dfo_core::analyze::{analyze, analyze_with};
use ported_common::*;

fn pistol_desc() -> Desc {
    // D's Shadowdancer-less build: level 30, the gun's own skill and Two-Handed/Athletics at 150, Luck 50.
    Desc::new()
        .level(30.0)
        .race(1.0)
        .stat("strength", 70.0)
        .stat("agility", 80.0)
        .stat("speed", 80.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(33, 150.0)
        .skill(34, 30.0)
}

fn pistol_args(off_hand: bool, pair: bool) -> Value {
    let mut t =
        dfo_core::analyze::boss_target(&obj([("mobileType", n(31.0))])).expect("the stand-in");
    t.set("bossTraits", arr(vec![s("stoneskin"), s("spellproof")]));
    t.set("hitCap", n(30.0));
    let mut a = obj([
        ("target", t),
        ("core", s("overhaul")),
        ("swing", s("StrikeLeft")),
    ]);
    a.set("offHand", b(off_hand));
    a.set("pair", b(pair));
    a
}

#[test]
fn the_pistolet_pair_is_the_mean_of_its_two_hands() {
    // ORACLE-DERIVED (crossSystem D): with the same gun in both hands, the loot line + flat + Potent Vs 5 price the main
    // hand at 28.874124999999996 and the off at 25.965488333333333; the pair is their mean, 27.419806666666666 exactly.
    let item = weapon(562.0, 9.0, 1.0);
    let ch = pistol_desc().sim(Some(item.clone()));
    let priced = |off_hand: bool, pair: bool| {
        let mut args = pistol_args(off_hand, pair);
        args.set("weapon", dfo_core::model_blow::weapon_of(&item, false));
        analyze_with(
            &ch,
            &args,
            &obj([
                ("loot", obj([("pct", n(30.0)), ("flat", n(8.0))])),
                ("potentVs", n(5.0)),
            ]),
            &book(),
        )
    };
    let main = priced(false, false);
    let off = priced(true, false);
    assert!(near_eps(main.capped_per_swing, 28.874124999999996, 1e-9));
    assert!(near_eps(off.capped_per_swing, 25.965488333333333, 1e-9));
    let pair = priced(false, true);
    assert_eq!(pair.to_value().get("pair"), &b(true));
    assert!(near_eps(pair.capped_per_swing, 27.419806666666666, 1e-9));
    assert!(near_eps(
        pair.capped_per_swing,
        (main.capped_per_swing + off.capped_per_swing) / 2.0,
        1e-9
    ));
}

#[test]
fn in_a_dual_build_the_imprint_rides_the_main_hand_and_potent_vs_prices_under_a_backstab() {
    // ORACLE-DERIVED (crossSystem E): the imprint on the main hand prices it 11.37325 while the off-hand card is unchanged
    // (7.143357142857143 with or without the imprint); the dual swing with it is 9.258303571428572 and without it
    // 8.02640357142857. Under a backstab (uptime 1) Potent Vs 5 gains 2.0379678571428563 over the plain 16.928925.
    let item = weapon(121.0, 9.0, 1.0);
    let mut ch = Desc::new()
        .level(30.0)
        .race(1.0)
        .stat("strength", 80.0)
        .stat("agility", 80.0)
        .stat("speed", 80.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 150.0)
        .skill(34, 30.0)
        .skill(19, 50.0)
        .sim(Some(item.clone()));
    let off = {
        let mut o = item.clone();
        o.set("equipSlot", n(21.0));
        o
    };
    ch.set("offWeapon", off);
    let args = |dual: bool, extra: Option<(&str, Value)>| {
        let mut t =
            dfo_core::analyze::boss_target(&obj([("mobileType", n(31.0))])).expect("the stand-in");
        t.set("bossTraits", arr(vec![s("bladeturning")]));
        t.set("hitCap", n(30.0));
        let mut a = obj([
            ("target", t),
            ("core", s("overhaul")),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
            ("swing", s("StrikeLeft")),
        ]);
        if dual {
            a.set("dual", b(true));
        }
        if let Some((k, v)) = extra {
            a.set(k, v);
        }
        a
    };
    let loot = obj([("loot", obj([("pct", n(30.0)), ("flat", n(0.0))]))]);
    let dual = analyze(&ch, &args(true, None), &book());
    let dual_priced = analyze_with(&ch, &args(true, None), &loot, &book());
    assert!(near_eps(
        dual_priced.capped_per_swing,
        9.258303571428572,
        1e-9
    ));
    assert!(near_eps(dual.capped_per_swing, 8.02640357142857, 1e-9));
    let off_card = dual_priced
        .to_value()
        .get("offHand")
        .get("cappedPerSwing")
        .clone();
    assert!(near_eps(f(&off_card), 7.143357142857143, 1e-9));
    assert_eq!(
        off_card,
        dual.to_value().get("offHand").get("cappedPerSwing").clone(),
        "the off-hand item carries nothing"
    );
    let main_imprint = analyze_with(&ch, &args(false, None), &loot, &book());
    assert!(near_eps(main_imprint.capped_per_swing, 11.37325, 1e-9));
    // The dual swing is the two hands' mean, computed here from the same card (not only the printed literal).
    let off_priced = f(&off_card);
    assert!(near_eps(
        dual_priced.capped_per_swing,
        (main_imprint.capped_per_swing + off_priced) / 2.0,
        1e-9
    ));
    let plain_main = analyze_with(&ch, &args(false, None), &obj([]), &book());
    assert!(near_eps(
        dual.capped_per_swing,
        (plain_main.capped_per_swing + off_priced) / 2.0,
        1e-9
    ));

    // The backstab: Potent Vs 5 moves the card by 2.0379678571428563, from 16.928925.
    let backstab = analyze(&ch, &args(false, Some(("backstabUptime", n(1.0)))), &book());
    let with_pv = analyze_with(
        &ch,
        &args(false, Some(("backstabUptime", n(1.0)))),
        &obj([("potentVs", n(5.0))]),
        &book(),
    );
    assert!(near_eps(backstab.capped_per_swing, 16.928925, 1e-9));
    assert!(near_eps(
        with_pv.capped_per_swing - backstab.capped_per_swing,
        2.0379678571428563,
        1e-9
    ));
}
