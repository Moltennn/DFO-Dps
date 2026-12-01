//! Ported from `test/golden-upstream.test.js`: the upstream-pinned numbers re-asserted against the SIMULATOR side. The
//! JS file asserts each fixture twice (the vendored oracle, then this project); the oracle half is lost, the local half
//! is kept here.
//!
//! LOCAL INVARIANTS on the game authors' own pins (combatStats, pcaao, twohands, bowbloom, powerceiling, mudex1). Every
//! literal was printed by the JavaScript while `test/` still existed (`node /tmp/opencode/forge/golden.mjs`).

mod ported_common;

use dfo_core::damage::{condition_multiplier, damage_modifier, pcaao_damage_modifier, Wear};
use dfo_core::dual_wield::{
    damage_ratio, dual_schedule, off_hand_burden, off_hand_damage, off_hand_to_hit, swings_ratio,
};
use dfo_core::model_blow::{
    bow_fast_damage, expected_capped, ranged_cadence, weapon_of, weapon_to_hit,
};
use dfo_core::round::unity_round;
use ported_common::*;

#[test]
fn the_classic_strength_term_and_the_longsword_range() {
    // golden (combatStats 67-80): the classic /5 strength term is 6 at Strength 80, the longsword rolls 2..16, and the
    // card's classic arm is min 8, max 22 (no armour at the card level); the swing table's StrikeUp is -4 damage / +10
    // to hit and the fist carries four enemies.
    assert_eq!(damage_modifier(80.0), 6.0);
    use dfo_core::generated::data::SWING_MODS;
    assert_eq!(
        (SWING_MODS.strike_up.damage, SWING_MODS.strike_up.to_hit),
        (-4.0, 10.0)
    );
    assert_eq!(SWING_MODS.strike_left.damage, 0.0);
    assert_eq!(SWING_MODS.strike_down.damage, 4.0);
    let ch = Desc::new()
        .level(5.0)
        .stat("strength", 80.0)
        .sim(Some(weapon(120.0, 1.0, 1.0)));
    let r = analyze(
        &ch,
        &obj([
            ("target", reference_foe(5.0, "soft")),
            ("core", s("classic")),
            ("critDamage", b(false)),
            ("fixedStrengthDamageModifier", b(false)),
            ("swing", s("StrikeLeft")),
        ]),
    );
    assert_eq!(f(r.damage.get("parts").get("strMod")), 6.0);
    assert_eq!(f(r.damage.get("parts").get("roll").at(0)), 2.0);
    assert_eq!(f(r.damage.get("parts").get("roll").at(1)), 16.0);
    assert_eq!(f(r.damage.get("min")), 8.0);
    assert_eq!(f(r.damage.get("max")), 22.0);
}

#[test]
fn fists_and_the_classic_critical_model() {
    // golden (combatStats 82-98): the fists roll floor(50/10)+1 .. floor(50/5)+1 = 6..11; a 40-point crit skill is a
    // 40% chance, +4 to hit and x1 damage multiplier in the classic core.
    let r = analyze(
        &Desc::new()
            .level(5.0)
            .skill(30, 50.0)
            .skill(34, 40.0)
            .sim(None),
        &obj([
            ("target", reference_foe(5.0, "soft")),
            ("core", s("classic")),
        ]),
    );
    assert_eq!(f(r.damage.get("parts").get("roll").at(0)), 6.0);
    assert_eq!(f(r.damage.get("parts").get("roll").at(1)), 11.0);
    assert_eq!(f(r.hit.get("crit").get("chance")), 0.4);
    assert_eq!(f(r.hit.get("crit").get("hitBonus")), 4.0);
    assert_eq!(f(r.hit.get("crit").get("damageMult")), 1.0);
    // Fists are no weapon at all.
    assert!(
        r.weapon.get("templateIndex").is_nullish(),
        "a fist has no weapon template"
    );
    // The long bow is a ranged, two-handed classic arm rolling 5..19 (the card's `isBow`/`headlineKey`/`swings` are the
    // catalog's, which the port does not expose: lost).
    let bow = analyze(
        &Desc::new()
            .level(5.0)
            .skill(30, 50.0)
            .skill(34, 40.0)
            .sim(Some(weapon(130.0, 0.0, 1.0))),
        &obj([
            ("target", reference_foe(5.0, "soft")),
            ("core", s("classic")),
        ]),
    );
    assert!(bow.weapon.get("ranged").truthy());
    assert!(bow.weapon.get("twoHanded").truthy());
    assert_eq!(f(bow.damage.get("parts").get("roll").at(0)), 5.0);
    assert_eq!(f(bow.damage.get("parts").get("roll").at(1)), 19.0);
}

#[test]
fn unity_round_is_half_to_even() {
    // golden (pcaao 80): 2.5 -> 2, 3.5 -> 4, -2.5 -> -2, 0.5 -> 0, 1.5 -> 2, 2.4999 -> 2, 2.5001 -> 3.
    let table = [2.5, 3.5, -2.5, 0.5, 1.5, 2.4999, 2.5001];
    assert_eq!(
        table.iter().map(|v| unity_round(*v)).collect::<Vec<_>>(),
        [2.0, 4.0, -2.0, 0.0, 2.0, 2.0, 3.0]
    );
}

#[test]
fn the_damage_modifiers_and_the_material_to_hit_term() {
    // golden (pcaao 86-87, 184-192): the overhaul strength term [60,50,45,100] -> [1,0,-1,5]; the material to-hit
    // [9,0,1] -> [14,0,2] (material/2 * 2 + 2); and the weapon minimums the blow is built on (a longsword 2, a claymore
    // 2, a long bow 5).
    assert_eq!(
        [60.0, 50.0, 45.0, 100.0]
            .iter()
            .map(|s| pcaao_damage_modifier(*s))
            .collect::<Vec<_>>(),
        [1.0, 0.0, -1.0, 5.0]
    );
    assert_eq!(
        [9.0, 0.0, 1.0]
            .iter()
            .map(|m| weapon_to_hit(&weapon_of(&weapon(121.0, *m, 1.0), false)))
            .collect::<Vec<_>>(),
        [14.0, 0.0, 2.0]
    );
    // The weapon minimums the blow is built on (WEAPONS[120].min, [122].min, [130].min).
    let min_of = |template: f64| {
        dfo_core::value::obj_table_get(dfo_core::generated::data::WEAPONS, &n(template))
            .expect("a weapon template")
            .min
    };
    assert_eq!(min_of(120.0), 2.0, "longsword");
    assert_eq!(min_of(122.0), 2.0, "claymore");
    assert_eq!(min_of(130.0), 5.0, "long bow");
}

#[test]
fn the_critical_strike_thresholds_are_the_simulators_model() {
    // golden (pcaao 157-160): crit / (4 - luckTerm) clamped: 100 luck + 100 crit is 50%, 50 luck + 100 crit is 25%.
    let lucky = analyze(
        &Desc::new()
            .level(5.0)
            .stat("luck", 100.0)
            .skill(34, 100.0)
            .sim(None),
        &obj([("target", reference_foe(5.0, "tough"))]),
    );
    let plain = analyze(
        &Desc::new()
            .level(5.0)
            .stat("luck", 50.0)
            .skill(34, 100.0)
            .sim(None),
        &obj([("target", reference_foe(5.0, "tough"))]),
    );
    assert_eq!(f(lucky.hit.get("crit").get("chance")), 0.5);
    assert_eq!(f(plain.hit.get("crit").get("chance")), 0.25);
}

#[test]
fn the_condition_bands_multiply_a_blow_by_the_documented_factor() {
    // golden (pcaao 207-210, the simulator half): without the wear module the >= 92 band is x1.0 (no edge bonus), so a
    // blade at 95% is unaffected; a blade under 6% is x0.25 (half to even: 10 x 0.25 = 2.5 -> 2). With the sharp-edge
    // flag the documented 1.3/1.1 bands apply.
    let blade = |pct: f64| Wear {
        condition_percent: Some(pct),
        condition_pct: pct / 100.0,
        blunt: false,
    };
    let blunt = |pct: f64| Wear {
        condition_percent: Some(pct),
        condition_pct: pct / 100.0,
        blunt: true,
    };
    assert_eq!(
        condition_multiplier(Some(&blade(95.0)), false),
        1.0,
        "no edge bonus without the wear module"
    );
    assert_eq!(condition_multiplier(Some(&blade(70.0)), false), 1.0);
    assert_eq!(condition_multiplier(Some(&blade(3.0)), false), 0.25);
    assert_eq!(
        unity_round(10.0 * condition_multiplier(Some(&blade(3.0)), false)),
        2.0
    );
    assert_eq!(
        condition_multiplier(Some(&blade(95.0)), true),
        1.3,
        "the sharp-edge band"
    );
    assert_eq!(condition_multiplier(Some(&blunt(95.0)), true), 1.1);
    // The same bands on a real blow: with no wear module a blade at 95% is the whole one, and a blade at 3% cuts under
    // 30% of it.
    let avg_at = |pct: f64| {
        analyze(
            &Desc::new()
                .level(30.0)
                .stat("strength", 60.0)
                .sim(Some(weapon(121.0, 9.0, pct / 100.0))),
            &obj([
                ("target", reference_foe(30.0, "tough")),
                ("core", s("overhaul")),
            ]),
        )
        .damage
        .get("avg")
        .to_number()
    };
    let whole = avg_at(100.0);
    assert!(
        near_eps(avg_at(95.0), whole, 1e-9),
        "the >= 92 band is x1.0 here"
    );
    assert!(avg_at(3.0) < whole * 0.3, "a broken blade cuts a quarter");
}

#[test]
fn the_dual_wield_constants_and_the_pinned_ratios() {
    // golden (twohands 145-183): the off-hand to-hit table [-10,-7,-6,-5,-5,-4,-3,0,0] over the agility list, the
    // off-hand damage [0,-3,1,2,3,6,10], a quarter more swings (ratio 1.25) at period 1.6.
    assert_eq!(
        [0.0, 30.0, 44.0, 45.0, 50.0, 55.0, 70.0, 100.0, 140.0]
            .iter()
            .map(|a| off_hand_to_hit(*a))
            .collect::<Vec<_>>(),
        [-10.0, -7.0, -6.0, -5.0, -5.0, -4.0, -3.0, 0.0, 0.0]
    );
    assert_eq!(
        [0.0, -3.0, 1.0, 2.0, 4.0, 8.0, 13.0]
            .iter()
            .map(|d| off_hand_damage(*d))
            .collect::<Vec<_>>(),
        [0.0, -3.0, 1.0, 2.0, 3.0, 6.0, 10.0]
    );
    let matched = dual_schedule(0.2, 0.2, 1.0);
    assert!(near_eps(swings_ratio(&matched), 1.25, 1e-12));
    assert!(near_eps(matched.period, 8.0 * 0.2, 1e-12));
    // The pinned damage edge: 0.65 a lead blow, (0.65 + offHandToHit(50)/100) x 0.8 for the off hand at Agility 50, i.e.
    // x1.06..x1.11 over one weapon.
    let edge = damage_ratio(
        &matched,
        0.65,
        (0.65 + off_hand_to_hit(50.0) / 100.0) * dfo_core::generated::hands_law::DUAL.off_damage,
    );
    assert!(
        edge > 1.06 && edge < 1.11,
        "the pinned damage edge x{edge:.3}"
    );
    // A longsword pair is felt in the off hand: the game's own expectation 5 / (4 + 2 x (burden - 1)).
    let burden = off_hand_burden(4.5, 50.0);
    assert!(near_eps(
        swings_ratio(&dual_schedule(0.2, 0.2, burden)),
        5.0 / (4.0 + 2.0 * (burden - 1.0)),
        1e-12
    ));
    assert!(
        swings_ratio(&dual_schedule(0.2, 0.2, burden)) < 1.22,
        "the off arm is slower"
    );
    // The model: a matched pair is tempo, not twice the damage (x1.05..x1.13, swings x1.25).
    let single = analyze(
        &Desc::new()
            .level(45.0)
            .stat("strength", 50.0)
            .stat("agility", 50.0)
            .stat("speed", 50.0)
            .skill(28, 60.0)
            .skill(34, 0.0)
            .sim(Some(weapon(113.0, 9.0, 1.0))),
        &obj([("target", reference_foe(45.0, "tough"))]),
    );
    let mut dual_ch = Desc::new()
        .level(45.0)
        .stat("strength", 50.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .skill(28, 60.0)
        .skill(34, 0.0)
        .sim(Some(weapon(113.0, 9.0, 1.0)));
    let mut off = dual_ch.get("weapon").clone();
    off.set("equipSlot", n(21.0));
    dual_ch.set("offWeapon", off);
    let dual = analyze(
        &dual_ch,
        &obj([("target", reference_foe(45.0, "tough")), ("dual", b(true))]),
    );
    let ratio = dual.dps / single.dps;
    assert!(ratio > 1.05 && ratio < 1.13, "pair/single x{ratio}");
    assert!(near_eps(
        f(dual.cadence.get("aps")) / f(single.cadence.get("aps")),
        1.25,
        0.02
    ));
}

#[test]
fn the_bow_laws_are_the_simulators_own() {
    // golden (bowbloom 12-14, 61-63, 90-99): the fast-shot penalty is x0.2 a shot (BOW_FAST), a long bow lands x1.5,
    // the fast list is 50/40/30/20/10, and a spam cadence is exactly 0.2 of the paced pull. The pull never drops a
    // positive blow to nothing.
    use dfo_core::generated::bow_bloom::BOW_FAST;
    assert_eq!(
        (BOW_FAST.cut, BOW_FAST.most, BOW_FAST.within),
        (20.0, 4.0, 1.0)
    );
    // The full fast-shot list (haircut x0.2 a stack).
    assert_eq!(
        [0.0, 1.0, 2.0, 3.0, 4.0]
            .iter()
            .map(|fast| bow_fast_damage(&obj([("fast", n(*fast))]), 50.0))
            .collect::<Vec<_>>(),
        [50.0, 40.0, 30.0, 20.0, 10.0]
    );
    // bow_fast_damage: a fast-4 blow at 50 is 10 (four quick shots: x0.2), a fast-4 blow at 2 floors to 1, a long bow's
    // pull 1.5 lands x1.5, a fast-1 long bow lands 14 (x1.5 x 0.8 -> 14 for 12).
    assert_eq!(
        bow_fast_damage(&obj([("fast", n(4.0)), ("pull", n(1.0))]), 50.0),
        10.0
    );
    assert_eq!(
        bow_fast_damage(&obj([("fast", n(4.0)), ("pull", n(1.0))]), 2.0),
        1.0
    );
    assert_eq!(
        bow_fast_damage(&obj([("fast", n(0.0)), ("pull", n(1.5))]), 12.0),
        18.0
    );
    assert_eq!(
        bow_fast_damage(&obj([("fast", n(1.0)), ("pull", n(1.5))]), 12.0),
        14.0
    );
    // The spam cadence's pull is 0.2 of the paced one.
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 100.0)
        .stat("agility", 100.0)
        .stat("speed", 100.0)
        .stat("luck", 50.0)
        .skills(60.0)
        .online(true)
        .sim(Some(weapon(130.0, 9.0, 1.0)));
    let w = weapon_of(ch.get("weapon"), false);
    let paced = ranged_cadence(&ch, &w, &obj([]));
    let spam = ranged_cadence(&ch, &w, &obj([("bowSpam", b(true))]));
    assert!(f(spam.get("pull")) < f(paced.get("pull")));
    assert!(near_eps(
        f(spam.get("pull")),
        0.2 * f(paced.get("pull")),
        1e-12
    ));
}

#[test]
fn the_breach_constants_are_the_documented_law() {
    // golden ("the Breach constants"): TTK 240 s, hit-cap x12, two shields; at level 45 that is a 12 x 50 = 600 cap and a
    // 240 x 50 = 12,000 health pool.
    use dfo_core::analyze::gate_target;
    use dfo_core::generated::data::{GATE_HIT_CAP_X, GATE_SHIELDS, GATE_SHIELD_S, GATE_TTK_S};
    assert_eq!(GATE_TTK_S, 240.0);
    assert_eq!(GATE_HIT_CAP_X, 12.0);
    assert_eq!(GATE_SHIELDS, 2.0);
    assert_eq!(GATE_SHIELD_S, 3.0);
    let gate = gate_target(&n(45.0), &Value::Undefined);
    assert_eq!(f(gate.get("hitCap")), 12.0 * 50.0);
    assert_eq!(f(gate.get("maxHealth")), 240.0 * 50.0);
    assert_eq!(f(gate.get("phaseShields")), 2.0);
}

#[test]
fn the_gear_mastery_cap_is_the_registry_ceiling() {
    // golden (powerceiling 86-95): weapon gear tops out at +320%, inside the mastery registry's own BLOW_TOPS.mastery.
    use dfo_core::generated::theory::{GEAR_MASTERY_CAP, THEORY_CAPS};
    assert_eq!(GEAR_MASTERY_CAP, 320.0);
    // Inside the mastery registry's own BLOW_TOPS.mastery (400).
    const { assert!(GEAR_MASTERY_CAP <= 400.0) };
    let mastery = THEORY_CAPS
        .iter()
        .find(|row| row.channel == "Gear Long Blade")
        .expect("the gear mastery row");
    assert!(mastery.cap.starts_with("535 points"), "{}", mastery.cap);
    assert!(mastery.formula.contains("min(320"), "{}", mastery.formula);
}

#[test]
fn expected_capped_is_the_mean_of_a_clamped_uniform_roll() {
    // golden ("expectedCapped"): for each (min, max, cap), expectedCapped is the mean of min(d, cap) over d in min..=max.
    for (min, max, cap) in [
        (1.0, 6.0, 4.0),
        (3.0, 16.0, 10.0),
        (10.0, 20.0, 15.0),
        (1.0, 21.0, 600.0),
        (500.0, 900.0, 600.0),
    ] {
        let mut total = 0.0;
        let mut d: f64 = min;
        while d <= max {
            total += d.min(cap);
            d += 1.0;
        }
        let want = total / (max - min + 1.0);
        assert!(
            near_eps(expected_capped(min, max, cap), want, 1e-12),
            "cap {cap}: {} vs {want}",
            expected_capped(min, max, cap)
        );
    }
}

#[test]
fn the_mudex_rows_a_foe_is_minted_from() {
    // golden (mudex1 61-73): the Grizzly Bear (4) and rat (0) rows MUDEX restates: level, minDamage, maxDamage,
    // minHealth, maxHealth, armorValue.
    use dfo_core::boot::Boot;
    let row = |m: f64| dfo_core::mint::mint_row(m, &Boot::shipped()).expect("a minted row");
    let stats = |r: &dfo_core::generated::mint_rows::MintRowsValue| {
        [
            r.level,
            r.min_damage,
            r.max_damage,
            r.min_health,
            r.max_health,
            r.armor_value,
        ]
        .map(|v| v.expect("a pinned field"))
    };
    assert_eq!(stats(row(4.0)), [4.0, 1.0, 20.0, 50.0, 100.0, 7.0]);
    assert_eq!(stats(row(0.0)), [1.0, 1.0, 2.0, 15.0, 25.0, 8.0]);
}

#[test]
fn the_cap_clips_the_blow_and_its_echo_together() {
    // golden (manyEndings 3): a chance-100 echo on an endgame katana raises the capped blow 557.0326041666667 ->
    // 582 but never above the 600 cap; it is not the old blow + a whole second capped hit (1157.03... - 1); a build
    // with no power is unchanged; and on an ordinary foe the echo is its own x1.1 hit.
    use dfo_core::maxprofile::{max_run, Profiles};
    let spellbook = book();
    let gate = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    let mut profiles = Profiles::new(&spellbook);
    let ch = profiles
        .max_character(&n(121.0), &obj([("gameBuild", s("14512"))]))
        .expect("a max character");
    let base_args = obj([("target", gate), ("gameBuild", s("14512"))]);
    let base = max_run(&ch, &base_args, &book());
    let echo = dfo_core::maxprofile::max_run_with(
        &ch,
        &base_args,
        &obj([("imprint", obj([("kind", s("echo")), ("chance", n(100.0))]))]),
        &book(),
    );
    let cap = base.cap;
    assert_eq!(cap, 600.0);
    assert!(near_eps(base.capped_per_swing, 557.0326041666667, 1e-9));
    assert!(echo.capped_per_swing <= cap + 1e-9);
    assert!(near_eps(echo.capped_per_swing, 582.0, 1e-9));
    assert!(echo.capped_per_swing > base.capped_per_swing);
    let old = base.capped_per_swing + cap;
    assert!(echo.capped_per_swing < old - 1.0);
    // No power: unchanged, byte for byte.
    let no_change = dfo_core::maxprofile::max_run_with(&ch, &base_args, &obj([]), &book());
    assert_eq!(no_change.capped_per_swing, base.capped_per_swing);
    // An ordinary foe: the echo is its own x1.1 hit, not the claim's cap. The ratio rides the run's `rri` (maxRun's
    // scenario), which `max_run` supplies; a raw `analyze_with` without it reads a different role and 1.248.
    let plain = reference_foe(45.0, "tough");
    let raw = max_run(
        &ch,
        &obj([("target", plain.clone()), ("gameBuild", s("14512"))]),
        &book(),
    );
    let on = dfo_core::maxprofile::max_run_with(
        &ch,
        &obj([("target", plain), ("gameBuild", s("14512"))]),
        &obj([("imprint", obj([("kind", s("echo")), ("chance", n(10.0))]))]),
        &book(),
    );
    assert!(
        (on.dps / raw.dps - 1.1).abs() < 0.002,
        "ordinary foe: the echo is its own hit ({})",
        on.dps / raw.dps
    );
}

#[test]
fn a_deterministic_shield_block_is_whole_outcomes_summing_to_one() {
    // golden (shieldOutcomes 3): with a chance of 0 or 100 the block is one outcome per roll, every outcome a whole
    // number, and the probabilities sum to 1. The fixture: a 31 career (90 agi / 90 speed) with a worn cuirass and a
    // tower shield, three rolls [20,21,22] on the head.
    use dfo_core::target::{equip_armour, Item, Target};
    let mut t = Target {
        is_player: false,
        is_class: Some(false),
        career_index: Some(31.0),
        group: Some("daedra".into()),
        level: Some(30.0),
        live: dfo_core::target::Live {
            stats: [60.0, 50.0, 60.0, 90.0, 70.0, 50.0, 90.0, 80.0],
            ..Default::default()
        },
        ..Default::default()
    };
    t.armor_values = vec![0.0; 7];
    let cuirass = Item {
        is_armor: true,
        template_index: Some(102.0),
        material: Some(519.0),
        max_condition: Some(1000.0),
        current_condition: Some(800.0),
        ..Default::default()
    };
    let shield = Item {
        is_armor: true,
        template_index: Some(112.0),
        material: Some(0.0),
        max_condition: Some(1000.0),
        current_condition: Some(1000.0),
        ..Default::default()
    };
    equip_armour(&mut t, &[cuirass, shield], true);
    let w = obj([
        ("skillId", n(29.0)),
        ("min", n(20.0)),
        ("max", n(22.0)),
        ("conditionPct", n(1.0)),
    ]);
    let dist =
        dfo_core::model_blow::blow_distribution(&[20.0, 21.0, 22.0], 0.0, Some(&t), &w, &obj([]));
    let total: f64 = dist.iter().map(|(_, p)| p).sum();
    assert!(
        (total - 1.0).abs() < 1e-12,
        "the probabilities sum to 1: {total}"
    );
    for (v, _) in &dist {
        assert_eq!(*v, v.trunc(), "every outcome is a whole number: {v}");
    }
    assert_eq!(dist.len(), 5, "13/18/19/14/20");
}
