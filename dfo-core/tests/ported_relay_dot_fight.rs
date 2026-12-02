//! Ported from `test/relayDotFight.test.js` §167-228, 301, 353, 376: a cast kill suppresses the blow claim and names the
//! cast; a renewal re-cast bills nothing; a DoT round can kill and names the DoT; a zero-round DoT stands for nothing; the
//! off hand casts with its own item; `outputDps` uses the last billed claim; a no-CWS build keeps the historical floor
//! literals (524 damage, 32 claims, time 30).
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/relayDotFight.mjs` against `src/relayFight.js`). The claim-for-claim replay through
//! the vendored relay is lost with the oracle.

mod ported_common;

use dfo_core::analyze::gate_target;
use dfo_core::relay_fight::simulate_relay_fight;
use dfo_core::spells::spells_by_index_map;
use ported_common::*;

fn basic() -> Desc {
    Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0)
}

fn sword(params: &[f64]) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    if !params.is_empty() {
        it.set(
            "enchantments",
            arr(params
                .iter()
                .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
                .collect()),
        );
    }
    it
}

/// One spell: a (1,0) round of `rounds`, and/or an instant (4,0) `direct`.
fn spell(mag: f64, rounds: f64, direct: f64) -> Value {
    let dot = dot_effect(1.0, mag, rounds);
    let mut effects = vec![dot];
    if direct > 0.0 {
        effects.push(dot_effect(4.0, direct, 0.0));
    }
    obj([
        ("name", s("Relay 1")),
        ("index", n(1.0)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(effects)),
    ])
}

fn dot_effect(type_: f64, mag: f64, rounds: f64) -> Value {
    obj([
        ("type", n(type_)),
        ("subType", n(0.0)),
        ("magnitudeBaseLow", n(mag)),
        ("magnitudeBaseHigh", n(mag)),
        ("magnitudeLevelBase", n(0.0)),
        ("magnitudeLevelHigh", n(0.0)),
        ("magnitudePerLevel", n(1.0)),
        ("durationBase", n(rounds)),
        ("durationMod", n(0.0)),
        ("durationPerLevel", n(1.0)),
        ("chanceBase", n(0.0)),
        ("chanceMod", n(0.0)),
        ("chancePerLevel", n(1.0)),
    ])
}

fn book_for(spell: Value) -> dfo_core::spells::Spellbook {
    spells_by_index_map([spell])
}

fn gate(level: f64, health: f64, traits: bool) -> Value {
    // `gateTarget(level, { health, traits: [] })`: the JS passes `traits` into the BUILDER, which sets the target's
    // `bossTraits`. Setting a `traits` key on the finished target would be read as `args.traits` by the relay fight and
    // never reach the target, so the DoT fixture silently kept the gate's own resistance.
    let opts = if traits {
        obj([("health", n(health)), ("traits", arr(vec![]))])
    } else {
        obj([("health", n(health))])
    };
    gate_target(&n(level), &opts)
}

fn run(
    ch: &Value,
    item: &Value,
    target: Value,
    health: f64,
    extra: &[(&str, Value)],
    spell: Value,
) -> Value {
    let mut args = obj([
        ("target", target),
        ("health", n(health)),
        ("weapon", dfo_core::model_blow::weapon_of(item, false)),
        ("seed", n(7.0)),
        ("trace", b(true)),
    ]);
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    simulate_relay_fight(ch, &args, &book_for(spell)).expect("a relay fight")
}

fn claims_by_kind(r: &Value, kind: &str) -> f64 {
    f(r.get("claimsByKind").get(kind))
}

#[test]
fn a_cast_kill_suppresses_the_blow_claim_and_names_the_cast() {
    // ORACLE-DERIVED: a 5000-direct cast kills a 100-HP gate; killSource cws, termination kill, one proc and zero blows.
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 100.0, false),
        100.0,
        &[],
        spell(10.0, 1.0, 5000.0),
    );
    assert!(r.get("kill").truthy());
    assert_eq!(r.get("killSource"), &s("cws"));
    assert_eq!(r.get("termination"), &s("kill"));
    assert_eq!(claims_by_kind(&r, "proc"), 1.0);
    assert_eq!(
        claims_by_kind(&r, "blow"),
        0.0,
        "no blow claim after a killing cast"
    );
    // The killing claim is a proc, alone at its timestamp.
    let log = r.get("claimLog").items();
    let proc_at = log
        .iter()
        .position(|c| c.get("kind").is_str("proc"))
        .expect("a proc claim");
    let same_t: Vec<_> = log
        .iter()
        .filter(|c| c.get("t") == log[proc_at].get("t"))
        .map(|c| c.get("kind").to_js_string())
        .collect();
    assert_eq!(same_t, ["proc"]);
}

#[test]
fn a_renewal_recast_bills_nothing_but_later_rounds_still_claim() {
    // ORACLE-DERIVED: mag 100, 9 rounds, 20 s: 22 attacks, exactly one proc (the first cast), later dot rounds claim.
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 1e6, false),
        1e6,
        &[("maxSeconds", n(20.0))],
        spell(100.0, 9.0, 0.0),
    );
    assert!(f(r.get("attacks")) > 3.0, "the fight cast several times");
    assert_eq!(
        claims_by_kind(&r, "proc"),
        1.0,
        "only the first cast bills its round"
    );
    assert!(claims_by_kind(&r, "dot") > 0.0, "later rounds still claim");
}

#[test]
fn a_dot_round_can_kill_and_the_kill_names_the_dot() {
    // ORACLE-DERIVED: mag 1000, 5 rounds, 1 blow, 40 s: a DoT round kills at t=10 and names dot.
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 1000.0, true),
        1000.0,
        &[("maxBlows", n(1.0)), ("maxSeconds", n(40.0))],
        spell(1000.0, 5.0, 0.0),
    );
    assert!(r.get("kill").truthy());
    assert_eq!(r.get("killSource"), &s("dot"));
    assert_eq!(r.get("termination"), &s("kill"));
    let log = r.get("claimLog").items();
    let last = log.last().expect("a claim");
    assert_eq!(last.get("kind"), &s("dot"));
    assert_eq!(
        f(r.get("ttk")),
        f(last.get("t")),
        "the kill time is the round's"
    );
    assert_eq!(f(r.get("ttk")), 10.0);
}

#[test]
fn the_cast_lands_before_the_blow_at_the_same_timestamp() {
    // ORACLE-DERIVED (relayDotFight 102-103): with a direct CWS cast, the proc and the blow claim at one timestamp come
    // in the order ['proc', 'blow'].
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 4000.0, false),
        4000.0,
        &[],
        spell(10.0, 5.0, 300.0),
    );
    assert!(claims_by_kind(&r, "proc") > 0.0, "the CWS casts are claims");
    assert!(claims_by_kind(&r, "blow") > 0.0);
    let log = r.get("claimLog").items();
    let at = log
        .iter()
        .position(|c| c.get("kind").is_str("proc"))
        .expect("a proc claim");
    let same_t: Vec<String> = log
        .iter()
        .filter(|c| c.get("t") == log[at].get("t"))
        .map(|c| c.get("kind").to_js_string())
        .collect();
    assert_eq!(
        same_t,
        ["proc", "blow"],
        "the cast lands before the blow at one timestamp"
    );
}

#[test]
fn a_late_first_cast_does_not_bill_the_missed_round_anchors_retroactively() {
    // ORACLE-DERIVED (relayDotDifferential 7, the local half): with the scripted attacks at t=13 and t=14 only (their
    // upstream outcomes handed in through the event seam, as the JS harness does), no DoT claim exists before 13 — the
    // round clock advances with the fight instead of bursting the 5 s and 10 s anchors — and the rounds after the cast are
    // billed (a DoT claim after 13).
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let event = |t: f64| {
        obj([
            ("t", n(t)),
            ("hand", s("main")),
            (
                "outcome",
                obj([
                    ("blow", n(10.0)),
                    ("echoDamage", n(0.0)),
                    ("hit", b(true)),
                    ("whole", b(true)),
                    ("echoMask", n(0.0)),
                    ("formulaPositive", b(true)),
                    ("strikesPositive", b(true)),
                ]),
            ),
        ])
    };
    let args = obj([
        ("target", gate(45.0, 1e9, false)),
        ("health", n(1e9)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(7.0)),
        ("trace", b(true)),
        ("maxSeconds", n(40.0)),
        ("maxBlows", n(2.0)),
        ("__relayEventsTest", b(true)),
        ("events", arr(vec![event(13.0), event(14.0)])),
    ]);
    let r = simulate_relay_fight(&ch, &args, &book_for(spell(40.0, 6.0, 30.0)))
        .expect("a scripted relay fight");
    let log = r.get("claimLog").items();
    let dots: Vec<&Value> = log.iter().filter(|c| c.get("kind").is_str("dot")).collect();
    assert!(
        dots.iter().all(|c| f(c.get("t")) >= 13.0),
        "no round is billed before the first cast exists"
    );
    assert!(
        dots.iter().any(|c| f(c.get("t")) > 13.0),
        "the rounds after the cast are billed"
    );
}

#[test]
fn a_zero_round_dot_stands_for_nothing() {
    // ORACLE-DERIVED: a (1,0) with durationBase 0 bills no dot and no proc.
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 4000.0, false),
        4000.0,
        &[("maxSeconds", n(20.0))],
        spell(10.0, 0.0, 0.0),
    );
    assert_eq!(claims_by_kind(&r, "dot"), 0.0);
    assert_eq!(
        claims_by_kind(&r, "proc"),
        0.0,
        "a zero-round DoT bills nothing at the cast either"
    );
}

#[test]
fn a_cws_row_on_the_off_hand_only_casts_with_the_off_hand() {
    // ORACLE-DERIVED: the off hand carries the CWS row; every proc claim is `off`, the main still claims its blows, and
    // the entry ticks.
    let main = sword(&[]);
    let mut off = sword(&[1.0]);
    off.set("equipSlot", n(21.0));
    let mut ch = basic().sim(Some(main.clone()));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let r = run(
        &ch,
        &main,
        gate(45.0, 4000.0, false),
        4000.0,
        &[("dual", b(true)), ("maxSeconds", n(20.0))],
        spell(100.0, 3.0, 0.0),
    );
    let log = r.get("claimLog").items();
    let procs: Vec<_> = log
        .iter()
        .filter(|c| c.get("kind").is_str("proc"))
        .collect();
    assert!(!procs.is_empty(), "the off hand casts");
    assert!(
        procs.iter().all(|c| c.get("hand").is_str("off")),
        "only the off hand's blows cast"
    );
    assert!(
        log.iter()
            .any(|c| c.get("kind").is_str("blow") && c.get("hand").is_str("main")),
        "the main hand still claims its blows"
    );
    assert!(claims_by_kind(&r, "dot") > 0.0, "the entry ticks");
}

#[test]
fn output_dps_uses_the_last_billed_claim_not_the_last_blow() {
    // ORACLE-DERIVED: mag 100, 8 rounds, 1 blow, 40 s: no kill, the last claim is a dot at t=35 (after the blow at
    // 0.366), the fight lasts to t=35 and outputDps = 145 / 35.
    let item = sword(&[1.0]);
    let ch = basic().sim(Some(item.clone()));
    let r = run(
        &ch,
        &item,
        gate(45.0, 1e6, false),
        1e6,
        &[("maxBlows", n(1.0)), ("maxSeconds", n(40.0))],
        spell(100.0, 8.0, 0.0),
    );
    assert!(!r.get("kill").truthy());
    let log = r.get("claimLog").items();
    let last = log.last().expect("a claim");
    assert_eq!(last.get("kind"), &s("dot"));
    assert!(
        f(last.get("t")) > f(r.get("lastAttackAt")),
        "the drain bills rounds after the last blow"
    );
    assert_eq!(
        f(r.get("time")),
        f(last.get("t")),
        "the fight lasts to the last claim it billed"
    );
    assert!(near_eps(
        f(r.get("outputDps")),
        f(r.get("damageDealt")) / f(last.get("t")),
        1e-12
    ));
    assert_eq!(f(r.get("time")), 35.0);
    assert_eq!(f(r.get("damageDealt")), 145.0);
}

#[test]
fn a_no_cws_build_keeps_the_historical_floor_literals() {
    // ORACLE-DERIVED: no CWS row; a standard cannot reach the fight (whole rows equal); carry:false keeps the historical
    // floor: ttk null, damage 524, 32 claims, time 30, 32 trace rows.
    let item = sword(&[]);
    let ch = basic().sim(Some(item.clone()));
    let mut args = obj([
        ("target", gate(45.0, 2000.0, false)),
        ("health", n(2000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(11.0)),
        ("trace", b(true)),
        ("maxSeconds", n(30.0)),
    ]);
    // The plain fight: no standard book at all (`simulateRelayFight(ch, args)`).
    let plain = simulate_relay_fight(&ch, &args, &dfo_core::spells::Spellbook::default())
        .expect("the plain fight");
    // The same fight with a standard book handed in: the item carries no CWS row, so the book cannot reach the fight.
    let with_standard = simulate_relay_fight(&ch, &args, &book_for(spell(10.0, 5.0, 500.0)))
        .expect("the standard fight");
    assert_eq!(
        with_standard, plain,
        "the standard cannot change a build with no CWS row (whole rows equal)"
    );
    assert_eq!(claims_by_kind(&plain, "proc"), 0.0);
    assert_eq!(claims_by_kind(&plain, "dot"), 0.0);
    assert_eq!(
        plain.get("claimLog").items().len() as f64,
        f(plain.get("claims"))
    );
    // carry:false keeps the historical floor.
    args.set("carry", b(false));
    let floor = simulate_relay_fight(&ch, &args, &dfo_core::spells::Spellbook::default())
        .expect("the floor fight");
    assert!(
        floor.get("ttk").is_nullish(),
        "the fight is censored at the horizon"
    );
    assert_eq!(f(floor.get("damageDealt")), 524.0);
    assert_eq!(f(floor.get("claims")), 32.0);
    assert_eq!(f(floor.get("time")), 30.0);
    assert_eq!(floor.get("trace").items().len(), 32);
}
