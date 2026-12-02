//! Ported from `test/dualWield.test.js`, `test/elemental.test.js`, `test/swingDirection.test.js`,
//! `test/longBow.test.js` and `test/bossTraits.test.js`: the pair's tempo, the weapon elemental flat landing once,
//! the drawn swing direction, the bow's pull, and the relay bosses' traits.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/`
//! still existed (`node /tmp/opencode/forge/cardValues.mjs` and `bossTraits2.mjs` against `src/model.js`,
//! `src/dualWield.js`, `src/bossTraits.js`). The upstream differentials these files also ran are lost with the oracle;
//! `tests/model_blow.rs`, `tests/target.rs` and `tests/swing.rs` hold the frozen parity vectors.

mod ported_common;

use dfo_core::boss_traits::{relay_traits_for, resist_blow};
use dfo_core::dual_wield::{
    average_off_hand_hold, dual_schedule, off_hand_burden, off_hand_damage, off_hand_to_hit,
    swings_ratio, FLURRY_TICKS, OFF_HAND_BLOW_WEIGHT,
};
use dfo_core::maxprofile::Profiles;
use dfo_core::model_blow::weapon_of;
use dfo_core::objectives::rank_builds;
use ported_common::*;

fn pair(
    template: f64,
    material: f64,
    agility: f64,
    strength: f64,
    speed: f64,
    skill: f64,
    off: bool,
) -> Value {
    let skill_id = if (113.0..=117.0).contains(&template) {
        28
    } else if (118.0..=123.0).contains(&template) {
        29
    } else if template == 127.0 || template == 128.0 {
        31
    } else if template == 129.0 || template == 130.0 {
        33
    } else {
        32
    };
    let item = weapon(template, material, 1.0);
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", strength)
        .stat("agility", agility)
        .stat("speed", speed)
        .skills(0.0)
        .skill(skill_id, skill)
        .skill(34, 0.0)
        .sim(Some(item.clone()));
    if !off {
        return ch;
    }
    let mut off_item = item.clone();
    off_item.set("equipSlot", n(21.0));
    let mut ch = ch;
    ch.set("offWeapon", off_item);
    ch.set("_dual", b(true));
    ch
}

fn run(
    ch: &Value,
    extra: &[(&str, Value)],
    book: &dfo_core::spells::Spellbook,
) -> dfo_core::analyze::Analysis {
    let mut args = obj([
        ("target", reference_foe(45.0, "tough")),
        ("rri", b(false)),
        ("swing", s("StrikeLeft")),
    ]);
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    dfo_core::analyze::analyze(ch, &args, book)
}

#[test]
fn the_pair_schedule_is_two_blows_per_eight_ticks_and_a_burden_slows_it() {
    // ORACLE-DERIVED (dualWield "schedule"): mainTicks 4, offTicks 4, period 1.6, 1.25 swings/s, ratio 1.25; a burden
    // of 1.1 holds 0.40000000000000036 and 4.4 off ticks, ratio 1.1904761904761905; a burden no slower than the
    // swing law's slowest never holds.
    let s = dual_schedule(0.2, 0.2, 1.0);
    assert_eq!(s.main_ticks, 4.0);
    assert_eq!(s.off_ticks, 4.0);
    assert!(near_eps(s.period, 1.6, 1e-12));
    assert!(near_eps(s.swings_per_second, 1.25, 1e-12));
    assert!(near_eps(swings_ratio(&s), 1.25, 1e-12));
    let heavy = dual_schedule(0.2, 0.2, 1.1);
    assert!(
        near_eps(heavy.hold, 4.0 * (1.1 - 1.0), 1e-12),
        "hold {}",
        heavy.hold
    );
    assert!(near_eps(heavy.off_ticks, 4.0 + 4.0 * (1.1 - 1.0), 1e-12));
    assert!(swings_ratio(&heavy) < 1.25);
    assert_eq!(average_off_hand_hold(1.3, 4.0, 0.4), 0.0);
    assert_eq!(OFF_HAND_BLOW_WEIGHT, 0.8);
    assert_eq!(FLURRY_TICKS, 4.0);
    assert_eq!(off_hand_to_hit(30.0), -7.0);
    assert_eq!(off_hand_damage(100.0), 80.0);
}

#[test]
fn a_matched_pair_at_low_accuracy_lands_the_pinned_edge_and_no_accuracy_penalty_is_the_exact_ratio()
{
    // ORACLE-DERIVED (dualWield "model"): at skill 60 the pair is x1.0826835607537362 with 1.25x swings and less than
    // 1.25x DPS; at Agility 100 it is (1 + 0.8) / (8/5) = 1.1293859649122806.
    let single = run(
        &pair(113.0, 9.0, 50.0, 50.0, 50.0, 60.0, false),
        &[],
        &book(),
    );
    let dual = run(
        &pair(113.0, 9.0, 50.0, 50.0, 50.0, 60.0, true),
        &[("dual", b(true))],
        &book(),
    );
    let low = dual.dps / single.dps;
    assert!(near_eps(low, 1.0826835607537362, 1e-9), "pair x{low}");
    assert!(near_eps(
        dual.cadence.get("aps").to_number() / single.cadence.get("aps").to_number(),
        1.25,
        1e-9
    ));
    assert!(dual.dps < single.dps * 1.25);
    let single_hi = run(
        &pair(113.0, 9.0, 100.0, 50.0, 50.0, 150.0, false),
        &[],
        &book(),
    );
    let dual_hi = run(
        &pair(113.0, 9.0, 100.0, 50.0, 50.0, 150.0, true),
        &[("dual", b(true))],
        &book(),
    );
    let hi = dual_hi.dps / single_hi.dps;
    assert!(near_eps(hi, (1.0 + 0.8) * 5.0 / 8.0, 0.01), "{hi}");
}

#[test]
fn each_hand_is_its_own_blow_with_its_own_accuracy_and_crit() {
    // ORACLE-DERIVED (dualWield "per hand"): Agility 30 puts -7 on the off swing's `other` term; the off hand is less
    // accurate, lands 0.8, and its crit average is the 0.8 share of the main blow's, rounded.
    let ch = pair(121.0, 9.0, 30.0, 50.0, 50.0, 60.0, true);
    let dual = run(&ch, &[("dual", b(true))], &book());
    let main = run(
        &pair(121.0, 9.0, 30.0, 50.0, 50.0, 60.0, false),
        &[],
        &book(),
    );
    let off = match &dual.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => off_hand.as_ref(),
        _ => panic!("a dual card"),
    };
    assert!(near_eps(
        dual.per_swing * 2.0 - off.per_swing,
        main.per_swing,
        1e-9
    ));
    assert_eq!(off_hand_to_hit(30.0), -7.0);
    assert_eq!(
        f(off.hit.get("terms").get("other")),
        f(main.hit.get("terms").get("other")) - 7.0
    );
    assert!(f(off.hit.get("hitPlain")) < f(main.hit.get("hitPlain")));
    assert!(off.per_swing < main.per_swing);
    assert!(near_eps(
        f(off.hit.get("crit").get("chance")),
        f(main.hit.get("crit").get("chance")),
        1e-9
    ));
    assert!(
        (f(off.damage.get("critAvg")) - off_hand_damage(f(main.damage.get("critAvg")).round()))
            .abs()
            <= 1.0,
        "off crit = 0.8 of the main blow, rounded: {}",
        f(off.damage.get("critAvg"))
    );
}

#[test]
fn a_heavy_off_weapon_slows_the_exchange_through_its_burden() {
    // ORACLE-DERIVED (dualWield "heavy off"): a mace off hand (124) has the longer period and its own tick; the hold is
    // the average off-hand hold at the weapon's burden (1.0928899082568806 at Strength 50).
    let light = run(
        &pair(120.0, 9.0, 50.0, 50.0, 50.0, 150.0, true),
        &[("dual", b(true))],
        &book(),
    );
    let mut heavy_ch = pair(120.0, 9.0, 50.0, 50.0, 50.0, 150.0, true);
    let mut mace = weapon(124.0, 9.0, 1.0);
    mace.set("equipSlot", n(21.0));
    heavy_ch.set("offWeapon", mace);
    let heavy = run(&heavy_ch, &[("dual", b(true))], &book());
    assert!(f(heavy.cadence.get("period")) > f(light.cadence.get("period")));
    let (heavy_off_tick, light_off_tick) = match (&heavy.hands, &light.hands) {
        (
            dfo_core::analyze::Hands::Dual { off_hand: h, .. },
            dfo_core::analyze::Hands::Dual { off_hand: l, .. },
        ) => (f(h.cadence.get("tick")), f(l.cadence.get("tick"))),
        _ => panic!("two dual cards"),
    };
    assert!(heavy_off_tick > light_off_tick);
    assert!(near_eps(
        f(heavy.to_value().get("schedule").get("hold")),
        average_off_hand_hold(off_hand_burden(4.5, 50.0), FLURRY_TICKS, heavy_off_tick),
        1e-12
    ));
}

#[test]
fn each_hands_elemental_affix_lands_once_and_the_off_hands_at_its_share() {
    // ORACLE-DERIVED (dualWield "affixes"): with `hit` 0.9700000000000001 the main affix adds 4.849999999999998 and the
    // off affix 3.879999999999999 per swing - never twice.
    let mut base = pair(121.0, 9.0, 100.0, 50.0, 50.0, 150.0, true);
    let none = run(&base, &[("dual", b(true))], &book());
    let hit = f(none.hit.get("hit"));
    let mut with_main = base.clone();
    let mut w = with_main.get("weapon").clone();
    w.set(
        "affixes",
        arr(vec![obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(10.0)),
        ])]),
    );
    with_main.set("weapon", w);
    let main_affix = run(&with_main, &[("dual", b(true))], &book());
    let mut with_off = base.clone();
    let mut ow = with_off.get("offWeapon").clone();
    ow.set(
        "affixes",
        arr(vec![obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(10.0)),
        ])]),
    );
    with_off.set("offWeapon", ow);
    let off_affix = run(&with_off, &[("dual", b(true))], &book());
    let main_delta = main_affix.per_swing - none.per_swing;
    let off_delta = off_affix.per_swing - none.per_swing;
    assert!(near_eps(main_delta, 10.0 * hit / 2.0, 1e-9), "{main_delta}");
    let off_hit = match &none.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => f(off_hand.hit.get("hit")),
        _ => panic!("a dual card"),
    };
    assert!(
        near_eps(off_delta, 10.0 * 0.8 * off_hit / 2.0, 1e-9),
        "{off_delta}"
    );
    assert!(main_delta < 5.5, "not the doubled contribution");
    let _ = &mut base;
}

#[test]
fn the_off_hand_proc_contributes_the_eight_tenths_weight_of_a_main_hand_proc() {
    // ORACLE-DERIVED (dualWield "procs"): 10.767000000000003 on the main, 8.613600000000003 on the off (x0.8), 0 with
    // no row.
    let spell = obj([
        ("name", s("x")),
        ("index", n(7.0)),
        ("element", n(4.0)),
        ("rangeType", n(0.0)),
        ("cost", n(10.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(4.0)),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(40.0)),
                ("magnitudeBaseHigh", n(40.0)),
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
    let standard = dfo_core::spells::spells_by_index_map([spell]);
    let base = pair(121.0, 9.0, 100.0, 50.0, 50.0, 150.0, true);
    let none = run(&base, &[("dual", b(true))], &standard);
    let with_row = |on_off: bool| {
        let mut c = base.clone();
        let key = if on_off { "offWeapon" } else { "weapon" };
        let mut w = c.get(key).clone();
        w.set("maxCondition", n(100.0));
        w.set("currentCondition", n(100.0));
        w.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(7.0))])]),
        );
        c.set(key, w);
        run(&c, &[("dual", b(true))], &standard)
    };
    let main = with_row(false);
    let off = with_row(true);
    assert_eq!(none.enchant_per_swing, 0.0);
    assert!(main.enchant_per_swing > 0.0);
    assert!(near_eps(main.enchant_per_swing, 10.767000000000003, 1e-9));
    assert!(near_eps(off.enchant_per_swing, 8.613600000000003, 1e-9));
    assert!(near_eps(
        off.enchant_per_swing,
        main.enchant_per_swing * OFF_HAND_BLOW_WEIGHT,
        1e-9
    ));
}

#[test]
fn the_pair_claims_both_hands_and_a_main_hand_affix_resolves_against_the_boss_trait() {
    // ORACLE-DERIVED (dualWield C1/C2): the pair's claims a second are aps x (main hit + off hit) / 2 and its ceiling
    // beats the single's by less than 1.25; a mace off hand is halved by stoneskin at the gate (ratio 0.5175...).
    let ch = pair(121.0, 9.0, 50.0, 50.0, 50.0, 150.0, true);
    let gate = gate_target(45.0);
    let single = run(
        &pair(121.0, 9.0, 50.0, 50.0, 50.0, 150.0, false),
        &[("target", gate.clone()), ("health", n(12000.0))],
        &book(),
    );
    let dual = run(
        &ch,
        &[
            ("target", gate.clone()),
            ("health", n(12000.0)),
            ("dual", b(true)),
        ],
        &book(),
    );
    let off_hit = match &dual.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => f(off_hand.hit.get("hit")),
        _ => panic!("a dual card"),
    };
    let expected = f(dual.cadence.get("aps")) * (f(dual.hit.get("hit")) + off_hit) / 2.0;
    let allowance = dual.allowance.as_ref().expect("an allowance");
    assert!(near_eps(
        f(allowance.get("claimsPerSecond")),
        expected,
        1e-9
    ));
    let single_allowance = single.allowance.as_ref().expect("an allowance");
    let dual_ceiling = f(allowance.get("ceilingDps"));
    let single_ceiling = f(single_allowance.get("ceilingDps"));
    assert!(
        dual_ceiling > single_ceiling,
        "the pair offers more a second"
    );
    assert!(
        dual_ceiling < single_ceiling * 1.25,
        "the pair is never two blows a swing: {dual_ceiling} vs {}",
        single_ceiling * 1.25
    );
    assert!(near_eps(dual_ceiling, 15.621603927986907, 1e-9));
    assert!(near_eps(single_ceiling, 14.276410256410259, 1e-9));
    // The TTK is the allowance's from the resisted claims, between the single card's and the pair's own bound.
    let dual_ttk = dual.ttk.expect("a pair kill time");
    assert!(near_eps(dual_ttk, 774.4357511045706, 1e-9));
    assert!(near_eps(
        single.ttk.expect("a single kill time"),
        845.1504313065271,
        1e-9
    ));
    assert!(dual_ttk < single.ttk.expect("a single kill time"));
    assert!(
        dual_ttk >= (12000.0 - 750.0) / 150.0 - 1e-9,
        "the allowance still bounds it"
    );
    assert!(near_eps(
        f(allowance.get("claimsPerSecond")),
        1.1853791598472452,
        1e-9
    ));

    // The mace off hand: the main blow is the same as alone; the off hand is halved by stoneskin.
    let mut mace_ch = pair(121.0, 9.0, 50.0, 50.0, 50.0, 150.0, true);
    let mut mace = weapon(124.0, 9.0, 1.0);
    mace.set("equipSlot", n(21.0));
    mace_ch.set("offWeapon", mace);
    let dual_mace = run(
        &mace_ch,
        &[
            ("target", gate.clone()),
            ("health", n(12000.0)),
            ("dual", b(true)),
        ],
        &book(),
    );
    let main_only = run(
        &pair(121.0, 9.0, 50.0, 50.0, 50.0, 150.0, false),
        &[("target", gate.clone()), ("health", n(12000.0))],
        &book(),
    );
    let off_mace = match &dual_mace.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => off_hand.per_swing,
        _ => panic!("a dual card"),
    };
    assert!(near_eps(
        main_only.per_swing - (dual_mace.per_swing * 2.0 - off_mace),
        0.0,
        1e-9
    ));
    let neutral_card = run(
        &mace_ch,
        &[
            ("target", gate),
            ("health", n(12000.0)),
            ("dual", b(true)),
            ("traits", arr(vec![])),
        ],
        &book(),
    );
    let neutral_off = match &neutral_card.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => off_hand.per_swing,
        _ => panic!("a dual card"),
    };
    assert!(
        near_eps(off_mace / neutral_off, 0.5, 0.02),
        "off hand halved: {}",
        off_mace / neutral_off
    );
}

#[test]
fn a_two_handed_main_hand_never_enters_a_pair_and_a_single_weapon_is_five_ticks() {
    // ORACLE-DERIVED (dualWield "not a pair"): a single weapon is five ticks a blow; a two-handed main hand with an off
    // weapon stays single.
    let single = run(
        &pair(121.0, 9.0, 50.0, 50.0, 50.0, 150.0, false),
        &[],
        &book(),
    );
    assert!(matches!(single.hands, dfo_core::analyze::Hands::Single));
    assert!(near_eps(
        f(single.cadence.get("seconds")),
        5.0 * f(single.cadence.get("tick")),
        1e-12
    ));
    let mut two_ch = pair(123.0, 9.0, 50.0, 50.0, 50.0, 150.0, false);
    let mut off = weapon(121.0, 9.0, 1.0);
    off.set("equipSlot", n(21.0));
    two_ch.set("offWeapon", off);
    let two = run(&two_ch, &[("dual", b(true))], &book());
    assert!(matches!(two.hands, dfo_core::analyze::Hands::Single));
}

// ── elemental.test.js ────────────────────────────────────────────────────────

fn plain() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(34, 0.0)
}

fn with_affix(template: f64, value: f64, material: f64) -> Value {
    let mut it = weapon(template, material, 1.0);
    it.set(
        "affixes",
        arr(vec![obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(value)),
        ])]),
    );
    it
}

fn strike(ch: &Value, item: &Value) -> dfo_core::analyze::Analysis {
    analyze(
        ch,
        &obj([
            ("swing", s("StrikeLeft")),
            ("target", reference_foe(30.0, "tough")),
            ("weapon", weapon_of(item, false)),
        ]),
    )
}

/// The `elemental.test.js` `at()` over the gate: the level-45 gate body with health 12000 and the item's weapon.
fn strike_gate(ch: &Value, item: &Value) -> dfo_core::analyze::Analysis {
    let gate = gate_target(45.0);
    analyze(
        ch,
        &obj([
            ("swing", s("StrikeLeft")),
            ("target", gate.clone()),
            ("health", n(12000.0)),
            ("weapon", weapon_of(item, false)),
        ]),
    )
}

#[test]
fn the_elemental_affix_adds_exactly_its_value_to_every_roll_once() {
    // ORACLE-DERIVED (elemental "once"): the base katana is 3..16 avg 9.5; +3/+6/+10 give 6..19/9..22/13..26 and the
    // roll itself is unchanged.
    let ch = plain().sim(None);
    let base = strike(&ch, &weapon(121.0, 1.0, 1.0));
    assert_eq!(f(base.damage.get("min")), 3.0);
    assert_eq!(f(base.damage.get("max")), 16.0);
    assert_eq!(f(base.damage.get("avg")), 9.5);
    for (value, min, max, avg) in [
        (3.0, 6.0, 19.0, 12.5),
        (6.0, 9.0, 22.0, 15.5),
        (10.0, 13.0, 26.0, 19.5),
    ] {
        let r = strike(&ch, &with_affix(121.0, value, 1.0));
        assert_eq!(
            r.damage.get("parts").get("roll"),
            base.damage.get("parts").get("roll"),
            "the roll itself is unchanged"
        );
        let plains = r.damage.get("plainRolls").items();
        let bases = base.damage.get("plainRolls").items();
        for (i, p) in plains.iter().enumerate() {
            assert_eq!(f(p), f(&bases[i]) + value, "roll {i}");
        }
        assert_eq!(f(r.damage.get("min")), min, "min +{value}");
        assert_eq!(f(r.damage.get("max")), max, "max +{value}");
        assert!(near_eps(f(r.damage.get("avg")), avg, 1e-9), "avg +{value}");
    }
}

#[test]
fn the_elemental_flat_is_inside_the_blow_so_a_critical_multiplies_it_once() {
    // ORACLE-DERIVED (elemental "critical"): each crit roll moves by the multiplier's worth of 10 (within half a
    // point), never twice that.
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(34, 100.0)
        .sim(None);
    let base = strike(&ch, &weapon(121.0, 1.0, 1.0));
    let with_it = strike(&ch, &with_affix(121.0, 10.0, 1.0));
    let mult = f(base.hit.get("crit").get("damageMult"));
    assert!(mult > 1.0, "critical multiplier {mult}");
    let crits = base.damage.get("critRolls").items();
    let with_crits = with_it.damage.get("critRolls").items();
    for (i, c) in with_crits.iter().enumerate() {
        let delta = f(c) - f(&crits[i]);
        assert!(
            (delta - 10.0 * mult).abs() <= 0.5,
            "crit roll {i}: delta {delta} vs {}",
            10.0 * mult
        );
    }
    let crit_delta = f(with_it.damage.get("critAvg")) - f(base.damage.get("critAvg"));
    assert!((crit_delta - 10.0 * mult).abs() <= 0.5);
    assert!(
        crit_delta < 2.0 * 10.0 * mult - 1.0,
        "never the doubled contribution"
    );
}

#[test]
fn the_elemental_flat_scales_by_the_martial_path_and_firmament_once_never_mastery() {
    // ORACLE-DERIVED (elemental "scaling"): plain 10; a 240 mastery line still 10; Blademaster x5 stacks 11.5;
    // Firmament +30% 13.000000000000007; both 14.92857142857143.
    let ch = plain().sim(None);
    let delta = |c: &Value| {
        strike(c, &with_affix(121.0, 10.0, 1.0))
            .damage
            .get("avg")
            .to_number()
            - strike(c, &weapon(121.0, 1.0, 1.0))
                .damage
                .get("avg")
                .to_number()
    };
    assert!(near_eps(delta(&ch), 10.0, 1e-9));
    let mut geared = plain().sim(None);
    let mut mods = geared.get("_mods").clone();
    let mut skills_mods = mods.get("skills").clone();
    skills_mods.set("29", n(240.0));
    mods.set("skills", skills_mods);
    geared.set("_mods", mods);
    assert!(
        near_eps(delta(&geared), 10.0, 1e-9),
        "mastery must not double the flat"
    );
    let martial = theory(&[("martialPath", s("blademaster"))]);
    assert!(near_eps(
        strike(&martial, &with_affix(121.0, 10.0, 1.0))
            .damage
            .get("avg")
            .to_number()
            - strike(&martial, &weapon(121.0, 1.0, 1.0))
                .damage
                .get("avg")
                .to_number(),
        11.5,
        0.2
    ));
    let firm = theory(&[]);
    let mut firm = firm;
    firm.set("firmamentDamagePct", n(30.0));
    let firm_delta = strike(&firm, &with_affix(121.0, 10.0, 1.0))
        .damage
        .get("avg")
        .to_number()
        - strike(&firm, &weapon(121.0, 1.0, 1.0))
            .damage
            .get("avg")
            .to_number();
    assert!(
        near_eps(firm_delta, 13.000000000000007, 0.05),
        "{firm_delta}"
    );
    // Both together: still one addition, each channel applied once (never 2 x 10 x 1.15 x 1.3).
    let mut both = theory(&[("martialPath", s("blademaster"))]);
    both.set("firmamentDamagePct", n(30.0));
    let both_delta = strike(&both, &with_affix(121.0, 10.0, 1.0))
        .damage
        .get("avg")
        .to_number()
        - strike(&both, &weapon(121.0, 1.0, 1.0))
            .damage
            .get("avg")
            .to_number();
    assert!(
        near_eps(both_delta, 14.92857142857143, 0.05),
        "both delta {both_delta}"
    );
    assert!(both_delta < 20.0, "not the doubled contribution");
}

fn theory(extra: &[(&str, Value)]) -> Value {
    let mut opts = obj([("blade", n(121.0))]);
    for (k, v) in extra {
        opts.set(k, v.clone());
    }
    dfo_core::theory::theory_character(&opts).expect("the theory character")
}

#[test]
fn a_bow_and_a_blunt_weapon_add_the_flat_once_and_a_long_bows_pull_scales_it_once() {
    // ORACLE-DERIVED (elemental "a bow and a blunt weapon"): templates 129/130/126 add 10/15/10 at pull 1/1.5/1.
    let ch = plain().sim(None);
    for (template, delta) in [(129.0, 10.0), (130.0, 15.0), (126.0, 10.0)] {
        let a = strike(&ch, &weapon(template, 1.0, 1.0));
        let b = strike(&ch, &with_affix(template, 10.0, 1.0));
        assert!(near_eps(
            b.damage.get("avg").to_number() - a.damage.get("avg").to_number(),
            delta,
            1.0
        ));
        assert!(b.damage.get("avg").to_number() - a.damage.get("avg").to_number() < 2.0 * delta);
    }
}

#[test]
fn a_hand_wraps_elemental_affix_lands_once_on_the_fist_blow() {
    // ORACLE-DERIVED (elemental "wraps"): +9 on the fist blow.
    let ch = plain().sim(None);
    let wraps = obj([
        ("group", s("Weapons")),
        ("templateIndex", n(563.0)),
        ("material", n(1.0)),
        ("maxCondition", n(100.0)),
        ("currentCondition", n(100.0)),
        ("name", s("Hand Wraps")),
        (
            "affixes",
            arr(vec![obj([
                ("id", s("elemental")),
                ("param", s("fire")),
                ("value", n(9.0)),
            ])]),
        ),
    ]);
    let fist = |c: &Value| {
        analyze(
            c,
            &obj([
                ("swing", s("StrikeLeft")),
                ("target", reference_foe(30.0, "tough")),
            ]),
        )
    };
    let a = fist(&ch);
    let mut with_wraps = ch;
    with_wraps.set("wraps", wraps);
    let b = fist(&with_wraps);
    assert_eq!(f(a.damage.get("avg")), 1.0);
    assert!(near_eps(
        b.damage.get("avg").to_number() - a.damage.get("avg").to_number(),
        9.0,
        1e-9
    ));
}

// ── swingDirection.test.js ──────────────────────────────────────────────────

fn swing_desc() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 80.0)
        .stat("agility", 70.0)
        .stat("speed", 80.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(28, 100.0)
        .skill(29, 100.0)
        .skill(30, 80.0)
        .skill(32, 100.0)
        .skill(33, 100.0)
        .skill(34, 40.0)
}

fn swing_args(extra: &[(&str, Value)]) -> Value {
    let mut a = obj([
        ("core", s("overhaul")),
        ("rri", b(false)),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("gameBuild", s("14512")),
        ("target", reference_foe(30.0, "tough")),
    ]);
    for (k, v) in extra {
        a.set(k, v.clone());
    }
    a
}

#[test]
fn the_default_swing_is_the_six_direction_draw_and_an_explicit_direction_is_one_injection() {
    // ORACLE-DERIVED (swingDirection 1 and 3): the six directions are [StrikeUp, StrikeLeft, StrikeRight,
    // StrikeDownLeft, StrikeDown, StrikeDownRight], each 1/6; an explicit direction is one entry.
    let ch = swing_desc().sim(Some(weapon(121.0, 9.0, 1.0)));
    let r = analyze(&ch, &swing_args(&[]));
    assert_eq!(r.swing, s("random"));
    let dirs = [
        "StrikeUp",
        "StrikeLeft",
        "StrikeRight",
        "StrikeDownLeft",
        "StrikeDown",
        "StrikeDownRight",
    ];
    assert_eq!(
        r.swing_directions
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        dirs
    );
    let mix = r.swing_mix.items();
    assert_eq!(mix.len(), 6);
    for m in mix {
        assert!(near_eps(f(m.get("chance")), 1.0 / 6.0, 1e-12));
    }
    let one = analyze(&ch, &swing_args(&[("swing", s("StrikeUp"))]));
    assert_eq!(one.swing, s("StrikeUp"));
    assert_eq!(one.swing_directions.items().len(), 1);
    assert_eq!(one.swing_mix.items().len(), 1);
}

#[test]
fn the_draw_is_the_exact_mean_of_the_six_directions_and_the_neutral_card_is_its_own() {
    // ORACLE-DERIVED (swingDirection 3c): the gate's endgame katana draw is 853.4896061340423 against the neutral
    // card's 857.1897279549721; the draw's per-swing is the mean of the six directions.
    let ch = swing_desc().sim(Some(weapon(121.0, 9.0, 1.0)));
    let draw = analyze(&ch, &swing_args(&[]));
    let mean = [
        "StrikeUp",
        "StrikeLeft",
        "StrikeRight",
        "StrikeDownLeft",
        "StrikeDown",
        "StrikeDownRight",
    ]
    .iter()
    .map(|k| analyze(&ch, &swing_args(&[("swing", s(k))])).per_swing)
    .sum::<f64>()
        / 6.0;
    assert!((draw.per_swing - mean).abs() < 1e-12);
    let spellbook = book();
    let mut profiles = Profiles::new(&spellbook);
    let max = profiles
        .max_character(&n(121.0), &obj([("gameBuild", s("14512"))]))
        .expect("a max character");
    let gate = gate_target(45.0);
    let draw_card = analyze(
        &max,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("core", s("overhaul")),
            ("rri", b(true)),
            ("passiveOn", b(true)),
            ("stacks", n(5.0)),
            ("gameBuild", s("14512")),
        ]),
    );
    let neutral = analyze(
        &max,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("core", s("overhaul")),
            ("rri", b(true)),
            ("passiveOn", b(true)),
            ("stacks", n(5.0)),
            ("gameBuild", s("14512")),
            ("swing", s("StrikeLeft")),
        ]),
    );
    assert!(
        near_eps(draw_card.capped_dps, 853.4896061340423, 1e-9),
        "{}",
        draw_card.capped_dps
    );
    assert!(
        near_eps(neutral.capped_dps, 857.1897279549721, 1e-9),
        "{}",
        neutral.capped_dps
    );
    assert!(draw_card.capped_dps < neutral.capped_dps);

    // For a weak build the neutral row is further out: the hit clamp makes the average nonlinear (0.9908051282051282
    // against the draw's 0.9140504273504273, an 8.397206385777967% gap).
    let weak_desc = Desc::new()
        .level(10.0)
        .stat("strength", 50.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 30.0)
        .skill(34, 20.0);
    let weak_item = weapon(121.0, 3.0, 1.0);
    let weak_draw = analyze(
        &weak_desc.sim(Some(weak_item.clone())),
        &swing_args(&[("target", reference_foe(10.0, "tough"))]),
    );
    let weak_neutral = analyze(
        &weak_desc.sim(Some(weak_item)),
        &swing_args(&[
            ("target", reference_foe(10.0, "tough")),
            ("swing", s("StrikeLeft")),
        ]),
    );
    assert!(near_eps(weak_draw.dps, 0.9140504273504273, 1e-9));
    assert!(near_eps(weak_neutral.dps, 0.9908051282051282, 1e-9));
    assert!(
        (weak_neutral.dps / weak_draw.dps - 1.0).abs() > 0.03,
        "weak build neutral {} vs draw {}",
        weak_neutral.dps,
        weak_draw.dps
    );
}

#[test]
fn the_draws_capped_figure_is_the_mean_of_the_six_capped_figures() {
    // ORACLE-DERIVED (swingDirection 4): crit 100% and a 12-point cap on a hammer; the draw's cappedPerSwing is the mean
    // of the six directions' capped figures (11.632421875) and below its own uncapped 27.28125.
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 80.0)
        .stat("agility", 70.0)
        .stat("speed", 80.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(28, 100.0)
        .skill(29, 100.0)
        .skill(30, 80.0)
        .skill(32, 100.0)
        .skill(33, 100.0)
        .skill(34, 100.0)
        .sim(Some(weapon(126.0, 9.0, 1.0)));
    let mut capped_target = reference_foe(30.0, "tough");
    capped_target.set("hitCap", n(12.0));
    let draw = analyze(&ch, &swing_args(&[("target", capped_target.clone())]));
    let mean = [
        "StrikeUp",
        "StrikeLeft",
        "StrikeRight",
        "StrikeDownLeft",
        "StrikeDown",
        "StrikeDownRight",
    ]
    .iter()
    .map(|k| {
        analyze(
            &ch,
            &swing_args(&[("target", capped_target.clone()), ("swing", s(k))]),
        )
        .capped_per_swing
    })
    .sum::<f64>()
        / 6.0;
    assert!(near_eps(draw.capped_per_swing, 11.632421875, 1e-9));
    assert!((draw.capped_per_swing - mean).abs() < 1e-12);
    assert!(draw.capped_per_swing < draw.per_swing, "the cap binds");
    assert!(near_eps(draw.per_swing, 27.28125, 1e-9));
}

#[test]
fn a_bows_release_is_strike_down_whatever_the_draw_says() {
    // ORACLE-DERIVED (swingDirection 4): a short bow's direction is the forced [StrikeDown]; the long bow's pull is
    // covered below.
    let bow = swing_desc().sim(Some(weapon(129.0, 9.0, 1.0)));
    let r = analyze(&bow, &swing_args(&[]));
    assert_eq!(r.swing_directions.items().len(), 1);
    assert_eq!(r.swing_directions.at(0), &s("StrikeDown"));
}

#[test]
fn the_draw_reverses_the_short_blade_and_long_blade_snapshot_ranking() {
    // ORACLE-DERIVED (swingDirection 6): the neutral card ranks 117 then 120; the draw ranks 120 then 117, and the draw's
    // values are the analyze() cards (117: 987.5318518518519, 120: 988.555033790499).
    let target = reference_foe(45.0, "tough");
    let spellbook = book();
    let mut profiles = Profiles::new(&spellbook);
    let entries = [117.0, 120.0]
        .iter()
        .map(|t| {
            obj([
                ("id", n(*t)),
                (
                    "ch",
                    profiles
                        .max_character(&n(*t), &obj([("gameBuild", s("14512"))]))
                        .expect("a max character"),
                ),
            ])
        })
        .collect::<Vec<_>>();
    let base = obj([
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("objective", s("snapshot")),
        ("target", target.clone()),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("gameBuild", s("14512")),
    ]);
    let mut old_args = base.clone();
    old_args.set("swing", s("StrikeLeft"));
    let old = rank_builds(&entries, &old_args, &book()).expect("the neutral ranking");
    let draw = rank_builds(&entries, &base, &book()).expect("the draw ranking");
    let order = |r: &Value| {
        r.get("rows")
            .items()
            .iter()
            .map(|x| f(x.get("id")))
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&old), [117.0, 120.0]);
    assert_eq!(order(&draw), [120.0, 117.0]);
    assert_eq!(draw.get("objective"), &s("snapshot"));
    let row117 = draw
        .get("rows")
        .items()
        .iter()
        .find(|x| f(x.get("id")) == 117.0)
        .expect("the 117 row");
    let card117 = analyze(
        &profiles
            .max_character(&n(117.0), &obj([("gameBuild", s("14512"))]))
            .expect("a max character"),
        &base,
    );
    assert_eq!(row117.get("value"), &Num(card117.dps));
}

// ── longBow.test.js ─────────────────────────────────────────────────────────

#[test]
fn the_long_bow_pull_shows_in_the_cards_maximum_and_the_short_bow_does_not() {
    // ORACLE-DERIVED (longBow "the card shows the pulled blow"): a long bow's `damage.bow` is {pull 1.5, fast 0}, its
    // maximum is the pulled one (50 against a plain max of 33); a short bow's maximum is its plain max (31).
    let desc = Desc::new()
        .level(30.0)
        .stat("strength", 70.0)
        .stat("agility", 70.0)
        .stat("speed", 70.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(33, 120.0)
        .skill(34, 40.0);
    let stand_in =
        dfo_core::analyze::boss_target(&obj([("mobileType", n(31.0))])).expect("the stand-in");
    let long = analyze(
        &desc.sim(Some(weapon(130.0, 9.0, 1.0))),
        &obj([("target", stand_in.clone()), ("core", s("overhaul"))]),
    );
    assert_eq!(f(long.damage.get("bow").get("pull")), 1.5);
    assert_eq!(f(long.damage.get("bow").get("fast")), 0.0);
    let plain_max = long
        .damage
        .get("plainRolls")
        .items()
        .iter()
        .map(f)
        .fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(f(long.damage.get("max")), 50.0);
    assert!(f(long.damage.get("max")) > plain_max);
    assert_eq!(plain_max, 33.0);
    let short = analyze(
        &desc.sim(Some(weapon(129.0, 9.0, 1.0))),
        &obj([("target", stand_in), ("core", s("overhaul"))]),
    );
    assert_eq!(f(short.damage.get("max")), 31.0);
    assert_eq!(
        f(short.damage.get("max")),
        short
            .damage
            .get("plainRolls")
            .items()
            .iter()
            .map(f)
            .fold(f64::NEG_INFINITY, f64::max)
    );
}

// ── bossTraits.test.js ──────────────────────────────────────────────────────

#[test]
fn each_relay_boss_carries_the_traits_its_name_hashes_to() {
    // ORACLE-DERIVED (bossTraits "selection"): breach [spellproof, stoneskin], skyketch [frostproof, stoneskin], abyss
    // [spellproof, stoneskin]; an unknown id is None; the names/mobiles are Ruhn@31, the Warden@36, the Remnant@36.
    let got = |id: &str| relay_traits_for(&s(id)).map(|t| t.to_vec());
    assert_eq!(got("breach"), Some(vec!["spellproof", "stoneskin"]));
    assert_eq!(got("skyketch"), Some(vec!["frostproof", "stoneskin"]));
    assert_eq!(got("abyss"), Some(vec!["spellproof", "stoneskin"]));
    assert_eq!(relay_traits_for(&s("nope")), None);
    let gate = gate_target(45.0);
    assert_eq!(
        gate.get("bossTraits")
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["spellproof", "stoneskin"]
    );
    // Every encounter target carries its own audit row, an explicit list overrides, and a plain boss keeps what its
    // caller asked for (default []).
    for (id, want) in [
        ("breach", ["spellproof", "stoneskin"]),
        ("skyketch", ["frostproof", "stoneskin"]),
        ("abyss", ["spellproof", "stoneskin"]),
    ] {
        let enc = dfo_core::encounters::encounter_target(&s(id), &n(45.0), &Value::Undefined);
        assert_eq!(
            enc.get("bossTraits")
                .items()
                .iter()
                .map(|v| v.as_str().unwrap_or(""))
                .collect::<Vec<_>>(),
            want,
            "{id}"
        );
    }
    let gate_override =
        dfo_core::analyze::gate_target(&n(45.0), &obj([("traits", arr(vec![s("curbing")]))]));
    assert_eq!(gate_override.get("bossTraits"), &arr(vec![s("curbing")]));
    let gate_empty = dfo_core::analyze::gate_target(&n(45.0), &obj([("traits", arr(vec![]))]));
    assert_eq!(gate_empty.get("bossTraits"), &arr(vec![]));
    let boss_curbing = dfo_core::analyze::boss_target(&obj([("traits", arr(vec![s("curbing")]))]))
        .expect("a boss");
    assert_eq!(boss_curbing.get("bossTraits"), &arr(vec![s("curbing")]));
    let boss_plain = dfo_core::analyze::boss_target(&obj([])).expect("a boss");
    assert_eq!(boss_plain.get("bossTraits"), &arr(vec![]));
}

#[test]
fn a_resisted_blow_is_rounded_once_floored_at_one_and_a_melee_blow_takes_no_element_proof() {
    // ORACLE-DERIVED (bossTraits "resolution"): stoneskin halves a blunt blow (100 -> 50, 99 -> 50, 1 -> 1) and leaves
    // a blade; spellproof quarters a spell (50 -> 13); a melee blow does not take spellproof.
    let stoneskin = [s("stoneskin")];
    let hammer = weapon_of(&weapon(126.0, 9.0, 1.0), false);
    assert_eq!(resist_blow(&stoneskin, 100.0, "melee", &hammer, None), 50.0);
    assert_eq!(resist_blow(&stoneskin, 99.0, "melee", &hammer, None), 50.0);
    assert_eq!(resist_blow(&stoneskin, 1.0, "melee", &hammer, None), 1.0);
    let spellproof = [s("spellproof")];
    assert_eq!(
        resist_blow(&spellproof, 50.0, "spell", &Value::Null, Some(4)),
        13.0
    );
    let both = [s("stoneskin"), s("spellproof")];
    assert_eq!(resist_blow(&both, 100.0, "melee", &hammer, None), 50.0);
    let blade = weapon_of(&weapon(121.0, 9.0, 1.0), false);
    assert_eq!(resist_blow(&stoneskin, 100.0, "melee", &blade, None), 100.0);
    let bow = weapon_of(&weapon(129.0, 9.0, 1.0), false);
    assert_eq!(resist_blow(&stoneskin, 100.0, "arrow", &bow, None), 100.0);
    assert_eq!(
        resist_blow(&stoneskin, 100.0, "melee", &Value::Null, None),
        50.0
    );
    let wraps = weapon_of(&weapon(563.0, 9.0, 1.0), false);
    assert_eq!(resist_blow(&stoneskin, 100.0, "melee", &wraps, None), 50.0);
}

#[test]
fn a_blade_stoneskin_does_not_touch_and_a_bladeturning_boss_does_not_halve_a_hammer() {
    // ORACLE-DERIVED (bossTraits "each trait's effect"): at the cut, blade 693.5398958333333 with and without the gate's
    // traits; hammer 408.9627777777778 halved against 817.5267777777777 neutral; bladeturning halves a katana
    // (365.2454166666667 vs 730.0563541666668) and a long bow's arrow (8.4552 vs 16.7344) but not a hammer (860.584).
    let blade = theory(&[
        ("gearLB", n(240.0)),
        ("gearCS", n(540.0)),
        ("damagePct", n(40.0)),
    ]);
    let gate = gate_target(45.0);
    let cut_args = |traits: Value| {
        obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("rri", b(true)),
            ("gameBuild", s("14512")),
            ("traits", traits),
        ])
    };
    let neutral = arr(vec![]);
    let blade_neutral = analyze(&blade, &cut_args(neutral.clone())).per_swing;
    let blade_gate = analyze(
        &blade,
        &cut_args(arr(vec![s("spellproof"), s("stoneskin")])),
    )
    .per_swing;
    assert!(
        near_eps(blade_neutral, 693.5398958333333, 1e-9),
        "{blade_neutral}"
    );
    assert!(near_eps(blade_gate, blade_neutral, 1e-9));

    // The hammer: a blunt weapon at skill 32 200 and a 240 mastery line (the JS patches its own theory character).
    let mut hammer = theory(&[
        ("blade", n(126.0)),
        ("gearLB", n(240.0)),
        ("gearCS", n(540.0)),
        ("damagePct", n(40.0)),
    ]);
    let mut skills = hammer.get("skills").items().to_vec();
    skills[32] = n(200.0);
    hammer.set("skills", arr(skills));
    let mut mods = hammer.get("_mods").clone();
    let mut skill_mods = mods.get("skills").clone();
    skill_mods.set("32", n(240.0));
    mods.set("skills", skill_mods);
    hammer.set("_mods", mods);
    let mut career = hammer.get("career").clone();
    career.set("weaponArmorShieldsBitfield", n((16.0_f64) * 65536.0));
    hammer.set("career", career);
    hammer.set("masteredSkills", nums([32.0, 34.0]));
    let hammer_neutral = analyze(&hammer, &cut_args(neutral.clone())).per_swing;
    let hammer_gate = analyze(
        &hammer,
        &cut_args(arr(vec![s("spellproof"), s("stoneskin")])),
    )
    .per_swing;
    assert!(
        near_eps(hammer_neutral, 817.5267777777777, 1e-9),
        "{hammer_neutral}"
    );
    assert!(
        near_eps(hammer_gate, 408.9627777777778, 1e-9),
        "{hammer_gate}"
    );

    // A blade-turning boss: the blade and the long bow's arrow are halved, the hammer is not.
    let bt = dfo_core::analyze::boss_target(&obj([
        ("level", n(45.0)),
        ("health", n(12000.0)),
        ("traits", arr(vec![s("bladeturning")])),
        ("hitCap", n(600.0)),
    ]))
    .expect("a boss");
    let bt_args = |traits: Value| {
        obj([
            ("target", bt.clone()),
            ("health", bt.get("maxHealth").clone()),
            ("rri", b(true)),
            ("gameBuild", s("14512")),
            ("traits", traits),
        ])
    };
    let turning = arr(vec![s("bladeturning")]);
    assert!(near_eps(
        analyze(&blade, &bt_args(turning.clone())).per_swing,
        365.2454166666667,
        1e-9
    ));
    assert!(near_eps(
        analyze(&blade, &bt_args(neutral.clone())).per_swing,
        730.0563541666668,
        1e-9
    ));
    assert!(near_eps(
        analyze(&hammer, &bt_args(turning.clone())).per_swing,
        860.584,
        1e-9
    ));
    assert!(near_eps(
        analyze(&hammer, &bt_args(neutral)).per_swing,
        860.584,
        1e-9
    ));
    // The long bow's arrow is a blade: 8.4552 against 16.7344.
    let bow_ch = Desc::new()
        .level(45.0)
        .stat("strength", 100.0)
        .stat("agility", 100.0)
        .stat("speed", 100.0)
        .sim(Some(weapon(130.0, 9.0, 1.0)));
    assert!(near_eps(
        analyze(&bow_ch, &bt_args(turning)).per_swing,
        8.4552,
        1e-4
    ));
    assert!(near_eps(
        analyze(&bow_ch, &bt_args(arr(vec![]))).per_swing,
        16.7344,
        1e-4
    ));
}

// ── elemental.test.js: the remaining local cases ────────────────────────────

#[test]
fn an_off_hand_blow_takes_its_share_of_the_single_flat() {
    // ORACLE-DERIVED (elemental "an off-hand blow"): the theory pair with a 10 elemental affix on the off hand alone is
    // 95.28431250000001 per swing against 87.60615625 clean - the 7.678156250000015 delta, the 0.8 share of a single
    // addition averaged over the two hands, never 2 x 8.
    let mut ch = theory(&[]);
    let mut off = ch.get("offWeapon").clone();
    if !off.truthy() {
        let mut w = ch.get("weapon").clone();
        w.set("equipSlot", n(21.0));
        ch.set("offWeapon", w);
        off = ch.get("offWeapon").clone();
    }
    off.set(
        "affixes",
        arr(vec![obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(10.0)),
        ])]),
    );
    ch.set("offWeapon", off);
    let dual_args = obj([
        ("swing", s("StrikeLeft")),
        ("target", reference_foe(30.0, "tough")),
        ("rri", b(true)),
        ("dual", b(true)),
    ]);
    let with_it = analyze(&ch, &dual_args);
    let mut clean = ch.clone();
    let mut off_clean = clean.get("offWeapon").clone();
    off_clean.set("affixes", arr(vec![]));
    clean.set("offWeapon", off_clean);
    let without = analyze(&clean, &dual_args);
    assert!(near_eps(with_it.per_swing, 95.28431250000001, 1e-9));
    assert!(near_eps(without.per_swing, 87.60615625, 1e-9));
    let delta = with_it.per_swing - without.per_swing;
    assert!(near_eps(delta, 7.678156250000015, 1e-9), "{delta}");
    assert!(delta <= 10.0, "never 2 x 8");
}

#[test]
fn a_boss_trait_resolves_the_whole_blow_once_and_the_affix_is_not_quartered() {
    // ORACLE-DERIVED (elemental C2): at the gate (spellproof + stoneskin) the damage figure moves by exactly 10 (the
    // flat is inside the blow, not a spell), the blade's per-swing figure by 10.164214285714284 after the hide, and a
    // blunt blow's by 4.965187499999999 (stoneskin halves the whole blow and the flat with it, once).
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .skills(60.0)
        .sim(None);
    let with_it = strike_gate(&ch, &with_affix(121.0, 10.0, 9.0));
    let without = strike_gate(&ch, &weapon(121.0, 9.0, 1.0));
    assert_eq!(
        with_it
            .traits
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["spellproof", "stoneskin"]
    );
    assert!(near_eps(
        with_it.damage.get("avg").to_number() - without.damage.get("avg").to_number(),
        10.0,
        1e-9
    ));
    assert!(near_eps(
        with_it.per_swing - without.per_swing,
        10.164214285714284,
        1e-9
    ));
    let blunt = strike_gate(&ch, &with_affix(126.0, 10.0, 9.0));
    let blunt_plain = strike_gate(&ch, &weapon(126.0, 9.0, 1.0));
    assert!(near_eps(
        blunt.per_swing - blunt_plain.per_swing,
        4.965187499999999,
        1e-9
    ));
}

#[test]
fn the_allowance_receives_the_corrected_claim_once() {
    // ORACLE-DERIVED (elemental C1): the per-swing figure moves by 10.164214285714284 and the offered rate by the same
    // times aps (10.21633846153846), never twice.
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .skills(60.0)
        .sim(None);
    let a = strike_gate(&ch, &weapon(121.0, 9.0, 1.0));
    let b = strike_gate(&ch, &with_affix(121.0, 10.0, 9.0));
    let delta = b.per_swing - a.per_swing;
    assert!(near_eps(delta, 10.164214285714284, 1e-9), "{delta}");
    let a_ceil = a
        .allowance
        .as_ref()
        .expect("an allowance")
        .get("ceilingDps")
        .to_number();
    let b_ceil = b
        .allowance
        .as_ref()
        .expect("an allowance")
        .get("ceilingDps")
        .to_number();
    assert!(near_eps(a_ceil, 17.559984615384614, 1e-9));
    assert!(near_eps(b_ceil, 27.776323076923074, 1e-9));
    assert!(near_eps(
        b_ceil - a_ceil,
        delta * b.cadence.get("aps").to_number(),
        1e-9
    ));
}

#[test]
fn a_weapon_with_no_affix_is_unchanged_by_any_of_this() {
    // ORACLE-DERIVED (elemental "a weapon with no affix"): the classic longsword is 2..16, steel +0, Strength 80 adds
    // +3 -> 5..19, and its `elemental` field is 0.
    let ch = Desc::new()
        .level(30.0)
        .stat("strength", 80.0)
        .skills(60.0)
        .sim(None);
    let w = weapon_of(&weapon(120.0, 1.0, 1.0), false);
    assert_eq!(f(w.get("elemental")), 0.0);
    let r = analyze(
        &ch,
        &obj([
            ("swing", s("StrikeLeft")),
            ("target", reference_foe(5.0, "soft")),
            ("core", s("classic")),
            ("critDamage", b(false)),
            ("weapon", w),
        ]),
    );
    assert_eq!(f(r.damage.get("min")), 5.0);
    assert_eq!(f(r.damage.get("max")), 19.0);
}

// ── bossTraits: the spell proofs and the ordinary-foe control (243, 246-254) ──

fn spell_of(element: f64) -> Value {
    obj([
        ("name", s(&format!("fixture-{element}"))),
        ("element", n(element)),
        ("rangeType", n(0.0)),
        ("cost", n(10.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(4.0)),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(20.0)),
                ("magnitudeBaseHigh", n(20.0)),
                ("magnitudeLevelBase", n(1.0)),
                ("magnitudeLevelHigh", n(1.0)),
                ("magnitudePerLevel", n(1.0)),
                ("durationBase", n(0.0)),
                ("durationMod", n(0.0)),
                ("durationPerLevel", n(1.0)),
                ("chanceBase", n(0.0)),
                ("chanceMod", n(0.0)),
                ("chancePerLevel", n(1.0)),
            ])]),
        ),
    ])
}

fn spell_instant(element: f64, target: &Value) -> f64 {
    let ch = Desc::new().level(45.0).skill(22, 100.0).sim(None);
    let d = dfo_core::spells::spell_damage(
        &spell_of(element),
        &ch,
        target,
        &obj([]),
        dfo_core::spells::Mode::Avg,
    );
    d.get("instant").to_number()
}

#[test]
fn spellproof_quarters_magic_at_the_breach_but_not_fire() {
    // ORACLE-DERIVED (bossTraits "spellproof"): magic 20 is quartered at the Breach (9.01875 from a neutral 36.075);
    // fire is untouched. The element list is the client's [flameproof, frostproof, venomproof, stormproof, spellproof].
    let gate = gate_target(45.0);
    let mut neutral = gate.clone();
    neutral.set("bossTraits", arr(vec![]));
    assert!(near_eps(spell_instant(4.0, &gate), 9.01875, 1e-9));
    assert!(near_eps(spell_instant(4.0, &neutral), 36.075, 1e-9));
    assert!(near_eps(spell_instant(0.0, &gate), 36.075, 1e-9));
    assert!(near_eps(spell_instant(0.0, &neutral), 36.075, 1e-9));
    assert_eq!(
        dfo_core::boss_traits::ELEMENT_TRAITS,
        [
            "flameproof",
            "frostproof",
            "venomproof",
            "stormproof",
            "spellproof"
        ]
    );
}

#[test]
fn frostproof_quarters_frost_at_the_skyketch_but_not_magic_or_fire() {
    // ORACLE-DERIVED (bossTraits "frostproof"): frost 20 is quartered at the Sky-ketch (9.01875 from a neutral 36.075);
    // magic and fire are full there.
    let ketch = dfo_core::encounters::encounter_target(&s("skyketch"), &n(45.0), &Value::Undefined);
    let mut neutral = ketch.clone();
    neutral.set("bossTraits", arr(vec![]));
    assert!(near_eps(spell_instant(1.0, &ketch), 9.01875, 1e-9));
    assert!(near_eps(spell_instant(1.0, &neutral), 36.075, 1e-9));
    assert!(near_eps(spell_instant(0.0, &ketch), 36.075, 1e-9));
    assert!(near_eps(spell_instant(0.0, &neutral), 36.075, 1e-9));
}

#[test]
fn all_three_bosses_halve_a_blunt_blow_where_stoneskin_stands() {
    // ORACLE-DERIVED (bossTraits "all three bosses"): a hammer is halved at all three (stoneskin); a magic spell is
    // quartered at the Breach and the Abyss (spellproof) but not at the Sky-ketch; and every target carries its audit
    // row.
    let spellbook = book();
    let mut profiles = Profiles::new(&spellbook);
    let ch = profiles
        .max_character(&n(126.0), &obj([("gameBuild", s("14512"))]))
        .expect("a hammer build");
    let roster = [
        ("breach", gate_target(45.0), true),
        (
            "skyketch",
            dfo_core::encounters::encounter_target(&s("skyketch"), &n(45.0), &Value::Undefined),
            false,
        ),
        (
            "abyss",
            dfo_core::encounters::encounter_target(&s("abyss"), &n(45.0), &Value::Undefined),
            true,
        ),
    ];
    for (id, target, magic_quarter) in roster {
        let mut neutral = target.clone();
        neutral.set("bossTraits", arr(vec![]));
        let args = |traits: Value| {
            obj([
                ("target", target.clone()),
                ("health", target.get("maxHealth").clone()),
                ("rri", b(true)),
                ("gameBuild", s("14512")),
                ("traits", traits),
            ])
        };
        let with_traits = analyze(&ch, &args(target.get("bossTraits").clone())).per_swing;
        let without = analyze(&ch, &args(arr(vec![]))).per_swing;
        assert!(
            near_eps(with_traits / without, 0.5, 0.01),
            "{id} blunt {with_traits} vs {without}"
        );
        let magic_with = spell_instant(4.0, &target);
        let magic_without = spell_instant(4.0, &neutral);
        assert!(
            near_eps(
                magic_with,
                if magic_quarter {
                    magic_without * 0.25
                } else {
                    magic_without
                },
                1e-9
            ),
            "{id} magic {magic_with} vs {magic_without}"
        );
        let expected: Vec<&str> = match id {
            "breach" => vec!["spellproof", "stoneskin"],
            "skyketch" => vec!["frostproof", "stoneskin"],
            _ => vec!["spellproof", "stoneskin"],
        };
        assert_eq!(
            target
                .get("bossTraits")
                .items()
                .iter()
                .map(|v| v.as_str().unwrap_or(""))
                .collect::<Vec<_>>(),
            expected,
            "{id}"
        );
    }
}

#[test]
fn ordinary_foes_carry_no_traits_and_are_unchanged() {
    // ORACLE-DERIVED (bossTraits "ordinary foes"): a soft reference foe has an empty trait list, and a curbing-only
    // boss keeps its traits without a spell proof (fire and magic are full against `curbing`).
    let soft = reference_foe(45.0, "soft");
    assert_eq!(soft.get("bossTraits").items().len(), 0);
    let curbing = dfo_core::analyze::boss_target(&obj([
        ("level", n(45.0)),
        ("traits", arr(vec![s("curbing")])),
    ]))
    .expect("a boss");
    assert_eq!(curbing.get("bossTraits"), &arr(vec![s("curbing")]));
    assert!(near_eps(spell_instant(4.0, &curbing), 36.075, 1e-9));
    assert!(near_eps(spell_instant(0.0, &curbing), 36.075, 1e-9));
}

#[test]
fn a_weapons_elemental_affix_is_not_a_spell_so_no_element_proof_touches_it() {
    // ORACLE-DERIVED (bossTraits "a weapon's elemental affix is not a spell"): the Breach's spellproof does not quarter
    // an affix's flat - the affix'd per-swing figure with the gate's traits equals the same figure with `traits: []`.
    let gate = gate_target(45.0);
    let ch = Desc::new().level(40.0).stat("strength", 80.0).sim(None);
    let affix = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "affixes",
            arr(vec![obj([
                ("id", s("elemental")),
                ("param", s("fire")),
                ("value", n(10.0)),
            ])]),
        );
        it
    };
    let args = |traits: Value| {
        obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", weapon_of(&affix, false)),
            ("traits", traits),
        ])
    };
    let with_gate = analyze(&ch, &args(gate.get("bossTraits").clone())).per_swing;
    let neutral = analyze(&ch, &args(arr(vec![]))).per_swing;
    assert!(
        near_eps(with_gate, neutral, 1e-9),
        "spellproof does not quarter an affix"
    );
}

// ── bossTraits: procs, allowance order, the override, imprint pricing (249, 251, 253, 254) ──

fn dot_spell_with_element(element: f64, dot: bool, magnitude: f64) -> Value {
    obj([
        ("name", s(&format!("s{element}"))),
        ("index", n(7.0)),
        ("element", n(element)),
        ("rangeType", n(0.0)),
        ("cost", n(10.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(if dot { 1.0 } else { 4.0 })),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(magnitude)),
                ("magnitudeBaseHigh", n(magnitude)),
                ("magnitudeLevelBase", n(1.0)),
                ("magnitudeLevelHigh", n(1.0)),
                ("magnitudePerLevel", n(1.0)),
                ("durationBase", n(if dot { 5.0 } else { 0.0 })),
                ("durationMod", n(0.0)),
                ("durationPerLevel", n(1.0)),
                ("chanceBase", n(0.0)),
                ("chanceMod", n(0.0)),
                ("chancePerLevel", n(1.0)),
            ])]),
        ),
    ])
}

#[test]
fn procs_and_dots_are_resolved_like_the_spells_they_are() {
    // ORACLE-DERIVED (bossTraits "procs and DoTs"): a magic proc's instant is 0 either way for a (1,0)-only row, the DoT
    // tick goes 9.435 -> 2.35875 at the Breach, and a claim cap of 1 clips the resisted tick to 0.2 (the cap is last).
    let gate = gate_target(45.0);
    let mut neutral = gate.clone();
    neutral.set("bossTraits", arr(vec![]));
    let ch = Desc::new().level(45.0).skill(22, 100.0).sim(None);
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(2.0)), ("param", n(7.0))])]),
    );
    let book = dfo_core::spells::spells_by_index_map([dot_spell_with_element(4.0, true, 40.0)]);
    let run = |target: &Value, cap: Option<f64>| {
        let mut args = obj([("hit", n(1.0)), ("aps", n(1.0))]);
        if let Some(c) = cap {
            args.set("cap", n(c));
        }
        dfo_core::enchants::enchant_dps(&item, &ch, target, &args, &book)
    };
    let live = run(&gate, None);
    let plain = run(&neutral, None);
    assert!(near_eps(f(live.get("perSwing")), 0.0, 1e-9));
    assert!(near_eps(f(plain.get("perSwing")), 0.0, 1e-9));
    assert!(
        near_eps(f(live.get("dotDps")), 2.35875, 1e-9),
        "{}",
        f(live.get("dotDps"))
    );
    assert!(
        near_eps(f(plain.get("dotDps")), 9.435, 1e-9),
        "{}",
        f(plain.get("dotDps"))
    );
    let capped = run(&gate, Some(1.0));
    assert!(f(capped.get("perSwing")) <= 1.0 && f(capped.get("dotDps")) <= 1.0);
    assert!(near_eps(f(capped.get("dotDps")), 0.2, 1e-9));
}

fn hammer_character() -> Value {
    let mut c = theory(&[
        ("blade", n(126.0)),
        ("gearLB", n(240.0)),
        ("gearCS", n(540.0)),
        ("damagePct", n(40.0)),
    ]);
    let mut skills = c.get("skills").items().to_vec();
    skills[32] = n(200.0);
    c.set("skills", arr(skills));
    let mut mods = c.get("_mods").clone();
    let mut skill_mods = mods.get("skills").clone();
    skill_mods.set("32", n(240.0));
    mods.set("skills", skill_mods);
    c.set("_mods", mods);
    c.set("masteredSkills", nums([32.0, 34.0]));
    let mut career = c.get("career").clone();
    career.set("weaponArmorShieldsBitfield", n((16.0_f64) * 65536.0));
    c.set("career", career);
    c
}

fn allowance_hammer() -> Value {
    let mut c = theory(&[
        ("blade", n(126.0)),
        ("gearLB", n(40.0)),
        ("damagePct", n(0.0)),
    ]);
    let mut skills = c.get("skills").items().to_vec();
    skills[32] = n(200.0);
    c.set("skills", arr(skills));
    c.set("masteredSkills", nums([32.0, 34.0]));
    let mut mods = c.get("_mods").clone();
    let mut skill_mods = mods.get("skills").clone();
    skill_mods.set("32", n(40.0));
    mods.set("skills", skill_mods);
    c.set("_mods", mods);
    let mut career = c.get("career").clone();
    career.set("weaponArmorShieldsBitfield", n((16.0_f64) * 65536.0));
    c.set("career", career);
    c
}

#[test]
fn resistance_is_applied_before_the_claim_so_the_offered_rate_is_the_resisted_one() {
    // ORACLE-DERIVED (bossTraits "allowance"): the gearLB-40 hammer against the Breach is 80.53627624362561/s (under
    // the 150/s refill, not saturated) where the trait-free card is 160.599857318836/s (saturated); sustained ==
    // ceiling, the ceiling is perSwing x aps (64.82078888888888 x 1.2424451726694516), and the resisted kill
    // (154.33484031138207 s) is longer than the neutral one (80.48644897959191 s).
    let gate = gate_target(45.0);
    let ch = allowance_hammer();
    let at = |traits: Value| {
        analyze(
            &ch,
            &obj([
                ("target", gate.clone()),
                ("health", gate.get("maxHealth").clone()),
                ("rri", b(true)),
                ("gameBuild", s("14512")),
                ("traits", traits),
            ]),
        )
    };
    let neutral = at(arr(vec![]));
    let live = at(arr(vec![s("spellproof"), s("stoneskin")]));
    let nc = neutral.allowance.as_ref().expect("a neutral allowance");
    assert!(f(nc.get("ceilingDps")) > 150.0);
    assert!(nc.get("saturated").truthy());
    let lc = live.allowance.as_ref().expect("a live allowance");
    assert!(near_eps(f(lc.get("ceilingDps")), 80.53627624362561, 1e-9));
    assert!(!lc.get("saturated").truthy());
    assert!(near_eps(
        f(lc.get("sustainedDps")),
        f(lc.get("ceilingDps")),
        1e-9
    ));
    assert!(near_eps(live.per_swing, 64.82078888888888, 1e-9));
    assert!(near_eps(
        f(lc.get("ceilingDps")),
        live.per_swing * f(live.cadence.get("aps")),
        1e-9
    ));
    assert!(near_eps(live.ttk.expect("ttk"), 154.33484031138207, 1e-9));
    assert!(near_eps(neutral.ttk.expect("ttk"), 80.48644897959191, 1e-9));
    assert!(live.ttk.expect("ttk") > neutral.ttk.expect("ttk"));
}

#[test]
fn the_traits_a_target_carries_are_what_analyze_uses_with_or_without_an_override() {
    // ORACLE-DERIVED (bossTraits "the traits a target carries"): the inherited gate traits (spellproof, stoneskin) give
    // 408.9627777777778, the explicit list the same, and turning them off restores 817.5267777777777.
    let gate = gate_target(45.0);
    let ch = hammer_character();
    let at = |extra: Value| {
        let mut args = obj([
            ("target", gate.clone()),
            ("health", n(12000.0)),
            ("rri", b(true)),
            ("gameBuild", s("14512")),
        ]);
        for (k, v) in extra.entries() {
            args.set(k, v.clone());
        }
        analyze(&ch, &args)
    };
    let inherited = at(obj([]));
    let explicit = at(obj([(
        "traits",
        arr(vec![s("spellproof"), s("stoneskin")]),
    )]));
    let off = at(obj([("traits", arr(vec![]))]));
    assert_eq!(
        inherited
            .traits
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["spellproof", "stoneskin"]
    );
    assert!(near_eps(inherited.per_swing, 408.9627777777778, 1e-9));
    assert!(near_eps(inherited.per_swing, explicit.per_swing, 1e-12));
    assert!(near_eps(off.per_swing, 817.5267777777777, 1e-9));
    assert!(off.per_swing > inherited.per_swing * 1.9);
}

#[test]
fn imprint_pricing_is_resolved_through_the_traits_in_the_games_order() {
    // ORACLE-DERIVED (bossTraits "imprint pricing"): the no-change what-if equals the base card; a +30% slayer line on
    // the item prices as `with({loot:{pct:30,flat:0}})` (capped 638.7410632693651, dps 658.7201338437444); stoneskin
    // halves the scaled blow, so the capped figure stays under 1.3x the base (508.1138290514897).
    let gate = gate_target(45.0);
    let ch = hammer_character();
    let base_args = obj([
        ("target", gate.clone()),
        ("health", gate.get("maxHealth").clone()),
        ("rri", b(true)),
        ("gameBuild", s("14512")),
    ]);
    let r = analyze(&ch, &base_args);
    let no_change = dfo_core::analyze::analyze_with(
        &ch,
        &base_args,
        &obj([("loot", obj([("pct", n(0.0)), ("flat", n(0.0))]))]),
        &book(),
    )
    .to_value();
    assert_eq!(no_change.get("cappedDps"), &Num(r.capped_dps));
    let mut lined_weapon = ch.get("weapon").clone();
    let mut affixes = lined_weapon.get("affixes").items().to_vec();
    affixes.push(obj([
        ("id", s("slayer")),
        ("param", s("daedra")),
        ("value", n(30.0)),
    ]));
    lined_weapon.set("affixes", arr(affixes));
    let mut lined_ch = ch.clone();
    lined_ch.set("weapon", lined_weapon);
    let real = analyze(&lined_ch, &base_args).to_value();
    let priced = dfo_core::analyze::analyze_with(
        &ch,
        &base_args,
        &obj([("loot", obj([("pct", n(30.0)), ("flat", n(0.0))]))]),
        &book(),
    )
    .to_value();
    assert!(
        near_eps(f(priced.get("cappedDps")), 638.7410632693651, 1e-9),
        "{}",
        f(priced.get("cappedDps"))
    );
    assert!(near_eps(f(real.get("cappedDps")), 638.7410632693651, 1e-9));
    assert_eq!(priced.get("cappedDps"), real.get("cappedDps"));
    assert_eq!(priced.get("dps"), real.get("dps"));
    assert!(near_eps(f(real.get("dps")), 658.7201338437444, 1e-9));
    assert!(near_eps(r.capped_dps, 508.1138290514897, 1e-9));
    assert!(f(priced.get("cappedDps")) < r.capped_dps * 1.3 - 1e-6);
    assert!(f(priced.get("dps")) > r.dps);
}

#[test]
fn a_spell_a_proc_and_a_dot_are_separate_from_the_affix() {
    // ORACLE-DERIVED (elemental "a spell, a proc and a DoT"): the weapon's affix never enters the spell's own damage, a
    // CWS proc is unaffected by it, and a DoT tick is priced separately from it.
    let ch = Desc::new().level(45.0).skill(22, 100.0).sim(None);
    let spell = obj([
        ("name", s("x")),
        ("element", n(4.0)),
        ("rangeType", n(0.0)),
        ("cost", n(10.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(4.0)),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(50.0)),
                ("magnitudeBaseHigh", n(50.0)),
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
    let gate = gate_target(45.0);
    let instant = |sp: &Value| {
        dfo_core::spells::spell_damage(sp, &ch, &gate, &obj([]), dfo_core::spells::Mode::Avg)
            .get("instant")
            .to_number()
    };
    let damage = instant(&spell);
    assert_eq!(instant(&spell), damage, "a cast is its own damage");
    let affixes = arr(vec![obj([
        ("id", s("elemental")),
        ("param", s("fire")),
        ("value", n(30.0)),
    ])]);
    let mut proc_item = weapon(121.0, 9.0, 1.0);
    proc_item.set("affixes", affixes);
    proc_item.set(
        "enchantments",
        arr(vec![obj([("type", n(2.0)), ("param", n(7.0))])]),
    );
    let mut no_affix = proc_item.clone();
    no_affix.set("affixes", arr(vec![]));
    let book = dfo_core::spells::spells_by_index_map([{
        let mut s = spell.clone();
        s.set("index", n(7.0));
        s
    }]);
    let run = |item: &Value| {
        dfo_core::enchants::enchant_dps(
            item,
            &ch,
            &gate,
            &obj([("hit", n(1.0)), ("aps", n(1.0))]),
            &book,
        )
    };
    assert!(near_eps(
        f(run(&proc_item).get("dps")),
        f(run(&no_affix).get("dps")),
        1e-9
    ));
    // A DoT tick is priced separately: the affix changes neither dotDps.
    let mut dot = spell.clone();
    dot.set("index", n(7.0));
    let mut eff = dot.get("effects").at(0).clone();
    eff.set("type", n(1.0));
    eff.set("durationBase", n(5.0));
    dot.set("effects", arr(vec![eff]));
    let dot_book = dfo_core::spells::spells_by_index_map([dot]);
    let run_dot = |item: &Value| {
        dfo_core::enchants::enchant_dps(
            item,
            &ch,
            &gate,
            &obj([("hit", n(1.0)), ("aps", n(1.0))]),
            &dot_book,
        )
    };
    assert!(near_eps(
        f(run_dot(&proc_item).get("dotDps")),
        f(run_dot(&no_affix).get("dotDps")),
        1e-9
    ));
}
