//! Ported from `test/build14631.test.js`: the default build is the live one, and only an explicit `14512` selects the
//! vendored cut. LOCAL INVARIANTS on the card.
//!
//! NOTE: this file should be named `ported_build_default.rs`; it carries that content under a leftover scratch name
//! because the session's shell rules do not allow deleting or renaming a repository file. Rename it before the commit.

mod ported_common;

use dfo_core::blow_outcomes::{blow_fight_tier, tier_means};
use dfo_core::theory::{theory_character, GEAR_CS_LINES};
use ported_common::*;

/// `PLAIN(gear)` (`build14631.test.js`): level 30, no Swing/proficiency/racial damage, roll 100.
fn plain(gear: f64) -> Value {
    let mut ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(29, 100.0)
        .skill(34, 0.0)
        .master_skills(true)
        .mastered(&[29.0])
        .online(true)
        .sim(Some(weapon(120.0, 1.0, 1.0)));
    let mut mods = ch.get("_mods").get("skills").clone();
    mods.set("29", n(gear));
    ch.set(
        "_mods",
        obj([("stats", obj([])), ("skills", mods), ("statMax", obj([]))]),
    );
    ch
}

/// `ROLL_100()`: the steel longsword's roll pinned at 100.
fn roll_100() -> Value {
    let mut w = dfo_core::model_blow::weapon_of(&weapon(120.0, 1.0, 1.0), false);
    w.set("min", n(100.0));
    w.set("max", n(100.0));
    w
}

/// The shipped build's stock legal gear at the Dai-katana (`legalGear(123)`).
fn legal_gear_123() -> Value {
    let book = book();
    let mut profiles = dfo_core::maxprofile::Profiles::new(&book);
    profiles
        .legal_gear(&n(123.0), &obj([]))
        .expect("the legal frontier")
}

#[test]
fn the_default_is_the_live_build_and_only_an_explicit_14512_selects_the_cut() {
    let ch = theory_character(&obj([
        ("gearLB", n(250.0)),
        ("gearCS", n(370.0)),
        ("damagePct", n(25.0)),
    ]))
    .expect("the geared theory character");
    let args = obj([
        ("target", reference_foe(45.0, "tough")),
        ("core", s("overhaul")),
        ("rri", b(true)),
    ]);
    let plain = analyze(&ch, &args).to_value();
    let mut live_args = args.clone();
    live_args.set("gameBuild", s("14631"));
    let live = analyze(&ch, &live_args).to_value();
    let mut cut_args = args.clone();
    cut_args.set("gameBuild", s("14512"));
    let cut = analyze(&ch, &cut_args).to_value();
    assert_eq!(plain, live, "no --game-build is the live build");
    assert_ne!(plain, cut, "and it is not the cut");
    assert!(
        cut.get("damage").get("parts").get("gearAdd").is_nullish(),
        "14512 has no flat-add field at all"
    );
    assert_eq!(
        f(cut.get("damage").get("parts").get("mastery")),
        150.0,
        "the 14512 gear percent is untouched (40 climb + 110 gear)"
    );
    // The live build: the percent is the climb alone and the flat add is on the roll.
    assert_eq!(f(live.get("damage").get("parts").get("mastery")), 40.0);
    let add = live.get("damage").get("parts").get("gearAdd");
    assert_eq!(
        [f(add.get("lo")), f(add.get("hi")), f(add.get("mean"))],
        [25.0, 50.0, 37.5]
    );
}

#[test]
fn an_unknown_game_build_prices_as_the_live_build() {
    let ch = theory_character(&obj([("gearLB", n(250.0)), ("gearCS", n(370.0))]))
        .expect("the theory character");
    let args = obj([
        ("target", reference_foe(45.0, "tough")),
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("gameBuild", s("14631")),
    ]);
    let live = analyze(&ch, &args).to_value();
    for bogus in ["14630", "1463", "", "14731", "14513"] {
        let mut a = args.clone();
        a.set("gameBuild", s(bogus));
        assert_eq!(
            analyze(&ch, &a).to_value(),
            live,
            "{bogus:?} prices as the live build"
        );
    }
    let mut cut = args.clone();
    cut.set("gameBuild", s("14512"));
    assert_ne!(analyze(&ch, &cut).to_value(), live, "only 14512 opts out");
}

#[test]
fn the_flat_add_is_a_roll_range_and_the_card_carries_its_mean() {
    // ORACLE-DERIVED: the JS card at gear 0 / 250 / 700 (a 100 roll, `gameBuild: '14631'`).
    for (gear, add, avg) in [
        (0.0, None, 100.0),
        (250.0, Some([25.0, 50.0, 37.5]), 137.5),
        (700.0, Some([70.0, 140.0, 105.0]), 205.0),
    ] {
        let ch = plain(gear);
        let r = analyze(
            &ch,
            &obj([
                ("gameBuild", s("14631")),
                ("swing", s("StrikeLeft")),
                ("target", reference_foe(5.0, "tough")),
                ("weapon", roll_100()),
            ]),
        );
        let live = r.to_value();
        let got = live.get("damage").get("parts").get("gearAdd");
        match add {
            Some([lo, hi, mean]) => assert_eq!(
                [f(got.get("lo")), f(got.get("hi")), f(got.get("mean"))],
                [lo, hi, mean],
                "gear {gear} add"
            ),
            None => assert!(got.is_nullish(), "gear {gear}: no add"),
        }
        assert_eq!(
            f(live.get("damage").get("parts").get("mastery")),
            0.0,
            "gear {gear}: the climb alone is 0, the gear is not a percent"
        );
        assert_eq!(f(live.get("damage").get("avg")), avg, "gear {gear} mean");
        // The support is the add's own bounds around the 100 roll.
        let lo = add.map_or(100.0, |a| 100.0 + a[0]);
        let hi = add.map_or(100.0, |a| 100.0 + a[1]);
        assert_eq!(f(live.get("damage").get("min")), lo, "gear {gear} min");
        assert_eq!(f(live.get("damage").get("max")), hi, "gear {gear} max");
    }
    // The guard is the target: a player or a warded body keeps the un-added roll.
    let geared = plain(700.0);
    for (why, target) in [
        ("a player target", {
            let mut t = reference_foe(5.0, "tough");
            t.set("isPlayer", b(true));
            t
        }),
        ("a warded target", {
            let mut t = reference_foe(5.0, "tough");
            t.set("warded", b(true));
            t
        }),
    ] {
        let r = analyze(
            &geared,
            &obj([
                ("gameBuild", s("14631")),
                ("swing", s("StrikeLeft")),
                ("target", target),
                ("weapon", roll_100()),
            ]),
        );
        assert_eq!(f(r.damage.get("avg")), 100.0, "{why} keeps the roll");
    }
}

#[test]
fn the_theory_card_spreads_the_add_and_keeps_the_climb() {
    // ORACLE-DERIVED: `theoryCharacter({gearLB, gearCS: legalGear(123).cs, damagePct})` at 14631. The legal point is
    // 320 / 282 / 38%, which is also pinned in `tests/planners.rs`.
    let g = legal_gear_123();
    assert_eq!(
        [f(g.get("lb")), f(g.get("cs")), f(g.get("dmg"))],
        [320.0, 282.0, 38.0],
        "the legal frontier at 123"
    );
    let cs = f(g.get("cs"));
    let dmg = f(g.get("dmg"));
    let at = |gear: f64| {
        theory_character(&obj([
            ("gearLB", n(gear)),
            ("gearCS", n(cs)),
            ("damagePct", n(dmg)),
        ]))
        .expect("the theory character")
    };
    let card = |ch: &Value| {
        analyze(
            ch,
            &obj([
                ("gameBuild", s("14631")),
                ("target", reference_foe(45.0, "tough")),
                ("core", s("overhaul")),
                ("rri", b(true)),
            ]),
        )
        .to_value()
    };
    assert!(
        card(&at(0.0))
            .get("damage")
            .get("parts")
            .get("gearAdd")
            .is_nullish(),
        "no gear, no add"
    );
    for (gear, add, mastery, avg) in [
        (250.0, [25.0, 50.0, 37.5], 40.0, 135.93233618233617),
        (700.0, [70.0, 140.0, 105.0], 40.0, 266.31768388106417),
    ] {
        let live = card(&at(gear));
        let got = live.get("damage").get("parts").get("gearAdd");
        assert_eq!(
            [f(got.get("lo")), f(got.get("hi")), f(got.get("mean"))],
            add,
            "gear {gear} add"
        );
        assert_eq!(
            f(live.get("damage").get("parts").get("mastery")),
            mastery,
            "gear {gear}: the 535-point drive buys no percent"
        );
        assert!(
            near_eps(f(live.get("damage").get("avg")), avg, 1e-9),
            "gear {gear} mean {}",
            f(live.get("damage").get("avg"))
        );
    }
    // The rolled-line count is the live geometry, unchanged by the 14631 add.
    assert_eq!(GEAR_CS_LINES, 18.0);
}

#[test]
fn the_card_equals_the_tier_under_a_binding_cap() {
    // ORACLE-DERIVED: `theoryCharacter({gearLB: 535, ...})` against `bossTarget({level: 45, health: 4000,
    // traits: ['curbing']})` at gameBuild 14631. The 535-gear Dai-katana's blows straddle the 200 cap, so the capped mean
    // is the exhaustive joint enumeration's, not a mean-add card's.
    let g = legal_gear_123();
    let ch = theory_character(&obj([
        ("gearLB", n(535.0)),
        ("gearCS", n(f(g.get("cs")))),
        ("damagePct", n(f(g.get("dmg")))),
    ]))
    .expect("the geared theory character");
    let target = dfo_core::analyze::boss_target(&obj([
        ("level", n(45.0)),
        ("health", n(4000.0)),
        ("traits", arr(vec![s("curbing")])),
    ]))
    .expect("the curbing boss");
    let args = obj([
        ("gameBuild", s("14631")),
        ("target", target),
        ("health", n(4000.0)),
        ("traits", arr(vec![s("curbing")])),
    ]);
    let card = analyze(&ch, &args);
    let tier = tier_means(&blow_fight_tier(&ch, &args).expect("a tier"));
    assert_eq!(card.cap, 200.0, "curbing 4000 -> a 200 cap");
    assert!(
        card.capped_per_swing < card.per_swing,
        "the cap binds: {} vs {}",
        card.capped_per_swing,
        card.per_swing
    );
    assert!(
        near_eps(card.per_swing, tier.per_swing, 1e-9),
        "perSwing {} vs {}",
        card.per_swing,
        tier.per_swing
    );
    assert!(
        near_eps(card.capped_per_swing, tier.capped_per_swing, 1e-9),
        "capped {} vs {}",
        card.capped_per_swing,
        tier.capped_per_swing
    );
    // The exact capped mean, and the support the cap sits inside.
    assert!(
        near_eps(card.capped_per_swing, 194.0, 1e-9),
        "capped {}",
        card.capped_per_swing
    );
    assert!(
        card.damage.get("min").to_number() < card.cap
            && card.cap < card.damage.get("max").to_number(),
        "cap {} inside {}..{}",
        card.cap,
        f(card.damage.get("min")),
        f(card.damage.get("max"))
    );
    assert_eq!(f(card.damage.get("min")), 148.0);
    assert_eq!(f(card.damage.get("max")), 298.0);
    // The reviewer's fixture: curbing at 200 HP is a 10 cap, under every blow, so the claim is 10 x the hit chance.
    let tiny_target = dfo_core::analyze::boss_target(&obj([
        ("level", n(45.0)),
        ("health", n(200.0)),
        ("traits", arr(vec![s("curbing")])),
    ]))
    .expect("the small curbing boss");
    let tiny = analyze(
        &ch,
        &obj([
            ("gameBuild", s("14631")),
            ("target", tiny_target),
            ("health", n(200.0)),
            ("traits", arr(vec![s("curbing")])),
        ]),
    );
    assert_eq!(tiny.cap, 10.0);
    let hit = f(tiny.hit.get("hit"));
    assert!(
        near_eps(tiny.capped_per_swing, 10.0 * hit, 1e-9),
        "capped {} vs 10 x {hit}",
        tiny.capped_per_swing,
    );
}

#[test]
fn a_hit_cap_inside_the_spread_clips_per_blow_on_card_and_tier() {
    // ORACLE-DERIVED: the real longsword's roll at 700 gear is 72..156 under 14631, so a 115 cap trims only part of
    // the spread. Exact exhaustive capped mean: 102.32361502347419.
    let ch = plain(700.0);
    let mut target = reference_foe(5.0, "tough");
    target.set("hitCap", n(115.0));
    let args = obj([
        ("gameBuild", s("14631")),
        ("target", target),
        ("swing", s("StrikeLeft")),
        (
            "weapon",
            dfo_core::model_blow::weapon_of(&weapon(120.0, 1.0, 1.0), false),
        ),
    ]);
    let r = analyze(&ch, &args);
    let tier = tier_means(&blow_fight_tier(&ch, &args).expect("a tier"));
    assert_eq!(r.cap, 115.0);
    assert!(
        r.damage.get("min").to_number() < r.cap && r.cap < r.damage.get("max").to_number(),
        "115 inside {}..{}",
        f(r.damage.get("min")),
        f(r.damage.get("max"))
    );
    assert_eq!(f(r.damage.get("min")), 72.0);
    assert_eq!(f(r.damage.get("max")), 156.0);
    assert!(r.capped_per_swing < r.per_swing);
    assert!(
        near_eps(r.capped_per_swing, tier.capped_per_swing, 1e-9),
        "card == tier"
    );
    assert!(near_eps(r.per_swing, tier.per_swing, 1e-9), "uncapped");
    assert!(
        near_eps(r.capped_per_swing, 102.32361502347419, 1e-9),
        "the enumerated capped mean: {}",
        r.capped_per_swing
    );
    // The cut enumerates too, and its spread sits under the cap, so nothing clips there.
    let mut cut_args = args.clone();
    cut_args.set("gameBuild", s("14512"));
    let cut = analyze(&ch, &cut_args);
    assert!(
        near_eps(cut.capped_per_swing, cut.per_swing, 1e-9),
        "14512 capped {} perSwing {}",
        cut.capped_per_swing,
        cut.per_swing
    );
    assert!(near_eps(cut.capped_per_swing, 35.17866666666667, 1e-9));
}

#[test]
fn the_fight_tiers_support_is_the_add_support_and_the_hand_bands_keep_it() {
    // ORACLE-DERIVED: the 70..140 add under a 100 roll spans 170..240, and the card reports the same bounds.
    let ch = plain(700.0);
    let tier = blow_fight_tier(
        &ch,
        &obj([
            ("gameBuild", s("14631")),
            ("target", reference_foe(5.0, "tough")),
            ("weapon", roll_100()),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .expect("a tier");
    let blows: Vec<f64> = tier
        .outcomes
        .iter()
        .filter(|o| o.hit)
        .map(|o| o.blow)
        .collect();
    assert!(!blows.is_empty(), "the tier must land blows");
    let low = blows.iter().copied().fold(f64::INFINITY, f64::min);
    let high = blows.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(low, 170.0, "roll 100 + lo 70");
    assert_eq!(high, 240.0, "roll 100 + hi 140");
    let card = analyze(
        &ch,
        &obj([
            ("gameBuild", s("14631")),
            ("swing", s("StrikeLeft")),
            ("target", reference_foe(5.0, "tough")),
            ("weapon", roll_100()),
        ]),
    );
    assert_eq!(f(card.damage.get("min")), low);
    assert_eq!(f(card.damage.get("max")), high);
    // A bow's pull and the off hand's share act on every blow, so both keep the full integer add.
    let bow = analyze(
        &ch,
        &obj([
            ("gameBuild", s("14631")),
            ("target", reference_foe(5.0, "tough")),
            (
                "weapon",
                dfo_core::model_blow::weapon_of(&weapon(129.0, 1.0, 1.0), false),
            ),
            ("swing", s("StrikeDown")),
        ]),
    );
    let rolls = bow.damage.get("plainRolls").items();
    assert!(rolls.len() > 1, "the bow enumerates every integer add");
    let distinct: std::collections::BTreeSet<String> =
        rolls.iter().map(|v| v.to_js_string()).collect();
    assert!(distinct.len() > 1, "the pull keeps the widened band");
    assert!(
        bow.damage.get("critMax").to_number() >= bow.damage.get("max").to_number(),
        "critMax {} >= max {}",
        f(bow.damage.get("critMax")),
        f(bow.damage.get("max"))
    );
    let off = analyze(
        &ch,
        &obj([
            ("gameBuild", s("14631")),
            ("target", reference_foe(5.0, "tough")),
            ("weapon", roll_100()),
            ("swing", s("StrikeLeft")),
            ("offHand", b(true)),
        ]),
    );
    let (omin, omax) = (f(off.damage.get("min")), f(off.damage.get("max")));
    assert!(omax - omin > 0.0, "off hand band {omin}..{omax}");
    assert_eq!((omin, omax), (136.0, 192.0), "the JS off-hand band");
    assert!(
        omax <= 0.8 * 240.0 + 0.2 * 170.0,
        "the off-hand share is applied per blow, inside the support"
    );
}
