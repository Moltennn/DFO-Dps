//! Ported from `test/relayClaimFight.test.js` and `test/relayRealSampler.test.js`: the relay fight's accounting
//! identities, saturation, seeded replay, guards, a Potent Vs miss, a dual build, and a batch row equal to its
//! standalone fight.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/relay7.mjs` against `src/relayFight.js`).

mod ported_common;

use dfo_core::analyze::gate_target;
use dfo_core::relay_fight::{simulate_relay_fight, simulate_relay_fights};
use ported_common::*;

fn basic() -> Desc {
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

/// `gateTarget(level, { health })`.
fn gate(level: f64, health: f64) -> Value {
    gate_target(&n(level), &obj([("health", n(health))]))
}

/// `simulateRelayFight(ch, { target, health, weapon, ... })`.
fn fight(
    ch: &Value,
    item: &Value,
    target: Value,
    health: f64,
    extra: &[(&'static str, Value)],
) -> Value {
    let mut args = obj([
        ("target", target),
        ("health", n(health)),
        ("weapon", dfo_core::model_blow::weapon_of(item, false)),
    ]);
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    simulate_relay_fight(ch, &args, &book()).unwrap_or_else(|e| panic!("a relay fight: {e}"))
}

#[test]
fn a_seeded_relay_fight_keeps_the_accounting_identities() {
    // ORACLE-DERIVED: seed 7, gate level 45 health 2000, carry:false. claims 110, attacks 114, damage 2000, TTK
    // 103.79571428571428, bucket 734, tokens 3, output DPS 19.268618302434728, misses 4.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let r = fight(
        &ch,
        &item,
        gate(45.0, 2000.0),
        2000.0,
        &[("seed", n(7.0)), ("trace", b(true)), ("carry", b(false))],
    );
    assert!(r.get("kill").truthy());
    assert_eq!(f(r.get("claims")), 110.0);
    assert_eq!(f(r.get("attacks")), 114.0);
    assert_eq!(f(r.get("damageDealt")), 2000.0);
    assert_eq!(f(r.get("ttk")), 103.79571428571428);
    assert_eq!(f(r.get("time")), 103.79571428571428);
    assert_eq!(f(r.get("bucket")), 734.0);
    assert_eq!(f(r.get("tokens")), 3.0);
    assert_eq!(f(r.get("outputDps")), 19.268618302434728);
    assert_eq!(f(r.get("zeroDamage")), 4.0, "misses are not claims");
    let trace = r.get("trace").items();
    assert_eq!(trace.len(), 110);
    assert_eq!(
        f(r.get("claims")),
        trace.len() as f64,
        "one trace row per claim"
    );
    assert!(
        f(r.get("attacks")) >= f(r.get("claims")),
        "attacks >= claims"
    );
    assert!(
        trace.iter().all(|x| f(x.get("claim")) >= 1.0),
        "every submitted claim is a positive whole number"
    );
    assert_eq!(
        f(r.get("overkill")),
        f(r.get("healthClip")),
        "the killing claim's excess is the health clip"
    );
    assert_eq!(
        f(r.get("clipped")),
        f(r.get("capClip")) + f(r.get("bucketClip")) + f(r.get("healthClip")),
        "clipped is the three clips"
    );
    assert_eq!(
        f(r.get("damageDealt")) + f(r.get("clipped")) + f(r.get("refusedDamage")),
        f(r.get("offered")),
        "nothing is lost: accepted + clipped + refused = offered"
    );
    assert_eq!(
        f(r.get("ttk")),
        f(trace.last().expect("a claim").get("t")),
        "the kill time is the last claim's"
    );
    assert_eq!(f(r.get("remainingHealth")), 0.0);
    // The first and last claim rows are pinned, so the stream itself is the JS's.
    assert_eq!(f(trace[0].get("claim")), 23.0);
    assert_eq!(f(trace[0].get("t")), 0.36612244897959184);
    assert_eq!(f(trace[0].get("got")), 23.0);
    assert_eq!(f(trace[0].get("bucket")), 727.0);
    assert_eq!(f(trace[0].get("hp")), 1977.0);
    assert_eq!(f(trace.last().expect("a claim").get("claim")), 17.0);
    assert_eq!(f(trace.last().expect("a claim").get("got")), 16.0);
}

#[test]
fn a_build_over_the_refill_is_limited_by_the_bucket_and_the_excess_is_clipped() {
    // ORACLE-DERIVED: the heavy build against a level-1 gate (ref 6: depth 90, rate 18, cap 72), seed 7, health 500.
    let desc = Desc::new()
        .level(30.0)
        .stat("strength", 100.0)
        .stat("agility", 70.0)
        .stat("speed", 70.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 150.0)
        .skill(34, 80.0)
        .skill(19, 50.0);
    let item = weapon(123.0, 9.0, 1.0);
    let ch = desc.sim(Some(item.clone()));
    let r = fight(&ch, &item, gate(1.0, 500.0), 500.0, &[("seed", n(7.0))]);
    assert!(r.get("kill").truthy());
    assert!(r.get("saturated").truthy());
    assert!(f(r.get("dryAt")) > 0.0);
    assert!(f(r.get("bucketClip")) > 0.0, "the bucket clips");
    assert!(f(r.get("clipped")) > f(r.get("overkill")));
    assert!(
        near_eps(f(r.get("damageDealt")), 500.0, 1e-7),
        "the relay never deals past the pool: {}",
        f(r.get("damageDealt"))
    );
    let law = r.get("law");
    assert!(
        f(r.get("bucket")) >= 0.0 && f(r.get("bucket")) <= f(law.get("depth")),
        "the bucket stays inside its depth"
    );
    assert!(
        f(r.get("tokens")) >= 0.0 && f(r.get("tokens")) <= f(law.get("hitHz")),
        "the tokens stay inside the rate"
    );
    assert!(f(r.get("clipped")) >= f(r.get("overkill")));
}

#[test]
fn a_seeded_run_replays_and_a_fractional_seed_is_refused() {
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let args = obj([
        ("target", gate(45.0, 2000.0)),
        ("health", n(2000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(11.0)),
    ]);
    let a = simulate_relay_fight(&ch, &args, &book()).expect("a fight");
    let b = simulate_relay_fight(&ch, &args, &book()).expect("a fight");
    assert_eq!(a, b, "the same seed replays bit for bit");
    let mut bad = args.clone();
    bad.set("seed", n(1.5));
    let err = simulate_relay_fight(&ch, &bad, &book()).expect_err("a fractional seed is refused");
    assert!(err.contains("safe integer"), "{err}");
}

#[test]
fn a_batch_lists_the_seeds_and_aggregates_every_trial() {
    // ORACLE-DERIVED: `simulateRelayFights(ch, { seeds: [1,2,3,4,5] })` kills all five.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let args = obj([
        ("target", gate(45.0, 2000.0)),
        ("health", n(2000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seeds", nums([1.0, 2.0, 3.0, 4.0, 5.0])),
    ]);
    let many = simulate_relay_fights(&ch, &args, &book()).expect("a batch");
    assert_eq!(f(many.get("trials")), 5.0);
    assert_eq!(
        many.get("seeds").items().iter().map(f).collect::<Vec<_>>(),
        [1.0, 2.0, 3.0, 4.0, 5.0]
    );
    assert_eq!(f(many.get("kills")), 5.0);
    assert_eq!(f(many.get("killProbability").get("p")), 1.0);
    assert_eq!(many.get("ttkConditional"), many.get("ttk"));
    assert_eq!(f(many.get("ttk").get("n")), 5.0);
    assert!(f(many.get("ttk").get("mean")).is_finite());
    assert!(f(many.get("damageDealt").get("mean")) > 0.0);
    assert!(f(many.get("accepted").get("mean")) > 0.0);
    assert_eq!(
        many.get("rows")
            .items()
            .iter()
            .map(|r| f(r.get("seed")))
            .collect::<Vec<_>>(),
        [1.0, 2.0, 3.0, 4.0, 5.0]
    );
}

#[test]
fn fists_are_refused_and_a_synthetic_second_echo_is_refused() {
    // ORACLE-DERIVED: "fist scheduling" for a bare build; one real Many Endings is supported; a second is refused.
    let target = gate(45.0, 2000.0);
    let fists = basic().sim(None);
    let err = simulate_relay_fight(
        &fists,
        &obj([("target", target.clone()), ("health", n(2000.0))]),
        &book(),
    )
    .expect_err("fists are refused");
    assert!(err.contains("fist scheduling"), "{err}");

    let mut echo_item = weapon(121.0, 9.0, 1.0);
    echo_item.set("rarity", s("rare"));
    echo_item.set("imprint", s("warp-edge"));
    let echo_ch = basic().sim(Some(echo_item.clone()));
    let echo = fight(
        &echo_ch,
        &echo_item,
        target.clone(),
        2000.0,
        &[("seed", n(1.0))],
    );
    assert!(
        f(echo.get("claims")) > 0.0,
        "a real Many Endings build is supported"
    );
    let second = simulate_relay_fight(
        &echo_ch,
        &obj([
            ("target", target.clone()),
            ("health", n(2000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&echo_item, false)),
            (
                "imprints",
                arr(vec![obj([("kind", s("echo")), ("chance", n(10.0))])]),
            ),
        ]),
        &book(),
    )
    .expect_err("a second echo is refused");
    assert!(second.contains("more than one Many Endings"), "{second}");
    // Many Endings requires a relay body before the first RNG draw.
    for relay_body in [Value::Undefined, b(false), s("no")] {
        let mut no_relay = target.clone();
        no_relay.set("relayBody", relay_body.clone());
        let err = simulate_relay_fight(
            &echo_ch,
            &obj([
                ("target", no_relay),
                ("health", n(2000.0)),
                ("weapon", dfo_core::model_blow::weapon_of(&echo_item, false)),
            ]),
            &book(),
        )
        .expect_err("Many Endings needs a relay body");
        assert!(err.contains("relay"), "relayBody {relay_body:?}: {err}");
    }
}

#[test]
fn a_dual_wield_relay_fight_claims_both_hands_through_the_same_engine() {
    // ORACLE-DERIVED: a dual build's trace names both hands and the claims still sum to the pool. The exact stream is
    // pinned in `tests/relay_fight.rs`; this keeps the hand coverage.
    let item = weapon(121.0, 9.0, 1.0);
    let mut off = item.clone();
    off.set("equipSlot", n(21.0));
    let mut ch = basic().sim(Some(item.clone()));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let r = fight(
        &ch,
        &item,
        gate(45.0, 2000.0),
        2000.0,
        &[("seed", n(7.0)), ("trace", b(true)), ("dual", b(true))],
    );
    let trace = r.get("trace").items();
    assert!(!trace.is_empty());
    let hands: std::collections::BTreeSet<String> =
        trace.iter().map(|x| x.get("hand").to_js_string()).collect();
    assert_eq!(hands.len(), 2, "both hands claim: {hands:?}");
    assert!(
        near_eps(f(r.get("damageDealt")), 2000.0, 1e-7),
        "the pool is dealt: {}",
        f(r.get("damageDealt"))
    );
}

#[test]
fn a_potent_vs_miss_is_a_positive_damage_claim_not_skipped() {
    // ORACLE-DERIVED: a Potent Vs miss is `formulaPositive` and claims 5; the fight's own `zeroDamage` counts only
    // non-positive blows. A Potent Vs build against a daedra body must claim on the misses too.
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let ch = basic().sim(Some(item.clone()));
    // A relay gate with the daedra mobile type the Potent Vs row matches.
    let mut target = gate(45.0, 2000.0);
    target.set("mobileType", n(25.0));
    let r = fight(
        &ch,
        &item,
        target,
        2000.0,
        &[("seed", n(7.0)), ("trace", b(true))],
    );
    let trace = r.get("trace").items();
    let misses: Vec<_> = trace.iter().filter(|x| !x.get("hit").truthy()).collect();
    assert!(!misses.is_empty(), "the seed stream has misses");
    assert!(
        misses.iter().all(|x| f(x.get("claim")) == 5.0),
        "a Potent Vs miss claims 5"
    );
}

#[test]
fn a_batch_row_equals_its_standalone_fight() {
    // The tier cache may be shared across a batch; every row must still equal its standalone `simulateRelayFight`.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let seeds = [1.0, 2.0, 3.0];
    let args = obj([
        ("target", gate(45.0, 2000.0)),
        ("health", n(2000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seeds", nums(seeds)),
        ("trace", b(true)),
    ]);
    let batch = simulate_relay_fights(&ch, &args, &book()).expect("a batch");
    for row in batch.get("rows").items() {
        let mut one = obj([
            ("target", gate(45.0, 2000.0)),
            ("health", n(2000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
            ("seed", row.get("seed").clone()),
            ("trace", b(true)),
        ]);
        one.set("carry", row.get("carry").clone());
        let standalone = simulate_relay_fight(&ch, &one, &book()).expect("a fight");
        assert_eq!(
            row.get("trace"),
            standalone.get("trace"),
            "seed {}",
            f(row.get("seed"))
        );
        assert_eq!(row.get("damageDealt"), standalone.get("damageDealt"));
        assert_eq!(row.get("claims"), standalone.get("claims"));
    }
}

#[test]
fn ranged_builds_an_event_seam_durability_and_a_non_relay_target_are_refused_or_null() {
    // ORACLE-DERIVED (relayClaimFight 4 "the guards"): a bow or gun on either hand is refused; the events seam is a
    // test-only option; durability is refused on both the single and the batch entry; a non-relay target is null.
    let target = gate(45.0, 2000.0);
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let w = dfo_core::model_blow::weapon_of(&item, false);
    let args = |extra: &[(&str, Value)]| {
        let mut a = obj([
            ("target", target.clone()),
            ("health", n(2000.0)),
            ("weapon", w.clone()),
        ]);
        for (k, v) in extra {
            a.set(k, v.clone());
        }
        a
    };

    // A bow (130) and a gun (562) on the main hand are refused before any fight.
    for template in [130.0, 562.0] {
        let ranged = weapon(template, 9.0, 1.0);
        let rch = basic().sim(Some(ranged.clone()));
        let err = simulate_relay_fight(
            &rch,
            &args(&[("weapon", dfo_core::model_blow::weapon_of(&ranged, false))]),
            &book(),
        )
        .expect_err("a ranged main hand is refused");
        assert!(
            err.contains("bow and gun builds are not supported"),
            "{err}"
        );
    }
    // A ranged OFF hand cannot fall through to a melee exchange either.
    let mut mixed = basic().sim(Some(item.clone()));
    let mut off_gun = weapon(562.0, 9.0, 1.0);
    off_gun.set("equipSlot", n(21.0));
    mixed.set("offWeapon", off_gun);
    mixed.set("_dual", b(true));
    let err = simulate_relay_fight(&mixed, &args(&[("dual", b(true))]), &book())
        .expect_err("a ranged off hand is refused");
    assert!(
        err.contains("bow and gun builds are not supported"),
        "{err}"
    );

    // The events list is the branded test seam, not a production option.
    let err = simulate_relay_fight(&ch, &args(&[("events", arr(vec![]))]), &book())
        .expect_err("events are a test-only option");
    assert!(err.contains("test-only option"), "{err}");

    // Durability is refused on the single fight and on the batch that runs it.
    let err = simulate_relay_fight(&ch, &args(&[("durability", b(true))]), &book())
        .expect_err("relay durability is not supported");
    assert!(err.contains("relay durability is not supported"), "{err}");
    assert!(err.contains("pass durability: false"), "{err}");
    let err = simulate_relay_fights(
        &ch,
        &args(&[("durability", b(true)), ("trials", n(2.0))]),
        &book(),
    )
    .expect_err("the batch refuses relay durability");
    assert!(err.contains("relay durability is not supported"), "{err}");

    // A non-relay target keeps the established null contract, even with durability set.
    let plain = obj([("level", n(1.0)), ("maxHealth", n(100.0))]);
    assert_eq!(
        simulate_relay_fight(
            &ch,
            &obj([
                ("target", plain),
                ("health", n(100.0)),
                ("weapon", w.clone()),
                ("durability", b(true)),
            ]),
            &book(),
        )
        .expect("a non-relay target is not a fight"),
        Value::Null
    );
}

#[test]
fn a_censored_batch_and_a_killing_batch_agree_on_their_aggregates() {
    // ORACLE-DERIVED (relayClaimFight 9): 20 seeds, a 2 s horizon: 20 censored, killProbability 0, ttk/ttkConditional/
    // killDps null, time mean 2, terminations.horizon 20, outputDps n 20 mean 17.3. A 3600 s horizon kills all 20:
    // killProbability 1, terminations.kill 20, ttk n 20 mean 109.28755102040812, and every row's outputDps is its killDps.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let seeds = nums((1..=20).map(f64::from));
    let w = dfo_core::model_blow::weapon_of(&item, false);
    let censored = simulate_relay_fights(
        &ch,
        &obj([
            ("target", gate(45.0, 2000.0)),
            ("health", n(2000.0)),
            ("weapon", w.clone()),
            ("seeds", seeds.clone()),
            ("maxSeconds", n(2.0)),
            ("maxBlows", n(100.0)),
        ]),
        &book(),
    )
    .expect("a censored batch");
    assert_eq!(f(censored.get("kills")), 0.0);
    assert_eq!(f(censored.get("censored")), 20.0);
    assert_eq!(f(censored.get("killProbability").get("p")), 0.0);
    assert!(censored.get("ttk").is_nullish());
    assert!(censored.get("ttkConditional").is_nullish());
    assert!(censored.get("killDps").is_nullish());
    assert_eq!(f(censored.get("time").get("mean")), 2.0);
    assert_eq!(f(censored.get("terminations").get("horizon")), 20.0);
    assert_eq!(f(censored.get("outputDps").get("n")), 20.0);
    assert!(f(censored.get("outputDps").get("mean")) > 0.0);

    let killed = simulate_relay_fights(
        &ch,
        &obj([
            ("target", gate(45.0, 2000.0)),
            ("health", n(2000.0)),
            ("weapon", w),
            ("seeds", seeds),
            ("maxSeconds", n(3600.0)),
        ]),
        &book(),
    )
    .expect("a killing batch");
    assert_eq!(f(killed.get("kills")), 20.0);
    assert_eq!(f(killed.get("killProbability").get("p")), 1.0);
    assert_eq!(f(killed.get("terminations").get("kill")), 20.0);
    assert_eq!(f(killed.get("ttk").get("n")), 20.0);
    assert_eq!(f(killed.get("outputDps").get("n")), 20.0);
    assert!(near_eps(
        f(killed.get("ttk").get("mean")),
        109.28755102040812,
        1e-9
    ));
    for row in killed.get("rows").items() {
        assert!(near_eps(
            f(row.get("outputDps")),
            f(row.get("killDps")),
            1e-9
        ));
    }
}

#[test]
fn a_miss_the_horizon_and_a_kill_mark_three_different_clocks() {
    // ORACLE-DERIVED (relayClaimFight 8): a first-attack miss with a one-blow budget stops on maxBlows at that attack
    // (claims 0, time == lastAttackAt, censoredAt == time); a trailing miss stops on the horizon at 2 s; a kill's time is
    // the killing claim's.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let target = gate(45.0, 2000.0);
    let base = |extra: &[(&str, Value)]| {
        let mut a = obj([
            ("target", target.clone()),
            ("health", n(2000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]);
        for (k, v) in extra {
            a.set(k, v.clone());
        }
        a
    };

    // A first attack that misses: the blow budget stops the fight at that attack.
    let none = (1..=500)
        .find_map(|seed| {
            let r = simulate_relay_fight(
                &ch,
                &base(&[
                    ("seed", n(f64::from(seed))),
                    ("maxSeconds", n(2.0)),
                    ("maxBlows", n(1.0)),
                ]),
                &book(),
            )
            .expect("a fight");
            (f(r.get("claims")) == 0.0).then_some(r)
        })
        .expect("a first-attack miss");
    assert!(!none.get("kill").truthy());
    assert_eq!(f(none.get("claims")), 0.0);
    assert_eq!(f(none.get("attacks")), 1.0);
    assert_eq!(
        f(none.get("claimTime")),
        0.0,
        "the claim engine saw no claim"
    );
    assert_eq!(none.get("termination"), &s("maxBlows"));
    assert_eq!(none.get("time"), none.get("lastAttackAt"));
    assert!(f(none.get("time")) > 0.0 && f(none.get("time")) < 2.0);
    assert_eq!(f(none.get("outputDps")), 0.0);
    assert!(none.get("ttk").is_nullish());
    assert!(none.get("killDps").is_nullish());
    assert!(none.get("censored").truthy());
    assert_eq!(none.get("censoredAt"), none.get("time"));

    // A trailing miss inside the horizon: elapsed is the horizon, not the last claim.
    let trail = (1..=500)
        .find_map(|seed| {
            let r = simulate_relay_fight(
                &ch,
                &base(&[
                    ("seed", n(f64::from(seed))),
                    ("maxSeconds", n(2.0)),
                    ("maxBlows", n(100.0)),
                ]),
                &book(),
            )
            .expect("a fight");
            (!r.get("kill").truthy()
                && f(r.get("claims")) > 0.0
                && f(r.get("claimTime")) < f(r.get("lastAttackAt")))
            .then_some(r)
        })
        .expect("a fight with a trailing miss");
    assert_eq!(trail.get("termination"), &s("horizon"));
    assert_eq!(f(trail.get("time")), 2.0);
    assert!(f(trail.get("claimTime")) < f(trail.get("lastAttackAt")));
    assert!(f(trail.get("lastAttackAt")) < f(trail.get("time")));
    assert!(f(trail.get("attacks")) > f(trail.get("claims")));
    assert!(near_eps(
        f(trail.get("outputDps")),
        f(trail.get("damageDealt")) / 2.0,
        1e-9
    ));
    assert!(f(trail.get("outputDps")) < f(trail.get("damageDealt")) / f(trail.get("claimTime")));

    // A kill: elapsed is the killing claim, and the relay never deals past the pool.
    let kill = (1..=100)
        .find_map(|seed| {
            let r = simulate_relay_fight(
                &ch,
                &base(&[
                    ("seed", n(f64::from(seed))),
                    ("health", n(500.0)),
                    ("maxSeconds", n(3600.0)),
                ]),
                &book(),
            )
            .expect("a fight");
            r.get("kill").truthy().then_some(r)
        })
        .expect("a killing fight");
    assert_eq!(kill.get("termination"), &s("kill"));
    assert_eq!(kill.get("time"), kill.get("ttk"));
    assert_eq!(kill.get("claimTime"), kill.get("ttk"));
    assert_eq!(kill.get("lastAttackAt"), kill.get("ttk"));
    assert!(!kill.get("censored").truthy());
    assert!(kill.get("censoredAt").is_nullish());
    assert!(near_eps(f(kill.get("damageDealt")), 500.0, 1e-7));
    assert!(near_eps(
        f(kill.get("outputDps")),
        f(kill.get("killDps")),
        1e-9
    ));
}

#[test]
fn a_potent_vs_build_claims_on_all_twenty_attacks_including_its_misses() {
    // ORACLE-DERIVED (relayClaimFight 11): a Potent Vs build with a 20-blow budget makes 20 attacks and 20 claims, the
    // miss claims 5, `got` is positive, and `zeroDamage` is 0 (a miss is not a zero claim once the payload rides).
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let ch = basic().sim(Some(item.clone()));
    let r = fight(
        &ch,
        &item,
        gate(45.0, 2000.0),
        2000.0,
        &[("seed", n(1.0)), ("trace", b(true)), ("maxBlows", n(20.0))],
    );
    assert_eq!(f(r.get("attacks")), 20.0);
    assert_eq!(f(r.get("claims")), 20.0);
    let miss = r
        .get("trace")
        .items()
        .iter()
        .find(|x| !x.get("hit").truthy() && f(x.get("claim")) > 0.0)
        .expect("the Potent Vs miss sent a claim");
    assert_eq!(f(miss.get("claim")), 5.0);
    assert!(f(miss.get("got")) > 0.0);
    assert_eq!(f(r.get("zeroDamage")), 0.0);
}
