//! Ported from `test/stochasticObjectives.test.js`: the sampled objective layer's named rows, plus pairedDifference's
//! small-pair guard.
//!
//! LOCAL INVARIANTS on the sampled machinery the JS file pins. `tests/relay_fight.rs` holds the objective vectors; these
//! keep the row metadata, the censoring guard and the paired-difference quantile alive with one 1,000-trial sampled run
//! (a few seconds, as the JS file is in the HEAVY list).

mod ported_common;

use dfo_core::objectives::{evaluate_objective, OBJECTIVE_IDS};
use ported_common::*;

const MIN_STOCHASTIC_TRIALS: f64 = 1000.0;

fn scenario() -> Value {
    obj([
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("gameBuild", s("14512")),
    ])
}

fn max_character(template: f64) -> Value {
    let book = book();
    let mut profiles = dfo_core::maxprofile::Profiles::new(&book);
    profiles
        .max_character(&n(template), &obj([("gameBuild", s("14512"))]))
        .expect("a legal max profile")
}

fn with(mut base: Value, extra: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    for (k, v) in extra {
        base.set(k, v);
    }
    base
}

#[test]
fn the_old_four_objectives_are_unchanged() {
    assert_eq!(
        OBJECTIVE_IDS,
        ["snapshot", "fight", "relay", "relay-ceiling"]
    );
}

#[test]
fn kill_probability_names_its_metric_damage_mode_and_wilson_interval() {
    let kp = evaluate_objective(
        &max_character(126.0),
        &with(
            scenario(),
            [
                ("objective", s("kill-probability")),
                ("target", reference_foe(45.0, "tough")),
                ("health", n(500.0)),
                ("trials", n(MIN_STOCHASTIC_TRIALS)),
                ("maxSeconds", n(0.4)),
            ],
        ),
        &book(),
    )
    .expect("a sampled objective");
    assert_eq!(kp.get("objective"), &s("kill-probability"));
    assert_eq!(kp.get("metric"), &s("kill-probability"));
    assert_eq!(kp.get("unit"), &s("probability"));
    assert_eq!(f(kp.get("n")), MIN_STOCHASTIC_TRIALS);
    assert_eq!(f(kp.get("horizonSeconds")), 0.4);
    assert_eq!(kp.get("damageMode"), &s("uncapped"));
    assert_eq!(kp.get("detail").get("damageMode"), &s("uncapped"));
    let ci = kp.get("ci");
    assert_eq!(ci.get("metric"), &s("kill-probability"));
    assert_eq!(ci.get("method"), &s("wilson"));
    assert_eq!(f(ci.get("n")), f(kp.get("n")));
    let value = f(kp.get("value"));
    assert!(near(
        value,
        f(kp.get("detail").get("kills")) / f(kp.get("n"))
    ));
    assert!(f(ci.get("lo")) <= value && value <= f(ci.get("hi")));
    assert!(near(
        f(kp.get("detail").get("censored")),
        f(kp.get("n")) - f(kp.get("detail").get("kills"))
    ));
}

#[test]
fn fewer_than_the_declared_minimum_trials_is_refused() {
    let err = evaluate_objective(
        &max_character(126.0),
        &with(
            scenario(),
            [
                ("objective", s("stochastic-ttk")),
                ("target", reference_foe(45.0, "tough")),
                ("health", n(500.0)),
                ("trials", n(MIN_STOCHASTIC_TRIALS - 1.0)),
                ("maxSeconds", n(0.63)),
            ],
        ),
        &book(),
    )
    .expect_err("fewer than 1,000 trials is refused");
    assert!(err.contains("at least 1000 trials"), "{err}");
}

#[test]
fn the_relay_walk_ranks_127_over_126() {
    // ORACLE-DERIVED (stochasticOrdering "3.8 ordering guard"): the expected-value `relay` walk ranks 127 (217.36) above
    // 126 (200.86) at gate 45, pool 2000. The sampled `stochastic-relay` reversal is its own test (heavy).
    use dfo_core::objectives::rank_builds;
    let entries = [
        obj([("id", n(126.0)), ("ch", max_character(126.0))]),
        obj([("id", n(127.0)), ("ch", max_character(127.0))]),
    ];
    let args = obj([
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("objective", s("relay")),
        (
            "target",
            dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined),
        ),
        ("health", n(2000.0)),
    ]);
    let ranked = rank_builds(&entries, &args, &book()).expect("the ranking");
    let ids: Vec<f64> = ranked
        .get("rows")
        .items()
        .iter()
        .map(|r| f(r.get("id")))
        .collect();
    assert_eq!(ids, [127.0, 126.0], "127 ranks over 126");
    assert!(f(ranked.get("rows").at(0).get("value")) > f(ranked.get("rows").at(1).get("value")));
    assert!((f(ranked.get("rows").at(0).get("value")) - 217.36).abs() < 0.01);
    assert!((f(ranked.get("rows").at(1).get("value")) - 200.86).abs() < 0.01);
}

#[test]
fn the_sampled_relay_reverses_the_walk_126_over_127() {
    // ORACLE-DERIVED (stochasticOrdering "3.8 ordering guard"): `stochastic-relay`, gate 45, pool 2000, 1000 trials,
    // 10 s horizon: 126 (216.87) ranks over 127 (215.96), a paired TTK separation of -0.0365 s over 996 both-kill seeds.
    // ~3 s: this and the objectives file are the slow ported tests.
    use dfo_core::objectives::{paired_difference, rank_builds};
    let entries = [
        obj([("id", n(126.0)), ("ch", max_character(126.0))]),
        obj([("id", n(127.0)), ("ch", max_character(127.0))]),
    ];
    let args = obj([
        ("core", s("overhaul")),
        ("rri", b(true)),
        ("passiveOn", b(true)),
        ("stacks", n(5.0)),
        ("objective", s("stochastic-relay")),
        (
            "target",
            dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined),
        ),
        ("health", n(2000.0)),
        ("trials", n(1000.0)),
        ("maxSeconds", n(10.0)),
    ]);
    let ranked = rank_builds(&entries, &args, &book()).expect("the ranking");
    let ids: Vec<f64> = ranked
        .get("rows")
        .items()
        .iter()
        .map(|r| f(r.get("id")))
        .collect();
    assert_eq!(ids, [126.0, 127.0], "the sampled relay reverses the walk");
    let by_id = |id: f64| {
        ranked
            .get("rows")
            .items()
            .iter()
            .find(|r| f(r.get("id")) == id)
            .expect("a row")
            .clone()
    };
    for row in ranked.get("rows").items() {
        assert_eq!(row.get("objective"), &s("stochastic-relay"));
        assert_eq!(row.get("metric"), &s("kill-rate"));
        assert_eq!(f(row.get("n")), 1000.0);
        assert_eq!(f(row.get("horizonSeconds")), 10.0);
        assert!(f(row.get("killProbability").get("p")) > 0.99);
    }
    let diff =
        paired_difference(&by_id(126.0), &by_id(127.0), &obj([])).expect("the paired difference");
    assert_eq!(diff.get("metric"), &s("ttk"));
    assert!(f(diff.get("n")) > 900.0);
    assert!(!diff.get("containsZero").truthy());
    assert!(f(diff.get("hi")) < 0.0, "126's TTK is shorter");
    assert!(near_eps(f(diff.get("mean")), -0.036463149250063616, 1e-6));
}
