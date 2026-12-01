//! Ported from `test/echoDuplicate.test.js` (G5): a breaking weapon's Many Endings echo and the surviving same-ID weapon.
//! A surviving weapon carrying the SAME echo power ID still rolls the echo; a different power, no survivor, or a
//! what-if-only imprint on the striker does not.
//!
//! LOCAL INVARIANTS on known values. The JS's own "upstream and local agree" case is lost with the oracle; the local
//! side of every other case is ported here. Every literal marked ORACLE-DERIVED was printed by the JavaScript while
//! `test/` still existed (`node /tmp/opencode/forge/echoDuplicate.mjs` against `src/simulateFight.js`).

mod ported_common;

use dfo_core::model_blow::weapon_of;
use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{simulate_fight_cached, FightRolls};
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

fn g(cond: f64, extra: &[(&str, Value)]) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    for (k, v) in extra {
        it.set(k, v.clone());
    }
    it
}

fn warp() -> Vec<(&'static str, Value)> {
    vec![("rarity", s("rare")), ("imprint", s("warp-edge"))]
}

fn eye() -> Vec<(&'static str, Value)> {
    vec![("rarity", s("rare")), ("imprint", s("eye-of-magnus"))]
}

struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

struct Run {
    main_cond: f64,
    off_cond: f64,
    main_extra: Vec<(&'static str, Value)>,
    off_extra: Vec<(&'static str, Value)>,
    scenario: Vec<(&'static str, Value)>,
    seed: f64,
    blows: f64,
}

impl Default for Run {
    fn default() -> Self {
        Run {
            main_cond: 1.0,
            off_cond: 1000.0,
            main_extra: warp(),
            off_extra: warp(),
            scenario: vec![],
            seed: 0.0,
            blows: 1.0,
        }
    }
}

fn run(r: &Run) -> Value {
    let main = g(r.main_cond, &r.main_extra);
    let mut ch = desc().sim(Some(main.clone()));
    let mut off = g(r.off_cond, &r.off_extra);
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let mut args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(1e6)),
        ("weapon", weapon_of(&main, false)),
        ("seed", n(r.seed)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(r.blows)),
        ("dual", b(true)),
    ]);
    for (k, v) in &r.scenario {
        args.set(k, v.clone());
    }
    let mut condition = Fixed(0.1);
    simulate_fight_cached(
        &ch,
        &args,
        &book(),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        FightRolls {
            cws: None,
            condition: Some(&mut condition),
        },
    )
    .expect("a legal fight")
}

fn find(mut make: impl FnMut(f64) -> Option<Value>, max: u32) -> Option<(f64, Value)> {
    for s in 0..max {
        let seed = s as f64;
        if let Some(r) = make(seed) {
            return Some((seed, r));
        }
    }
    None
}

fn at(r: &Value, off: bool) -> &Value {
    r.get("trace").at(usize::from(off))
}

/// The echo repeats the blow as `max(1, round(blowDamage))`.
fn per_echo(e: &Value) -> f64 {
    f64::max(1.0, f(e.get("blowDamage")).round())
}

fn assert_echo_amount(e: &Value) {
    assert_eq!(
        f(e.get("echoDamage")),
        f(e.get("echoHits")) * per_echo(e),
        "only the eligible sampled hits are counted"
    );
}

#[test]
fn a_breaking_main_striker_leaves_the_same_echo_id_on_the_off_hand_alive() {
    // ORACLE-DERIVED: a breaking main blow with the duplicate off-hand warp-edge applies the echo.
    let found = find(
        |seed| {
            let r = run(&Run {
                seed,
                blows: 1.0,
                ..Default::default()
            });
            (at(&r, false).get("broke").truthy() && f(at(&r, false).get("echoApplied")) > 0.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = found.expect("a breaking main blow whose duplicate echo applies");
    let e = at(&r, false);
    assert!(
        !e.get("echoSuppressed").truthy(),
        "the off hand carries warp-edge"
    );
    assert!(f(e.get("echoHits")) > 0.0);
    assert!(f(e.get("echoDamage")) > 0.0);
    assert_echo_amount(e);
    assert!(f(r.get("echoDamage")) > 0.0);
}

#[test]
fn a_breaking_off_hand_striker_leaves_the_same_echo_id_on_the_main_hand_alive() {
    // ORACLE-DERIVED.
    let found = find(
        |seed| {
            let r = run(&Run {
                main_cond: 1000.0,
                off_cond: 1.0,
                seed,
                blows: 2.0,
                ..Default::default()
            });
            (at(&r, true).get("broke").truthy() && f(at(&r, true).get("echoApplied")) > 0.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = found.expect("a breaking off blow whose duplicate echo applies");
    let e = at(&r, true);
    assert!(!e.get("echoSuppressed").truthy());
    assert!(f(e.get("echoHits")) > 0.0);
    assert!(f(e.get("echoDamage")) > 0.0);
    assert_echo_amount(e);
}

#[test]
fn a_broken_striker_with_no_echo_on_the_survivor_suppresses_the_echo() {
    // ORACLE-DERIVED: a plain or an eye-of-magnus survivor both suppress it, and the trace shows no event.
    for off_extra in [vec![], eye()] {
        let found = find(
            |seed| {
                let r = run(&Run {
                    main_cond: 1.0,
                    off_extra: off_extra.clone(),
                    seed,
                    blows: 1.0,
                    ..Default::default()
                });
                at(&r, false).get("broke").truthy().then_some(r)
            },
            1000,
        );
        let (_seed, r) = found.expect("a breaking main blow");
        let e = at(&r, false);
        assert!(e.get("echoSuppressed").truthy());
        assert_eq!(
            f(e.get("echoHits")),
            0.0,
            "the local sample is not an upstream roll"
        );
        assert_eq!(f(e.get("echoDamage")), 0.0);
        assert_eq!(f(e.get("echoApplied")), 0.0);
    }
}

#[test]
fn a_what_if_only_echo_on_the_striker_is_not_resurrected_by_the_survivor() {
    // ORACLE-DERIVED: the striker item carries no warp-edge, so the surviving item cannot resurrect the what-if.
    let warp_edge = dfo_core::loot::power_of(&s("warp-edge"));
    let found = find(
        |seed| {
            let r = run(&Run {
                main_cond: 1.0,
                main_extra: vec![],
                off_extra: warp(),
                scenario: vec![("imprints", arr(vec![warp_edge.clone()]))],
                seed,
                blows: 1.0,
                ..Default::default()
            });
            at(&r, false).get("broke").truthy().then_some(r)
        },
        1000,
    );
    let (_seed, r) = found.expect("a break");
    let e = at(&r, false);
    assert!(
        e.get("echoSuppressed").truthy(),
        "the survivor cannot resurrect the what-if"
    );
    assert_eq!(f(e.get("echoHits")), 0.0);
    assert_eq!(f(e.get("echoApplied")), 0.0);
}

#[test]
fn a_no_break_duplicate_id_control_keeps_the_echo() {
    // ORACLE-DERIVED: with two identical warp-edge pieces and no break, the echo applies.
    let found = find(
        |seed| {
            let r = run(&Run {
                main_cond: 1000.0,
                off_cond: 1000.0,
                seed,
                blows: 5.0,
                ..Default::default()
            });
            r.get("trace")
                .items()
                .iter()
                .any(|e| f(e.get("echoHits")) > 0.0 && f(e.get("echoApplied")) > 0.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = found.expect("a no-break echo");
    let e = r
        .get("trace")
        .items()
        .iter()
        .find(|x| f(x.get("echoHits")) > 0.0)
        .expect("an echo row");
    assert!(!e.get("echoSuppressed").truthy());
    assert!(f(e.get("echoDamage")) > 0.0);
    assert_echo_amount(e);
}

#[test]
fn a_no_break_blow_keeps_the_striking_weapons_echo_even_when_the_other_hand_has_none() {
    // ORACLE-DERIVED: no break, so the striking main still carries the echo.
    let found = find(
        |seed| {
            let r = run(&Run {
                main_cond: 1000.0,
                off_cond: 1000.0,
                off_extra: vec![],
                seed,
                blows: 5.0,
                ..Default::default()
            });
            r.get("trace")
                .items()
                .iter()
                .any(|e| f(e.get("echoHits")) > 0.0 && f(e.get("echoApplied")) > 0.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = found.expect("a no-break echo");
    let e = r
        .get("trace")
        .items()
        .iter()
        .find(|x| f(x.get("echoHits")) > 0.0)
        .expect("an echo row");
    assert!(
        !e.get("echoSuppressed").truthy(),
        "the striking main still carries the echo"
    );
    assert!(f(e.get("echoDamage")) > 0.0);
    assert_echo_amount(e);
}

#[test]
fn with_two_echo_powers_only_the_surviving_same_id_echo_remains_eligible() {
    // ORACLE-DERIVED: a 100% what-if echo on a breaking main is dropped; only the survivor's warp-edge can hit, once.
    let other = obj([
        ("name", s("Other Echo")),
        ("kind", s("echo")),
        ("chance", n(100.0)),
    ]);
    let make = |seed| {
        run(&Run {
            main_cond: 1.0,
            off_cond: 1000.0,
            scenario: vec![("imprints", arr(vec![other.clone()]))],
            seed,
            blows: 1.0,
            ..Default::default()
        })
    };
    // warp-edge is still eligible; its roll may miss (echoHits 0) or hit (echoHits 1), never 2.
    let miss = find(
        |seed| {
            let r = make(seed);
            (at(&r, false).get("broke").truthy() && f(at(&r, false).get("echoHits")) == 0.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = miss.expect("a break with a missed warp-edge roll");
    let e = at(&r, false);
    assert!(
        !e.get("echoSuppressed").truthy(),
        "warp-edge is still eligible from the survivor"
    );
    assert_eq!(f(e.get("echoDamage")), 0.0);
    assert_eq!(f(e.get("echoApplied")), 0.0);

    let hit = find(
        |seed| {
            let r = make(seed);
            (at(&r, false).get("broke").truthy() && f(at(&r, false).get("echoHits")) == 1.0)
                .then_some(r)
        },
        1000,
    );
    let (_seed, r) = hit.expect("a break with a warp-edge hit");
    let e = at(&r, false);
    assert!(!e.get("echoSuppressed").truthy());
    assert!(f(e.get("echoDamage")) > 0.0);
    assert_echo_amount(e);
    assert!(
        r.get("trace")
            .items()
            .iter()
            .all(|x| f(x.get("echoHits")) <= 1.0),
        "only ONE hit"
    );
}
