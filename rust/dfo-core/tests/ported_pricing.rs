//! Ported from `test/pricing.test.js` and `test/crossSystem.test.js` 119-122: pricing is the one damage calculation, so
//! `with(edit)` at no change is the base card, the audited pair/dual/backstab figures hold, and a `powerDps` that
//! changes nothing is the base carried figure.
//!
//! LOCAL INVARIANTS on known values. The audited figures (499.89, 1016.39, 891.74) are the vendored cut's at
//! `gameBuild: '14512'`; every literal here was printed by the JavaScript while `test/` still existed
//! (`node /tmp/opencode/forge/pricing.mjs` against `src/maxprofile.js` and `src/model.js`).

mod ported_common;

use dfo_core::analyze::analyze_with;
use dfo_core::imprints::power_dps;
use dfo_core::maxprofile::Profiles;
use ported_common::*;

fn opts() -> Value {
    obj([
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("healthShare", n(1.0)),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("swing", s("StrikeLeft")),
        ("gameBuild", s("14512")),
    ])
}

fn analysis_args(template: f64) -> Value {
    let gate = gate_target(45.0);
    let mut a = opts();
    a.set("target", gate.clone());
    a.set("health", gate.get("maxHealth").clone());
    a.set("pair", b(template == 562.0));
    a
}

fn max_character(template: f64) -> Value {
    let book = book();
    let mut profiles = Profiles::new(&book);
    profiles
        .max_character(&n(template), &obj([("gameBuild", s("14512"))]))
        .expect("a max character")
}

/// The `maxCharacter(121, { gameBuild: '14512' })` dual build.
fn dual_character() -> Value {
    let mut ch = max_character(121.0);
    ch.set("_dual", b(true));
    let mut off = ch.get("weapon").clone();
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch
}

/// The six identities `pricing.test.js` asserts at no change.
const KEYS: [&str; 6] = [
    "perSwing",
    "cappedPerSwing",
    "dps",
    "cappedDps",
    "cappedDpsMin",
    "cappedDpsMax",
];

fn same_keys(a: &Value, b: &Value) -> bool {
    KEYS.iter().all(|k| a.get(k) == b.get(k))
}

#[test]
fn no_change_pricing_is_the_canonical_analysis_for_every_configuration() {
    // ORACLE-DERIVED: an empty edit, loot 0 and Potent Vs 0 all equal the base on the six figures, for every config.
    let configs: [(f64, bool, bool, f64); 5] = [
        (121.0, false, false, 0.0), // one-handed
        (123.0, false, false, 0.0), // two-handed
        (562.0, true, false, 0.0),  // pair
        (121.0, false, true, 0.0),  // dual
        (121.0, false, false, 1.0), // backstab uptime 1
    ];
    for (template, pair, dual, backstab) in configs {
        let ch = if dual {
            dual_character()
        } else {
            max_character(template)
        };
        let mut args = analysis_args(template);
        if dual {
            args.set("dual", b(true));
        }
        if backstab > 0.0 {
            args.set("backstabUptime", n(backstab));
        }
        let base = analyze(&ch, &args).to_value();
        if pair {
            assert!(base.get("pair").truthy(), "really a pair");
        }
        if dual {
            assert!(base.get("dual").truthy(), "really dual");
        }
        for edit in [
            obj([]),
            obj([("loot", obj([("pct", n(0.0)), ("flat", n(0.0))]))]),
            obj([("potentVs", n(0.0))]),
        ] {
            let again = analyze_with(&ch, &args, &edit, &book()).to_value();
            assert!(
                same_keys(&again, &base),
                "{template} {pair} {dual} {backstab}: {:?} moves a figure",
                edit
            );
        }
        // A priced power that changes nothing prices at the base, capped and uncapped.
        for kind in ["chain", "quake", "conduit", "siphon", "surge"] {
            let power = obj([("kind", s(kind))]);
            assert_eq!(
                power_dps(&power, &ch, &args, true, true, &book()),
                f(base.get("carriedCappedDps")),
                "{template}: {kind} capped"
            );
            assert_eq!(
                power_dps(&power, &ch, &args, false, false, &book()),
                f(base.get("carriedDps")),
                "{template}: {kind} uncapped"
            );
        }
        assert_eq!(
            power_dps(
                &obj([("kind", s("bane")), ("pct", n(50.0))]),
                &ch,
                &args,
                false,
                true,
                &book()
            ),
            f(base.get("carriedCappedDps")),
            "{template}: an untriggered power is the base"
        );
    }
}

#[test]
fn the_audited_pair_dual_and_backstab_figures_hold_at_the_cut() {
    // ORACLE-DERIVED: pair 499.89, dual 1016.39, backstab 891.74 capped; the backstab flat 8 leaves the capped figure
    // (saturated at the 600 cap) and raises the uncapped one; the backstab multiplier is x3.
    let pair = analyze(&max_character(562.0), &analysis_args(562.0)).to_value();
    assert!(near_eps(f(pair.get("cappedDps")), 499.89, 0.01));
    let dual = analyze(&dual_character(), &{
        let mut a = analysis_args(121.0);
        a.set("dual", b(true));
        a
    })
    .to_value();
    assert!(near_eps(f(dual.get("cappedDps")), 1016.39, 0.01));
    let back_args = {
        let mut a = analysis_args(121.0);
        a.set("backstabUptime", n(1.0));
        a
    };
    let back = analyze(&max_character(121.0), &back_args).to_value();
    assert!(near_eps(f(back.get("cappedDps")), 891.74, 0.01));
    assert_eq!(f(back.get("backstab").get("expectedMult")), 3.0);
    let flat = analyze_with(
        &max_character(121.0),
        &back_args,
        &obj([("loot", obj([("pct", n(0.0)), ("flat", n(8.0))]))]),
        &book(),
    )
    .to_value();
    assert_eq!(
        f(flat.get("cappedDps")),
        f(back.get("cappedDps")),
        "saturated at the cap"
    );
    assert!(f(flat.get("dps")) > f(back.get("dps")));
}

#[test]
fn a_what_if_is_the_same_line_on_the_item_from_the_percentage_and_the_flat() {
    // ORACLE-DERIVED (pricing 2): `with({loot:{pct,flat}})` equals the same affix lines on the weapon, on all eight
    // figures, for one-handed, two-handed and the bow. The lines are a slayer +30% (the top of the band) and an
    // elemental +8, singly and together.
    const LINE_KEYS: [&str; 8] = [
        "perSwing",
        "cappedPerSwing",
        "cappedDps",
        "dps",
        "carriedPerSwing",
        "carriedCappedPerSwing",
        "carriedCappedDps",
        "carriedDps",
    ];
    let gate = gate_target(45.0);
    assert_eq!(gate.get("group"), &s("daedra"));
    for template in [121.0, 123.0, 130.0] {
        let ch = max_character(template);
        let mut base_args = analysis_args(template);
        base_args.set("pair", b(false));
        let base = analyze(&ch, &base_args).to_value();
        let line_item = |lines: Vec<Value>| {
            let mut it = ch.get("weapon").clone();
            let mut affixes: Vec<Value> = it.get("affixes").items().to_vec();
            affixes.extend(lines);
            it.set("affixes", arr(affixes));
            it
        };
        let real = |lines: Vec<Value>| {
            let mut real_ch = ch.clone();
            real_ch.set("weapon", line_item(lines));
            analyze(&real_ch, &base_args).to_value()
        };
        let slayer = || {
            obj([
                ("id", s("slayer")),
                ("param", s("daedra")),
                ("value", n(30.0)),
            ])
        };
        let elemental = || {
            obj([
                ("id", s("elemental")),
                ("param", s("fire")),
                ("value", n(8.0)),
            ])
        };
        for (edit, lines) in [
            (
                obj([("loot", obj([("pct", n(30.0)), ("flat", n(0.0))]))]),
                vec![slayer()],
            ),
            (
                obj([("loot", obj([("pct", n(0.0)), ("flat", n(8.0))]))]),
                vec![elemental()],
            ),
            (
                obj([("loot", obj([("pct", n(30.0)), ("flat", n(6.0))]))]),
                vec![
                    slayer(),
                    obj([
                        ("id", s("elemental")),
                        ("param", s("fire")),
                        ("value", n(6.0)),
                    ]),
                ],
            ),
        ] {
            let a = analyze_with(&ch, &base_args, &edit, &book()).to_value();
            let b = real(lines);
            for key in LINE_KEYS {
                assert_eq!(
                    a.get(key),
                    b.get(key),
                    "{template}: {edit:?} {key}: {} vs {}",
                    a.get(key).to_js_string(),
                    b.get(key).to_js_string()
                );
            }
            let _ = &base;
        }
    }
}

#[test]
fn in_a_dual_build_a_what_if_rides_the_main_hand_and_a_pair_is_one_item_for_both_guns() {
    // ORACLE-DERIVED (pricing 2b): a dual build's Potent Vs 5 leaves the off-hand card unchanged and raises the main
    // (530.6809375 -> 531.6046875000001). A pair is one item: both guns move, and the pair's per-swing gain is the
    // mean of the two hands' gains; the DPS gain is 3.800877… inside (0, aps x 0.5 x (5 + 5x0.8)] and far under 10.
    let dual = analyze(&dual_character(), &{
        let mut a = analysis_args(121.0);
        a.set("dual", b(true));
        a
    })
    .to_value();
    let dual_pv = analyze_with(
        &dual_character(),
        &{
            let mut a = analysis_args(121.0);
            a.set("dual", b(true));
            a
        },
        &obj([("potentVs", n(5.0))]),
        &book(),
    )
    .to_value();
    assert_eq!(
        dual_pv.get("offHand").get("cappedPerSwing"),
        dual.get("offHand").get("cappedPerSwing"),
        "the off hand does not carry it"
    );
    assert!(
        f(dual_pv.get("cappedPerSwing")) > f(dual.get("cappedPerSwing")),
        "the main hand's moves"
    );
    assert!(near_eps(f(dual.get("cappedPerSwing")), 530.6809375, 1e-9));
    assert!(near_eps(
        f(dual_pv.get("cappedPerSwing")),
        531.6046875000001,
        1e-9
    ));

    // The pair: one item for both guns.
    let pair_args = |off_hand: bool| {
        let mut a = analysis_args(562.0);
        a.set("pair", b(false));
        a.set("offHand", b(off_hand));
        a
    };
    let hand = |off_hand: bool| analyze(&max_character(562.0), &pair_args(off_hand)).to_value();
    let m0 = hand(false);
    let o0 = hand(true);
    let m1 = analyze_with(
        &max_character(562.0),
        &pair_args(false),
        &obj([("potentVs", n(5.0))]),
        &book(),
    )
    .to_value();
    let o1 = analyze_with(
        &max_character(562.0),
        &pair_args(true),
        &obj([("potentVs", n(5.0))]),
        &book(),
    )
    .to_value();
    assert!(
        f(m1.get("cappedPerSwing")) > f(m0.get("cappedPerSwing"))
            && f(o1.get("cappedPerSwing")) > f(o0.get("cappedPerSwing")),
        "both hands move"
    );
    let mut pair_args = analysis_args(562.0);
    pair_args.set("pair", b(true));
    let p = analyze(&max_character(562.0), &pair_args).to_value();
    let pp = analyze_with(
        &max_character(562.0),
        &pair_args,
        &obj([("potentVs", n(5.0))]),
        &book(),
    )
    .to_value();
    let mean_gain = ((f(m1.get("cappedPerSwing")) - f(m0.get("cappedPerSwing")))
        + (f(o1.get("cappedPerSwing")) - f(o0.get("cappedPerSwing"))))
        / 2.0;
    assert!(
        near_eps(
            f(pp.get("cappedPerSwing")) - f(p.get("cappedPerSwing")),
            mean_gain,
            1e-9
        ),
        "the pair's gain is the mean of the hands'"
    );
    assert!(f(pp.get("cappedPerSwing")) > f(p.get("cappedPerSwing")));
    let gain = f(pp.get("cappedDps")) - f(p.get("cappedDps"));
    let ceiling = f(p.get("cadence").get("aps")) * 0.5 * (5.0 + 5.0 * 0.8) + 1e-9;
    assert!(gain > 0.0 && gain <= ceiling, "pair Potent Vs gain {gain}");
    assert!(gain < 10.0, "not the +47.5 phantom");
    assert!(near_eps(gain, 3.800877192982398, 1e-9), "gain {gain}");
}

#[test]
fn the_priced_figures_are_the_js_ones_across_the_support_weapon_configs() {
    // ORACLE-DERIVED: the capped DPS of each configuration at the cut.
    for (template, dual, want) in [
        (121.0, false, 857.1897279549721),
        (123.0, false, 818.1208452041785),
        (562.0, false, 499.890350877193),
        (121.0, true, 1016.3917267628207),
    ] {
        let ch = if dual {
            dual_character()
        } else {
            max_character(template)
        };
        let mut args = analysis_args(template);
        if dual {
            args.set("dual", b(true));
        }
        let base = analyze(&ch, &args).to_value();
        assert!(
            near_eps(f(base.get("cappedDps")), want, 1e-9),
            "{template} dual {dual}: {}",
            f(base.get("cappedDps"))
        );
    }
    let back_args = {
        let mut a = analysis_args(121.0);
        a.set("backstabUptime", n(1.0));
        a
    };
    let back = analyze(&max_character(121.0), &back_args).to_value();
    assert!(near_eps(f(back.get("cappedDps")), 891.7448405253284, 1e-9));
}
