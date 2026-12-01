//! Ported from `test/relayFight.test.js` §62-127 (the saturation relations through `simulateAllowance`),
//! `test/relayEchoDifferential.test.js` §48-50 (the echo marginal is 10% of the positive-blow mass) and
//! `test/relayProcTtk.test.js` §113-137 (a proc build kills faster than the same build without its procs).
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/relayFightSat.mjs` against `src/allowance.js`).

mod ported_common;

use dfo_core::allowance::{allowance_law, simulate_allowance, Kind, SimParams, Stream};
use ported_common::*;

fn stream(per_claim: f64) -> Stream {
    Stream {
        kind: Kind::Blow,
        name: None,
        per_claim,
        interval: 0.5,
        start: Some(0.5),
    }
}

#[test]
fn saturation_below_the_refill_the_build_sets_the_pace_above_it_the_relay_does() {
    // ORACLE-DERIVED: level 45 law (depth 750, rate 150, cap 600, hitHz 4); a 0.5 s claim.
    let law = allowance_law(45.0);
    assert_eq!(law.depth, 750.0);
    assert_eq!(law.rate, 150.0);
    assert_eq!(law.cap, 600.0);
    assert_eq!(law.hit_hz, 4.0);
    let at = |c: f64| {
        let streams = [stream(c)];
        simulate_allowance(&SimParams::new(12000.0, law, &streams)).expect("a run")
    };
    let below = at(60.0); // 120/s offered, under the 150/s refill
    assert!(
        below.dry_at.is_none(),
        "below the refill the bucket is never touched"
    );
    assert!(below.killed);
    assert!(
        below.fight_seconds >= 12000.0 / 120.0 - 1e-9,
        "the build kills at its own offered rate"
    );
    let at_rate = at(75.0); // 150/s: exactly the refill
    assert!(at_rate.killed);
    assert!(
        at_rate.fight_seconds <= below.fight_seconds * 0.85,
        "at the refill it is faster: {} vs {}",
        at_rate.fight_seconds,
        below.fight_seconds
    );
    let above = at(200.0); // 400/s: the bucket drains at once
    assert!(
        (above.fight_seconds - (12000.0 - 750.0) / 150.0).abs() < 1.5,
        "above it the relay sets the pace: {}",
        above.fight_seconds
    );
    // The exact JS figures.
    assert_eq!(below.fight_seconds, 100.0);
    assert_eq!(at_rate.fight_seconds, 80.0);
    assert!((above.fight_seconds - 75.5).abs() < 1e-9);
}

#[test]
fn the_echo_marginal_is_ten_percent_of_the_positive_blow_mass() {
    // ORACLE-DERIVED (relayEchoDifferential 48-50): with one 10% echo power, the echo-eligible mass over the landed-hit
    // mass is 0.1.
    use dfo_core::blow_outcomes::blow_fight_tier;
    let item = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("rarity", s("rare"));
        it.set("imprint", s("warp-edge"));
        it
    };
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
    let tier = blow_fight_tier(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
    )
    .expect("a tier");
    let local_echo: f64 = tier
        .outcomes
        .iter()
        .filter(|o| o.echo_mask > 0)
        .map(|o| o.p)
        .sum();
    let hit_mass: f64 = tier.outcomes.iter().filter(|o| o.hit).map(|o| o.p).sum();
    assert!(hit_mass > 0.0);
    assert!(
        near_eps(local_echo / hit_mass, 0.1, 1e-9),
        "echo among landed blows {}/{}",
        local_echo,
        hit_mass
    );
}

#[test]
fn a_proc_build_kills_faster_than_the_same_build_without_its_procs() {
    // ORACLE-DERIVED (relayProcTtk 113-137): 24 seeds, an 8000-HP pool, a level-45 gate; the proc build's mean TTK is
    // more than 5% under the plain build's.
    use dfo_core::analyze::gate_target;
    use dfo_core::relay_fight::simulate_relay_fight;
    use dfo_core::spells::spells_by_index_map;
    let spell = obj([
        ("name", s("Relay 1")),
        ("index", n(1.0)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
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
    let book = spells_by_index_map([spell]);
    let item = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
        );
        it
    };
    let plain = weapon(121.0, 9.0, 1.0);
    let d = Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0);
    let with_ch = d.sim(Some(item.clone()));
    let without_ch = d.sim(Some(plain.clone()));
    let gate = gate_target(&n(45.0), &obj([("health", n(8000.0))]));
    let run = |ch: &Value, it: &Value, seed: f64| {
        simulate_relay_fight(
            ch,
            &obj([
                ("target", gate.clone()),
                ("health", n(8000.0)),
                ("weapon", dfo_core::model_blow::weapon_of(it, false)),
                ("seed", n(seed)),
                ("maxSeconds", n(600.0)),
            ]),
            &book,
        )
        .expect("a fight")
    };
    let mut with_sum = 0.0;
    let mut without_sum = 0.0;
    for i in 0..24 {
        let seed = 0x3800 as f64 + f64::from(i) * 13.0;
        let a = run(&with_ch, &item, seed);
        let b = run(&without_ch, &plain, seed);
        assert!(a.get("kill").truthy());
        assert!(b.get("kill").truthy());
        with_sum += f(a.get("ttk"));
        without_sum += f(b.get("ttk"));
    }
    let a = with_sum / 24.0;
    let b = without_sum / 24.0;
    assert!(a < b, "the proc build kills faster: {a} vs {b}");
    assert!(
        b / a - 1.0 > 0.05,
        "a real share: {}",
        (b / a - 1.0) * 100.0
    );
}
