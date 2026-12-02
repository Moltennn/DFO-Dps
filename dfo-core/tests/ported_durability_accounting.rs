//! Ported from `test/durabilityAccounting.test.js`: the aggregate durability statistics (G2), what `procsBeforeBreak`
//! means (G6) and the fight's end-reason priority.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/durabilityAccounting.mjs` against `src/simulateFight.js` and `src/enchants.js`).

mod ported_common;

use dfo_core::enchants::{
    bill_capacity_note, cws_bill_capacity, procs_before_break, PROCS_BEFORE_BREAK_BASIS,
};
use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{
    create_tier_cache, durability_stats, simulate_fight, simulate_fight_cached, simulate_fights,
    wilson_interval, FightRolls,
};
use dfo_core::spells::spells_by_index_map;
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

fn item_at(cond: f64) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    it
}

fn effect(magnitude: f64) -> Value {
    obj([
        ("type", n(4.0)),
        ("subType", n(0.0)),
        ("magnitudeBaseLow", n(magnitude)),
        ("magnitudeBaseHigh", n(magnitude)),
        ("magnitudeLevelBase", n(0.0)),
        ("magnitudeLevelHigh", n(0.0)),
        ("magnitudePerLevel", n(1.0)),
        ("durationBase", n(0.0)),
        ("durationMod", n(0.0)),
        ("durationPerLevel", n(1.0)),
        ("chanceBase", n(0.0)),
        ("chanceMod", n(0.0)),
        ("chancePerLevel", n(1.0)),
    ])
}

fn spell_of(index: f64, magnitude: f64) -> Value {
    obj([
        ("name", s(&format!("Spell {index}"))),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(vec![effect(magnitude)])),
    ])
}

fn cws_item(cond: f64, params: &[f64]) -> Value {
    let mut it = item_at(cond);
    it.set(
        "enchantments",
        arr(params
            .iter()
            .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
            .collect()),
    );
    it
}

/// A hand-built durability row (`durabilityAccounting.test.js`'s `row`).
fn row(over: &[(&str, Value)]) -> Value {
    let mut r = obj([
        ("endReason", s("kill")),
        ("time", n(10.0)),
        ("weaponsBroken", n(0.0)),
        ("breaks", arr(vec![])),
        ("condition", obj([("main", n(500.0)), ("off", Value::Null)])),
        (
            "conditionPct",
            obj([("main", n(50.0)), ("off", Value::Null)]),
        ),
    ]);
    for (k, v) in over {
        r.set(k, v.clone());
    }
    r
}

fn cond(main: f64, off: Value) -> Value {
    obj([("main", n(main)), ("off", off)])
}

fn brk(t: f64, reason: &str, after_kill: bool, again: bool) -> Value {
    let mut event = obj([("t", n(t)), ("reason", s(reason))]);
    if after_kill {
        event.set("afterKill", b(true));
    }
    if again {
        event.set("again", b(true));
    }
    event
}

struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

/// `durabilityAccounting.test.js`'s `fight()`: `cwsRolls` 0.5, `conditionRolls` 0.1, one blow by default.
fn fight(
    ch: &Value,
    item: &Value,
    health: f64,
    max_blows: f64,
    book: &dfo_core::spells::Spellbook,
    extra: &[(&str, Value)],
) -> Value {
    let mut args = obj([
        ("target", reference_foe(30.0, "soft")),
        ("health", n(health)),
        ("weapon", dfo_core::model_blow::weapon_of(item, false)),
        ("seed", n(0.0)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(max_blows)),
    ]);
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    let mut cws = Fixed(0.5);
    let mut condition = Fixed(0.1);
    simulate_fight_cached(
        ch,
        &args,
        book,
        &mut create_tier_cache(),
        FightRolls {
            cws: Some(&mut cws),
            condition: Some(&mut condition),
        },
    )
    .expect("a fight")
}

fn find_run(
    mut make: impl FnMut(f64) -> Value,
    pred: impl Fn(&Value) -> bool,
) -> Option<(f64, Value)> {
    (0..200).find_map(|s| {
        let run = make(f64::from(s));
        pred(&run).then_some((f64::from(s), run))
    })
}

/// A first blow that walks CWS rows 1,2,3 and kills at `kill_at` (1-based; `None` = never). The killing row hits for
/// 60, the others for 3, so the pool of 20 can only die at that row.
fn kill_fight(cond: f64, kill_at: Option<f64>, extra: &[(&str, Value)]) -> Value {
    let mags = |p: f64| if kill_at == Some(p) { 60.0 } else { 3.0 };
    let book = spells_by_index_map((1..=3).map(|p| spell_of(f64::from(p), mags(f64::from(p)))));
    let it = cws_item(cond, &[1.0, 2.0, 3.0]);
    let ch = desc().sim(Some(it.clone()));
    let health = if kill_at.is_some() { 20.0 } else { 1e6 };
    let found = find_run(
        |seed| {
            let mut a: Vec<(&str, Value)> = vec![("seed", n(seed))];
            a.extend_from_slice(extra);
            fight(&ch, &it, health, 1.0, &book, &a)
        },
        |r| {
            r.get("cwsTrace")
                .items()
                .iter()
                .filter(|e| f(e.get("swing")) == 1.0)
                .count()
                == 3
                && r.get("cwsTrace")
                    .items()
                    .iter()
                    .position(|e| e.get("kill").truthy())
                    .map_or(-1.0, |i| i as f64)
                    == kill_at.map_or(-1.0, |p| p - 1.0)
        },
    );
    found
        .unwrap_or_else(|| {
            panic!("cond {cond} killAt {kill_at:?}: a first blow that walks three rows")
        })
        .1
}

#[test]
fn the_aggregates_have_the_stated_denominators_and_counts() {
    // ORACLE-DERIVED: the JS's five hand-built rows and their `durabilityStats`.
    let rows = vec![
        row(&[
            ("condition", cond(400.0, n(900.0))),
            ("conditionPct", obj([("main", n(40.0)), ("off", n(90.0))])),
        ]),
        row(&[
            ("time", n(8.0)),
            ("weaponsBroken", n(1.0)),
            ("breaks", arr(vec![brk(5.0, "wear", false, false)])),
            ("condition", cond(0.0, n(800.0))),
            ("conditionPct", obj([("main", n(0.0)), ("off", n(80.0))])),
        ]),
        row(&[
            ("endReason", s("noWeaponLeft")),
            ("time", n(6.0)),
            ("weaponsBroken", n(2.0)),
            (
                "breaks",
                arr(vec![
                    brk(3.0, "cws", false, false),
                    brk(6.0, "wear", false, false),
                ]),
            ),
            ("condition", cond(0.0, n(0.0))),
            ("conditionPct", obj([("main", n(0.0)), ("off", n(0.0))])),
        ]),
        row(&[
            ("time", n(12.0)),
            ("weaponsBroken", n(1.0)),
            (
                "breaks",
                arr(vec![
                    brk(12.0, "cws", true, false),
                    brk(12.0, "cws", true, true),
                ]),
            ),
            ("condition", cond(0.0, Null)),
            ("conditionPct", obj([("main", n(0.0)), ("off", Null)])),
        ]),
        row(&[
            ("endReason", s("horizon")),
            ("time", n(20.0)),
            ("condition", cond(300.0, Null)),
            ("conditionPct", obj([("main", n(30.0)), ("off", Null)])),
        ]),
    ];
    let d = durability_stats(&rows);
    assert_eq!(f(d.get("trials")), 5.0);
    // denominator: ALL trials. A kill, a horizon stop and a no-break fight are all trials without a break.
    assert_eq!(f(d.get("fightsWithBreak")), 3.0);
    let p = d.get("breakProbability");
    assert_eq!([f(p.get("p")), f(p.get("n"))], [0.6, 5.0]);
    let wilson = wilson_interval(3.0, 5.0, 1.96);
    assert_eq!(p, &wilson, "the Wilson interval of 3/5");
    // time to first break: the FIRST break of each breaking fight (5, 3, 12), conditional on a break.
    let tfb = d.get("timeToFirstBreak");
    assert_eq!(f(tfb.get("n")), 3.0);
    assert!(near_eps(f(tfb.get("mean")), 20.0 / 3.0, 1e-12));
    assert_eq!([f(tfb.get("min")), f(tfb.get("max"))], [3.0, 12.0]);
    // the unbroken fights are censored at their own time (A 10 s, E 20 s).
    let risk = d.get("timeAtRiskWithoutBreak");
    assert_eq!(f(risk.get("n")), 2.0);
    assert_eq!(f(risk.get("mean")), 15.0);
    let broken = d.get("weaponsBroken");
    assert_eq!(
        broken
            .get("counts")
            .items()
            .iter()
            .map(f)
            .collect::<Vec<_>>(),
        [2.0, 2.0, 1.0]
    );
    assert!(near_eps(f(broken.get("mean")), 0.8, 1e-12));
    // break REPORTS: 5 events, 4 distinct weapons lost, one after-kill bill, one repeat.
    let events = d.get("breakEvents");
    assert_eq!(f(events.get("distinct")), 4.0);
    assert_eq!(f(events.get("byReason").get("wear")), 2.0);
    assert_eq!(f(events.get("byReason").get("cws")), 2.0);
    assert_eq!(f(events.get("afterKill")), 1.0);
    assert_eq!(f(events.get("repeats")), 1.0);
    assert_eq!(f(d.get("noWeaponLeft").get("count")), 1.0);
    assert_eq!(f(d.get("noWeaponLeft").get("probability").get("p")), 0.2);
    let end = d.get("endCondition");
    assert_eq!(f(end.get("main").get("n")), 5.0);
    assert_eq!(f(end.get("main").get("broken")), 3.0);
    assert_eq!(
        f(end.get("main").get("raw").get("mean")),
        (400.0 + 0.0 + 0.0 + 0.0 + 300.0) / 5.0
    );
    assert_eq!(f(end.get("off").get("n")), 3.0);
    assert_eq!(f(end.get("off").get("broken")), 1.0);
    assert!(near_eps(
        f(end.get("off").get("raw").get("mean")),
        (900.0 + 800.0 + 0.0) / 3.0,
        1e-9
    ));
    assert_eq!(f(end.get("off").get("pct").get("n")), 3.0);
}

#[test]
fn killed_no_weapon_and_horizon_fights_partition_the_trials() {
    // ORACLE-DERIVED: the mixed set (cond 10, 60 trials, 8 s horizon, seed 11).
    let mut it = item_at(10.0);
    it.set("maxCondition", n(10.0));
    let ch = desc().sim(Some(it.clone()));
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(100.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("seed", n(11.0)),
        ("trials", n(60.0)),
        ("durability", b(true)),
        ("maxSeconds", n(8.0)),
    ]);
    let r = simulate_fights(&ch, &args, &book()).expect("a mixed batch");
    let outcomes = r.get("outcomes");
    let by_reason = |k: &str| {
        r.get("rows")
            .items()
            .iter()
            .filter(|x| x.get("endReason").is_str(k))
            .count() as f64
    };
    assert_eq!(f(outcomes.get("killed")), by_reason("kill"));
    assert_eq!(f(outcomes.get("noWeaponLeft")), by_reason("noWeaponLeft"));
    assert_eq!(f(outcomes.get("horizonCensored")), by_reason("horizon"));
    assert_eq!(
        f(outcomes.get("blowBudgetCensored")),
        by_reason("blowBudget")
    );
    assert_eq!(
        f(outcomes.get("killed"))
            + f(outcomes.get("noWeaponLeft"))
            + f(outcomes.get("horizonCensored"))
            + f(outcomes.get("blowBudgetCensored")),
        60.0
    );
    assert_eq!(f(outcomes.get("killed")), 10.0);
    assert_eq!(f(outcomes.get("noWeaponLeft")), 25.0);
    assert_eq!(f(outcomes.get("horizonCensored")), 25.0);
    // `censored` keeps its meaning (no kill) and is the other three together.
    assert_eq!(f(r.get("censored")), 50.0);
    assert_eq!(f(r.get("kills")), f(outcomes.get("killed")));
    for x in r.get("rows").items() {
        match x.get("endReason").as_str().unwrap_or("") {
            "kill" => {
                assert!(x.get("kill").truthy());
                assert!(f(x.get("ttk")) > 0.0);
            }
            "noWeaponLeft" => {
                assert!(!x.get("kill").truthy());
                assert!(x.get("endedByBreak").truthy());
                assert!(f(x.get("weaponsBroken")) >= 1.0);
                assert!(f(x.get("time")) < 8.0);
            }
            "horizon" => {
                assert!(!x.get("kill").truthy());
                assert!(!x.get("endedByBreak").truthy());
                assert!(x.get("breaks").items().is_empty());
                assert!(f(x.get("time")) <= 8.0 + 1e-9);
            }
            _ => {}
        }
    }
    assert_eq!(
        f(r.get("killProbability").get("p")),
        f(r.get("kills")) / 60.0
    );

    // The production block agrees with `durabilityStats` over the same rows.
    let rows = r.get("rows").items();
    let d = r.get("durability");
    assert_eq!(
        d,
        &durability_stats(rows),
        "the batch block is the row aggregate"
    );
    let broke = rows.iter().filter(|x| !x.get("breaks").items().is_empty());
    let n_broke = broke.clone().count() as f64;
    assert_eq!(f(d.get("fightsWithBreak")), n_broke);
    assert_eq!(
        f(d.get("breakProbability").get("n")),
        60.0,
        "every trial is the denominator"
    );
    assert_eq!(f(d.get("breakProbability").get("p")), n_broke / 60.0);
    assert_eq!(f(d.get("timeToFirstBreak").get("n")), n_broke);
    assert_eq!(f(d.get("weaponsBroken").get("counts").at(1)), n_broke);
    assert_eq!(f(d.get("weaponsBroken").get("counts").at(2)), 0.0);
    assert_eq!(
        f(d.get("noWeaponLeft").get("count")),
        f(outcomes.get("noWeaponLeft"))
    );
    assert_eq!(f(d.get("endCondition").get("main").get("n")), 60.0);
    assert_eq!(f(d.get("endCondition").get("off").get("n")), 0.0);
    assert_eq!(f(d.get("endCondition").get("main").get("broken")), n_broke);
    assert_eq!(f(d.get("timeAtRiskWithoutBreak").get("n")), 60.0 - n_broke);
}

#[test]
fn durability_off_reports_no_block_and_the_outcomes_still_partition() {
    // ORACLE-DERIVED: durability off -> `durability: null`; a 2 s horizon censors all 20; a 3-blow budget censors all 5.
    let it = item_at(1000.0);
    let ch = desc().sim(Some(it.clone()));
    let r = simulate_fights(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(12000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("trials", n(20.0)),
            ("maxSeconds", n(2.0)),
            ("seed", n(3.0)),
        ]),
        &book(),
    )
    .expect("a batch");
    assert!(r.get("durability").is_nullish());
    assert_eq!(f(r.get("censored")), 20.0);
    let o = r.get("outcomes");
    assert_eq!(f(o.get("killed")), 0.0);
    assert_eq!(f(o.get("horizonCensored")), 20.0);
    let budget = simulate_fights(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(12000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("trials", n(5.0)),
            ("maxBlows", n(3.0)),
            ("seed", n(3.0)),
        ]),
        &book(),
    )
    .expect("a budget batch");
    let o = budget.get("outcomes");
    assert_eq!(f(o.get("killed")), 0.0);
    assert_eq!(f(o.get("horizonCensored")), 0.0);
    assert_eq!(f(o.get("blowBudgetCensored")), 5.0);
}

#[test]
fn procs_before_break_is_the_bill_only_capacity() {
    // ORACLE-DERIVED: 100 for cond 1000; null at cond 0 or max 0; 2 for cond 25 / max 1000.
    let it = cws_item(1000.0, &[1.0]);
    assert_eq!(procs_before_break(&it), Some(100.0));
    assert_eq!(cws_bill_capacity(&it), procs_before_break(&it));
    assert_eq!(PROCS_BEFORE_BREAK_BASIS, "cws-bill-only");
    assert_eq!(
        cws_bill_capacity(&obj([
            ("currentCondition", n(0.0)),
            ("maxCondition", n(1000.0))
        ])),
        None
    );
    assert_eq!(
        cws_bill_capacity(&obj([
            ("currentCondition", n(25.0)),
            ("maxCondition", n(0.0))
        ])),
        None
    );
    assert_eq!(
        cws_bill_capacity(&obj([
            ("currentCondition", n(25.0)),
            ("maxCondition", n(1000.0))
        ])),
        Some(2.0)
    );
    let ch = desc().sim(Some(it.clone()));
    let a = analyze(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1000.0)),
        ]),
    );
    assert_eq!(a.procs_before_break, Some(100.0));
    assert_eq!(a.procs_before_break_basis, s("cws-bill-only"));
    let note = bill_capacity_note(12.0);
    assert!(note.contains("bill-only"), "{note}");
    assert!(note.contains("wear"), "{note}");
    assert_eq!(
        note,
        "12 CWS bills of 10 covered (bill-only; ordinary wear shortens it)"
    );
}

#[test]
fn each_fight_has_exactly_one_end_reason_in_the_loops_own_priority() {
    // ORACLE-DERIVED: a 1-condition CWS weapon breaks on its first landed blow (noWeaponLeft); a sturdy weapon reaches
    // the blow budget, the horizon and the kill in that order.
    let it = cws_item(1.0, &[1.0]);
    let ch = desc().sim(Some(it.clone()));
    let standard = dfo_core::spells::spells_by_index_map([spell_of(1.0, 10.0)]);
    let run = |extra: &[(&str, Value)]| {
        let mut args = obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1e6)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("seed", n(4.0)),
            ("durability", b(true)),
        ]);
        for (k, v) in extra {
            args.set(k, v.clone());
        }
        simulate_fight(&ch, &args, &standard).expect("a fight")
    };
    assert_eq!(run(&[]).get("endReason"), &s("noWeaponLeft"));
    let sturdy = item_at(1000.0);
    let sch = desc().sim(Some(sturdy.clone()));
    let base = |extra: &[(&str, Value)]| {
        let mut args = obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1e6)),
            ("weapon", dfo_core::model_blow::weapon_of(&sturdy, false)),
            ("seed", n(4.0)),
            ("durability", b(true)),
        ]);
        for (k, v) in extra {
            args.set(k, v.clone());
        }
        simulate_fight(&sch, &args, &book()).expect("a fight")
    };
    assert_eq!(
        base(&[("maxBlows", n(2.0))]).get("endReason"),
        &s("blowBudget")
    );
    assert_eq!(
        base(&[("maxSeconds", n(0.5))]).get("endReason"),
        &s("horizon")
    );
    assert_eq!(base(&[("health", n(5.0))]).get("endReason"), &s("kill"));
}

#[test]
fn an_all_breaking_batch_has_no_at_risk_fight_and_the_mirror_has_no_first_break() {
    // ORACLE-DERIVED: a 4-condition weapon breaks in all 3 seeds; the mirror (nothing broke) has no first-break time.
    let it = item_at(4.0);
    let ch = desc().sim(Some(it.clone()));
    let r = simulate_fights(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1e9)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("seeds", nums([1.0, 2.0, 3.0])),
            ("durability", b(true)),
            ("maxSeconds", n(30.0)),
        ]),
        &book(),
    )
    .expect("a batch");
    assert_eq!(f(r.get("outcomes").get("noWeaponLeft")), 3.0);
    let d = r.get("durability");
    assert_eq!(f(d.get("fightsWithBreak")), 3.0);
    assert_eq!(f(d.get("breakProbability").get("p")), 1.0);
    assert_eq!(f(d.get("timeToFirstBreak").get("n")), 3.0);
    assert!(
        d.get("timeAtRiskWithoutBreak").is_nullish(),
        "an empty summary is null"
    );
    // The mirror: no trial broke -> no first-break time, every trial at risk.
    let intact = durability_stats(&[
        row(&[
            ("time", n(5.0)),
            ("condition", cond(9.0, Null)),
            ("conditionPct", obj([("main", n(90.0)), ("off", Null)])),
        ]),
        row(&[
            ("endReason", s("horizon")),
            ("time", n(7.0)),
            ("condition", cond(8.0, Null)),
            ("conditionPct", obj([("main", n(80.0)), ("off", Null)])),
        ]),
    ]);
    assert!(intact.get("timeToFirstBreak").is_nullish());
    assert_eq!(f(intact.get("timeAtRiskWithoutBreak").get("n")), 2.0);
    assert_eq!(f(intact.get("breakProbability").get("p")), 0.0);
}

#[test]
fn every_row_of_a_blow_is_billed_after_a_killing_cast_and_the_cast_is_not_repeated() {
    // ORACLE-DERIVED (durabilityAccounting G3, the four conditions x four kill rows): wear 1 leaves 45-44/25-24/...
    // before the bills; all three rows always bill 10 (10,10,10); rows after the kill are flagged, deal 0 and do not
    // cast; the final condition is the JS's, and the weapon stays equipped unless the bills exhausted it.
    type Case = (
        f64,
        Option<f64>,
        f64,
        bool,
        f64,
        &'static [bool; 3],
        &'static [bool; 3],
        &'static [f64; 3],
    );
    let cases: [Case; 16] = [
        (
            45.0,
            Some(1.0),
            14.0,
            true,
            1.0,
            &[false, true, true],
            &[true, false, false],
            &[48.0, 0.0, 0.0],
        ),
        (
            45.0,
            Some(2.0),
            14.0,
            true,
            2.0,
            &[false, false, true],
            &[true, true, false],
            &[2.0, 48.0, 0.0],
        ),
        (
            45.0,
            Some(3.0),
            14.0,
            true,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 48.0],
        ),
        (
            45.0,
            None,
            14.0,
            true,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 2.0],
        ),
        (
            25.0,
            Some(1.0),
            0.0,
            false,
            1.0,
            &[false, true, true],
            &[true, false, false],
            &[48.0, 0.0, 0.0],
        ),
        (
            25.0,
            Some(2.0),
            0.0,
            false,
            2.0,
            &[false, false, true],
            &[true, true, false],
            &[2.0, 48.0, 0.0],
        ),
        (
            25.0,
            Some(3.0),
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 48.0],
        ),
        (
            25.0,
            None,
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 2.0],
        ),
        (
            15.0,
            Some(1.0),
            0.0,
            false,
            1.0,
            &[false, true, true],
            &[true, false, false],
            &[48.0, 0.0, 0.0],
        ),
        (
            15.0,
            Some(2.0),
            0.0,
            false,
            2.0,
            &[false, false, true],
            &[true, true, false],
            &[2.0, 48.0, 0.0],
        ),
        (
            15.0,
            Some(3.0),
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 48.0],
        ),
        (
            15.0,
            None,
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 2.0],
        ),
        (
            5.0,
            Some(1.0),
            0.0,
            false,
            1.0,
            &[false, true, true],
            &[true, false, false],
            &[48.0, 0.0, 0.0],
        ),
        (
            5.0,
            Some(2.0),
            0.0,
            false,
            2.0,
            &[false, false, true],
            &[true, true, false],
            &[2.0, 48.0, 0.0],
        ),
        (
            5.0,
            Some(3.0),
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 48.0],
        ),
        (
            5.0,
            None,
            0.0,
            false,
            3.0,
            &[false, false, false],
            &[true, true, true],
            &[2.0, 2.0, 2.0],
        ),
    ];
    for (cond, kill_at, want_cond, want_equipped, want_casts, after, _cast, damage) in cases {
        let r = kill_fight(cond, kill_at, &[]);
        let rows: Vec<&Value> = r
            .get("cwsTrace")
            .items()
            .iter()
            .filter(|e| f(e.get("swing")) == 1.0)
            .collect();
        let label = format!("cond {cond} kill@{kill_at:?}");
        assert_eq!(
            f(r.get("condition").get("main")),
            want_cond,
            "{label}: final condition"
        );
        assert_eq!(
            r.get("trace")
                .at(0)
                .get("equippedAfter")
                .get("main")
                .truthy(),
            want_equipped,
            "{label}: still equipped"
        );
        assert_eq!(f(r.get("cwsCasts")), want_casts, "{label}: casts executed");
        assert_eq!(
            rows.iter().map(|e| f(e.get("bill"))).collect::<Vec<_>>(),
            [10.0, 10.0, 10.0],
            "{label}: every row billed"
        );
        assert_eq!(
            rows.iter()
                .map(|e| e.get("afterKill").truthy())
                .collect::<Vec<_>>(),
            after.to_vec(),
            "{label}: afterKill flags"
        );
        // `cast: false` is written only on an after-kill row; the other rows leave the key out.
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(
                row.get("cast").strict_eq(&b(false)),
                after[i],
                "{label}: row {} cast flag",
                i + 1
            );
        }
        for (i, row) in rows.iter().enumerate() {
            if after[i] {
                assert_eq!(
                    f(row.get("damage")),
                    damage[i],
                    "{label}: row {} no damage",
                    i + 1
                );
                assert!(
                    !row.get("cast").truthy(),
                    "{label}: row {} no cast after the kill",
                    i + 1
                );
                assert!(row.get("effects").is_nullish(), "no cast, no effect record");
            } else {
                assert!(f(row.get("damage")) > 0.0, "{label}: row {} cast", i + 1);
            }
        }
        assert_eq!(r.get("kill").truthy(), kill_at.is_some(), "{label}: kill");
        assert_eq!(
            f(r.get("cwsKills")),
            if kill_at.is_some() { 1.0 } else { 0.0 }
        );
    }
}

#[test]
fn bills_after_the_kill_can_break_the_weapon_and_the_kill_still_wins() {
    // ORACLE-DERIVED (durabilityAccounting G3 echo cases): cond 15 breaks on the bill AFTER the kill (both reports
    // afterKill, the second a repeat); the kill still wins and nothing else lands, and the echo is reported suppressed
    // because the break unequipped the weapon first. cond 45's control keeps the weapon: the kill alone stops the echo.
    let echo = obj([
        ("kind", s("echo")),
        ("chance", n(100.0)),
        ("name", s("warp")),
    ]);
    let imprints = [("imprints", arr(vec![echo.clone()]))];
    let r = kill_fight(15.0, Some(1.0), &imprints);
    let breaks = r.get("breaks").items();
    assert_eq!(
        breaks
            .iter()
            .map(|b| b.get("reason").to_js_string())
            .collect::<Vec<_>>(),
        ["cws", "cws"]
    );
    assert!(breaks.iter().all(|b| b.get("afterKill").truthy()));
    assert_eq!(
        breaks
            .iter()
            .map(|b| b.get("again").truthy())
            .collect::<Vec<_>>(),
        [false, true],
        "the third bill is the same weapon reported again"
    );
    assert!(r.get("kill").truthy());
    assert_eq!(r.get("killSource"), &s("cws"));
    assert!(
        !r.get("endedByBreak").truthy(),
        "a kill is not a no-weapon stop"
    );
    assert_eq!(r.get("endReason"), &s("kill"));
    assert_eq!(f(r.get("weaponsBroken")), 1.0);
    assert_eq!(f(r.get("condition").get("main")), 0.0);
    let e = r.get("trace").at(0);
    assert!(e.get("broke").truthy(), "the blow reports the break");
    assert!(!e.get("meleeApplied").truthy(), "no melee after a CWS kill");
    assert_eq!(f(e.get("echoApplied")), 0.0, "no echo after a CWS kill");
    assert!(
        e.get("echoSuppressed").truthy(),
        "the weapon was unequipped before the listener"
    );
    assert_eq!(f(e.get("echoDamage")), 0.0);
    assert_eq!(f(r.get("echoDamage")), 0.0);
    assert_eq!(f(r.get("blows")), 1.0);
    assert_eq!(f(r.get("ttk")), f(e.get("t")));

    // The control: the same kill with the weapon intact. The echo is lost to the kill alone, NOT reported as suppressed.
    let intact = kill_fight(45.0, Some(1.0), &imprints);
    assert!(intact.get("breaks").items().is_empty());
    assert!(
        !intact.get("trace").at(0).get("echoSuppressed").truthy(),
        "no break, no suppression: the kill stopped the echo"
    );
    assert!(
        f(intact.get("trace").at(0).get("echoDamage")) > 0.0,
        "the echo would have rolled"
    );
    assert_eq!(f(intact.get("trace").at(0).get("echoApplied")), 0.0);
    assert!(!intact.get("trace").at(0).get("meleeApplied").truthy());

    // The break on the KILLING row itself (cond 5) is not an after-kill break.
    let early = kill_fight(5.0, Some(1.0), &[]);
    assert_eq!(
        early
            .get("breaks")
            .items()
            .iter()
            .map(|b| [b.get("afterKill").truthy(), b.get("again").truthy()])
            .collect::<Vec<_>>(),
        [[false, false], [true, true], [true, true]]
    );
}

#[test]
fn a_kill_on_the_last_row_bills_every_row_and_a_single_row_kill_bills_once() {
    // ORACLE-DERIVED (durabilityAccounting G3 "a kill with no later row"): the kill at row 3 has no after-kill row and
    // three casts; cond 45 - wear 1 - 30 bills = 14. A single-row item that kills walks one row and bills one 10.
    let r = kill_fight(45.0, Some(3.0), &[]);
    assert_eq!(
        r.get("cwsTrace")
            .items()
            .iter()
            .filter(|e| e.get("afterKill").truthy())
            .count(),
        0
    );
    assert_eq!(f(r.get("cwsCasts")), 3.0);
    assert_eq!(
        f(r.get("condition").get("main")),
        45.0 - f(r.get("trace").at(0).get("wear")) - 30.0
    );

    let book = spells_by_index_map([spell_of(1.0, 60.0)]);
    let it = cws_item(45.0, &[1.0]);
    let ch = desc().sim(Some(it.clone()));
    let found = find_run(
        |seed| fight(&ch, &it, 20.0, 1.0, &book, &[("seed", n(seed))]),
        |x| f(x.get("cwsKills")) == 1.0,
    )
    .expect("a single-row kill");
    assert_eq!(found.1.get("cwsTrace").items().len(), 1);
    assert_eq!(
        f(found.1.get("condition").get("main")),
        45.0 - f(found.1.get("trace").at(0).get("wear")) - 10.0
    );
}

#[test]
fn bills_are_paid_only_for_the_rows_the_strikes_gate_walks() {
    // ORACLE-DERIVED (durabilityAccounting G3 "bills are paid only for the rows the gate walks"): over a 120-blow dual
    // pair, a row is walked iff the blow's Strikes gate passes (`strikesPositive && whole`); every walked row bills 10;
    // all condition lost is ordinary wear plus those bills, nothing else.
    let big = |params: &[f64]| {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("maxCondition", n(100000.0));
        it.set("currentCondition", n(100000.0));
        it.set(
            "enchantments",
            arr(params
                .iter()
                .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
                .collect()),
        );
        it
    };
    let main = big(&[1.0, 2.0]);
    let mut ch = desc().sim(Some(main.clone()));
    let mut off = big(&[1.0]);
    off.set("equipSlot", n(21.0));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let book = spells_by_index_map([spell_of(1.0, 5.0), spell_of(2.0, 5.0)]);
    let r = fight(
        &ch,
        &main,
        1e9,
        120.0,
        &book,
        &[
            ("target", reference_foe(30.0, "tough")),
            ("dual", b(true)),
            ("seed", n(8.0)),
        ],
    );
    assert!(r.get("breaks").items().is_empty());
    let walked: Vec<f64> = r
        .get("cwsTrace")
        .items()
        .iter()
        .map(|c| f(c.get("swing")))
        .collect();
    let mut eligible = 0;
    for e in r.get("trace").items() {
        let gate = e.get("strikesPositive").truthy() && e.get("whole").truthy();
        assert_eq!(
            walked.contains(&f(e.get("swing"))),
            gate,
            "blow {} ({}): rows walked iff the gate passes",
            f(e.get("swing")),
            e.get("hand").to_js_string()
        );
        if gate {
            eligible += 1;
        }
    }
    assert!(
        eligible > 20 && eligible < r.get("trace").items().len(),
        "some blows pass the gate and some do not"
    );
    assert!(
        r.get("trace")
            .items()
            .iter()
            .any(|e| e.get("hand").is_str("off") && !e.get("whole").truthy()),
        "the off hand has non-whole blows"
    );
    let bills: f64 = r
        .get("cwsTrace")
        .items()
        .iter()
        .map(|c| f(c.get("bill")))
        .sum();
    assert_eq!(bills, 10.0 * r.get("cwsTrace").items().len() as f64);
    let lost = (100000.0 - f(r.get("condition").get("main")))
        + (100000.0 - f(r.get("condition").get("off")));
    assert_eq!(
        lost,
        f(r.get("wear")) + bills,
        "condition lost = ordinary wear + 10 per walked row, nothing else"
    );
}

#[test]
fn durability_off_stops_the_walk_at_the_kill_and_the_spare_gear_target_is_refused() {
    // ORACLE-DERIVED (durabilityAccounting G3 "durability off keeps the original walk" and "spareGear"): with no
    // durability there is nothing to bill, so the walk stops at the kill; a spareGear target is refused outright.
    let book = spells_by_index_map([spell_of(1.0, 60.0), spell_of(2.0, 3.0), spell_of(3.0, 3.0)]);
    let it = cws_item(45.0, &[1.0, 2.0, 3.0]);
    let ch = desc().sim(Some(it.clone()));
    let found = find_run(
        |seed| {
            simulate_fight(
                &ch,
                &obj([
                    ("target", reference_foe(30.0, "soft")),
                    ("health", n(20.0)),
                    ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
                    ("seed", n(seed)),
                    ("trace", b(true)),
                    ("maxBlows", n(1.0)),
                ]),
                &book,
            )
            .expect("a fight without durability")
        },
        |r| f(r.get("cwsKills")) == 1.0,
    )
    .expect("a durability-off kill");
    assert_eq!(
        found.1.get("cwsTrace").items().len(),
        1,
        "the walk stops at the kill where there is nothing to bill"
    );
    assert!(!found.1.get("durability").truthy());
    assert_eq!(found.1.get("endReason"), &s("kill"));

    let mut spare = reference_foe(30.0, "soft");
    spare.set("spareGear", b(true));
    let err = simulate_fight(
        &ch,
        &obj([
            ("target", spare),
            ("health", n(20.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("durability", b(true)),
        ]),
        &book,
    )
    .expect_err("a spareGear target is refused");
    assert!(err.contains("spareGear"), "{err}");
    assert_eq!(dfo_core::durability::cws_bill(None), 10.0);
    assert_eq!(
        dfo_core::durability::cws_bill(Some(&dfo_core::target::Target {
            spare_gear: true,
            ..Default::default()
        })),
        0.0
    );
}

#[test]
fn an_unregistered_row_aborts_the_walk_where_upstream_does_and_a_missing_record_is_billed() {
    // ORACLE-DERIVED (durabilityAccounting G3, the two audit tests): an unregistered type (18) stops the row walk, so
    // only the rows before it bill; a missing CWS record is walked and billed but never cast, before or after a kill.
    let cws = |p: f64| obj([("type", n(2.0)), ("param", n(p))]);
    let unk = obj([("type", n(18.0)), ("param", n(0.0))]);
    // rows [1, 18, 2], kill at row 1: the walk stops at the unknown type, so one row bills.
    let it = {
        let mut it = item_at(25.0);
        it.set("enchantments", arr(vec![cws(1.0), unk.clone(), cws(2.0)]));
        it
    };
    let book = spells_by_index_map([spell_of(1.0, 60.0), spell_of(2.0, 3.0)]);
    let ch = desc().sim(Some(it.clone()));
    let found = find_run(
        |seed| fight(&ch, &it, 20.0, 1.0, &book, &[("seed", n(seed))]),
        |r| r.get("cwsTrace").items().len() == 1 && r.get("kill").truthy(),
    )
    .expect("an aborted walk that kills");
    assert_eq!(
        found
            .1
            .get("cwsTrace")
            .items()
            .iter()
            .map(|e| f(e.get("bill")))
            .collect::<Vec<_>>(),
        [10.0],
        "only the walked row bills"
    );

    // A missing record in rows [1,2,3] with no spell for 2: all three rows bill 10, row 2 is `missing`, no cast.
    let it = cws_item(45.0, &[1.0, 2.0, 3.0]);
    let book = spells_by_index_map([spell_of(1.0, 60.0), spell_of(3.0, 3.0)]);
    let ch = desc().sim(Some(it.clone()));
    let r = fight(&ch, &it, 20.0, 1.0, &book, &[]);
    let rows: Vec<&Value> = r
        .get("cwsTrace")
        .items()
        .iter()
        .filter(|e| f(e.get("swing")) == 1.0)
        .collect();
    assert_eq!(
        rows.iter().map(|e| f(e.get("bill"))).collect::<Vec<_>>(),
        [10.0, 10.0, 10.0]
    );
    assert_eq!(
        rows.iter()
            .map(|e| e.get("missing").truthy())
            .collect::<Vec<_>>(),
        [false, true, false],
        "only the record-less row is missing"
    );
    assert_eq!(f(r.get("cwsCasts")), 1.0, "the kill ended the casts");
    for e in rows.iter().filter(|e| e.get("afterKill").truthy()) {
        assert_eq!(f(e.get("damage")), 0.0);
        assert!(!e.get("cast").truthy());
    }
}

#[test]
fn the_blow_budget_wins_a_tie_with_the_horizon_and_a_break_after_a_kill_counts() {
    // ORACLE-DERIVED (durabilityAccounting G2 "the blow budget and the horizon reached together" and "breaks by bills
    // after a kill"): two blows inside the horizon AND a budget of two report the budget; the same horizon with room
    // reports the horizon; 6 trials all report blowBudget. A post-kill break counts in the probability and first-break.
    let it = item_at(1000.0);
    let ch = desc().sim(Some(it.clone()));
    let schedule = {
        let mut s = dfo_core::simulate_fight::create_attack_schedule(
            &ch,
            &obj([
                ("target", reference_foe(30.0, "soft")),
                ("health", n(1e9)),
                ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ]),
            &book(),
        )
        .expect("a schedule")
        .expect("a positive schedule");
        [
            s.next().unwrap().t,
            s.next().unwrap().t,
            s.next().unwrap().t,
        ]
    };
    let mid23 = (schedule[1] + schedule[2]) / 2.0;
    for durability in [false, true] {
        let run = |extra: &[(&str, Value)]| {
            let mut args = obj([
                ("target", reference_foe(30.0, "soft")),
                ("health", n(1e9)),
                ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
                ("seed", n(4.0)),
                ("durability", b(durability)),
            ]);
            for (k, v) in extra {
                args.set(k, v.clone());
            }
            simulate_fight(&ch, &args, &book()).expect("a fight")
        };
        let both = run(&[("maxBlows", n(2.0)), ("maxSeconds", n(mid23))]);
        assert_eq!(f(both.get("blows")), 2.0);
        assert_eq!(
            both.get("endReason"),
            &s("blowBudget"),
            "durability {durability}"
        );
        let clock = run(&[("maxBlows", n(3.0)), ("maxSeconds", n(mid23))]);
        assert_eq!(f(clock.get("blows")), 2.0);
        assert_eq!(clock.get("endReason"), &s("horizon"));
        let budget = run(&[("maxBlows", n(2.0)), ("maxSeconds", n(1e6))]);
        assert_eq!(budget.get("endReason"), &s("blowBudget"));
        let early = run(&[
            ("maxBlows", n(9.0)),
            ("maxSeconds", n((schedule[0] + schedule[1]) / 2.0)),
        ]);
        assert_eq!(f(early.get("blows")), 1.0);
        assert_eq!(early.get("endReason"), &s("horizon"));
    }
    let batch = simulate_fights(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1e9)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("seed", n(4.0)),
            ("durability", b(true)),
            ("trials", n(6.0)),
            ("maxBlows", n(2.0)),
            ("maxSeconds", n(mid23)),
        ]),
        &book(),
    )
    .expect("a batch");
    let o = batch.get("outcomes");
    assert_eq!(f(o.get("killed")), 0.0);
    assert_eq!(f(o.get("noWeaponLeft")), 0.0);
    assert_eq!(f(o.get("horizonCensored")), 0.0);
    assert_eq!(f(o.get("blowBudgetCensored")), 6.0);
    assert_eq!(f(batch.get("censored")), 6.0);

    // A post-kill break: cond 15, three rows, the kill at row 1, 40 seeds. The JS's fixed cws/condition rolls make row 1
    // always cast and kill; the port takes the same fixed rolls through `simulate_fight_cached`, and the aggregate over
    // those production rows is the JS's `durability` block.
    let it = cws_item(15.0, &[1.0, 2.0, 3.0]);
    let ch = desc().sim(Some(it.clone()));
    let book = spells_by_index_map([spell_of(1.0, 60.0), spell_of(2.0, 3.0), spell_of(3.0, 3.0)]);
    let rows: Vec<Value> = (0..40)
        .map(|seed| fight(&ch, &it, 20.0, 1.0, &book, &[("seed", n(f64::from(seed)))]))
        .collect();
    let killed: Vec<&Value> = rows.iter().filter(|x| x.get("kill").truthy()).collect();
    assert!(
        killed.len() > 20 && killed.len() < 40,
        "some first blows miss, so some fights do not kill"
    );
    for x in &killed {
        let b = x.get("breaks").at(0);
        assert!(
            b.get("afterKill").truthy(),
            "the only break is a post-kill bill"
        );
        assert_eq!(f(b.get("t")), f(x.get("ttk")), "at the kill blow");
        assert_eq!(f(x.get("weaponsBroken")), 1.0);
    }
    let d = durability_stats(&rows);
    assert_eq!(f(d.get("fightsWithBreak")), killed.len() as f64);
    assert_eq!(
        f(d.get("breakProbability").get("p")),
        killed.len() as f64 / 40.0
    );
    assert_eq!(f(d.get("breakEvents").get("distinct")), killed.len() as f64);
    assert_eq!(
        f(d.get("breakEvents").get("afterKill")),
        killed.len() as f64
    );
    assert_eq!(f(d.get("breakEvents").get("repeats")), killed.len() as f64);
    let kill_times: f64 = killed.iter().map(|x| f(x.get("ttk"))).sum();
    assert!(
        (f(d.get("timeToFirstBreak").get("mean")) - kill_times / killed.len() as f64).abs() < 1e-12,
        "the first break IS the kill time"
    );
    assert_eq!(
        f(d.get("timeAtRiskWithoutBreak").get("n")),
        40.0 - killed.len() as f64
    );
}

#[test]
fn a_weapon_supplied_at_zero_condition_is_not_a_weapon_lost_and_weapons_broken_reconciles() {
    // ORACLE-DERIVED (durabilityAccounting G2-1): a weapon supplied at 0 condition never "transitions": every break
    // report is a repeat, weaponsBroken counts 0, the events block has no distinct break, and the fight still stops
    // with no weapon left. One point of condition DOES transition and everything reconciles to it.
    let run = |cond: f64, extra: &[(&str, Value)]| {
        let it = item_at(cond);
        let ch = desc().sim(Some(it.clone()));
        let mut args = obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(1e9)),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("seeds", nums((0..8).map(f64::from))),
            ("durability", b(true)),
            ("maxBlows", n(1.0)),
        ]);
        for (k, v) in extra {
            args.set(k, v.clone());
        }
        simulate_fights(&ch, &args, &book()).expect("a batch")
    };
    let zero = run(0.0, &[]);
    let worn = zero
        .get("rows")
        .items()
        .iter()
        .filter(|x| !x.get("breaks").items().is_empty())
        .count();
    assert!(
        worn > 0 && worn < 8,
        "some first blows land and wear the broken weapon again, some do not"
    );
    for x in zero.get("rows").items() {
        assert_eq!(f(x.get("weaponsBroken")), 0.0, "nothing transitioned");
        assert!(
            x.get("breaks")
                .items()
                .iter()
                .all(|b| b.get("again").truthy()),
            "lowerCondition re-reports a weapon already at 0"
        );
        assert_eq!(f(x.get("condition").get("main")), 0.0);
    }
    let d = zero.get("durability");
    assert_eq!(
        d.get("weaponsBroken")
            .get("counts")
            .items()
            .iter()
            .map(f)
            .collect::<Vec<_>>(),
        [8.0, 0.0, 0.0]
    );
    assert_eq!(f(d.get("weaponsBroken").get("mean")), 0.0);
    assert_eq!(f(d.get("fightsWithBreak")), 0.0);
    assert_eq!(f(d.get("breakProbability").get("p")), 0.0);
    assert!(d.get("timeToFirstBreak").is_nullish());
    assert_eq!(f(d.get("timeAtRiskWithoutBreak").get("n")), 8.0);
    let events = d.get("breakEvents");
    assert_eq!(f(events.get("distinct")), 0.0);
    assert_eq!(f(events.get("byReason").get("wear")), 0.0);
    assert_eq!(f(events.get("byReason").get("cws")), 0.0);
    assert_eq!(f(events.get("afterKill")), 0.0);
    assert_eq!(f(events.get("repeats")), worn as f64);
    assert_eq!(f(d.get("endCondition").get("main").get("broken")), 8.0);
    assert_eq!(f(zero.get("outcomes").get("noWeaponLeft")), worn as f64);

    // The control: one point of condition transitions, and every figure reconciles to it.
    let one = run(1.0, &[]);
    let broke: Vec<&Value> = one
        .get("rows")
        .items()
        .iter()
        .filter(|x| f(x.get("weaponsBroken")) == 1.0)
        .collect();
    assert!(!broke.is_empty());
    assert_eq!(
        f(one.get("durability").get("fightsWithBreak")),
        broke.len() as f64
    );
    assert!(broke.iter().all(
        |x| x.get("breaks").items().len() == 1 && !x.get("breaks").at(0).get("again").truthy()
    ));
    assert_eq!(
        f(one.get("durability").get("breakEvents").get("distinct")),
        broke.len() as f64
    );
    assert_eq!(
        f(one.get("durability").get("breakEvents").get("repeats")),
        0.0
    );
    assert_eq!(
        f(one.get("durability").get("timeToFirstBreak").get("n")),
        broke.len() as f64
    );

    // The reconciliation law over three batches: weaponsBroken is the distinct (non-repeat) break reports of the fight.
    let small = |c: f64| {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("maxCondition", n(c));
        it.set("currentCondition", n(c));
        it
    };
    let mi = small(6.0);
    let mut dual_ch = desc().sim(Some(mi.clone()));
    let mut off = small(6.0);
    off.set("equipSlot", n(21.0));
    dual_ch.set("offWeapon", off);
    dual_ch.set("_dual", b(true));
    let dual = simulate_fights(
        &dual_ch,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(1e7)),
            ("weapon", dfo_core::model_blow::weapon_of(&mi, false)),
            ("seeds", nums((0..24).map(f64::from))),
            ("durability", b(true)),
            ("dual", b(true)),
            ("maxSeconds", n(60.0)),
        ]),
        &book(),
    )
    .expect("a dual batch");
    let ci = cws_item(15.0, &[1.0, 2.0]);
    let ch = desc().sim(Some(ci.clone()));
    let book2 = spells_by_index_map([spell_of(1.0, 60.0), spell_of(2.0, 3.0)]);
    let cws = simulate_fights(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(20.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&ci, false)),
            ("seeds", nums((0..20).map(f64::from))),
            ("durability", b(true)),
            ("maxBlows", n(3.0)),
        ]),
        &book2,
    )
    .expect("a cws batch");
    let mut checked = 0;
    for r in [&zero, &dual, &cws] {
        for x in r.get("rows").items() {
            let distinct = x
                .get("breaks")
                .items()
                .iter()
                .filter(|b| !b.get("again").truthy())
                .count() as f64;
            assert_eq!(
                f(x.get("weaponsBroken")),
                distinct,
                "seed {}",
                f(x.get("seed"))
            );
            checked += 1;
        }
        let d = r.get("durability");
        let counts = d.get("weaponsBroken").get("counts");
        assert_eq!(
            f(d.get("breakEvents").get("distinct")),
            f(counts.at(0)) * 0.0 + f(counts.at(1)) + 2.0 * f(counts.at(2))
        );
        assert_eq!(
            f(d.get("fightsWithBreak")),
            f(counts.at(1)) + f(counts.at(2))
        );
    }
    assert!(checked > 40);
}

#[test]
fn paired_seeds_and_dual_wield_aggregate_per_build_hand_by_hand() {
    // ORACLE-DERIVED (durabilityAccounting "paired seeds and dual wield"): a dual and a solo build over the same 24
    // seeds give the pair an off item on every trial (n 24) and the solo none; the pair breaks both hands in some fights,
    // each result aggregates only its own rows, and a pair's two-hand break is a no-weapon stop.
    let it = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("maxCondition", n(6.0));
        it.set("currentCondition", n(6.0));
        it
    };
    let mut dual_ch = desc().sim(Some(it.clone()));
    let mut off = it.clone();
    off.set("equipSlot", n(21.0));
    dual_ch.set("offWeapon", off);
    dual_ch.set("_dual", b(true));
    let solo_ch = desc().sim(Some(it.clone()));
    let entries = [
        obj([("id", s("dual")), ("ch", dual_ch)]),
        obj([("id", s("solo")), ("ch", solo_ch)]),
    ];
    let seeds = nums((100..124).map(f64::from));
    let paired = dfo_core::simulate_fight::simulate_paired_fights(
        &entries,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(1e7)),
            ("durability", b(true)),
            ("maxSeconds", n(60.0)),
            ("seeds", seeds),
            ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
            ("dual", b(true)),
        ]),
        &book(),
    )
    .expect("a paired batch");
    let rows = paired.get("rows").items();
    assert_eq!(rows.len(), 2);
    let dual = rows[0].get("result");
    let solo = rows[1].get("result");
    assert_eq!(
        dual.get("seeds"),
        solo.get("seeds"),
        "the same seeds on both builds"
    );
    assert_eq!(
        f(dual
            .get("durability")
            .get("endCondition")
            .get("off")
            .get("n")),
        24.0
    );
    assert_eq!(
        f(solo
            .get("durability")
            .get("endCondition")
            .get("off")
            .get("n")),
        0.0
    );
    assert!(
        f(dual
            .get("durability")
            .get("weaponsBroken")
            .get("counts")
            .at(2))
            > 0.0
    );
    let broke_two = dual
        .get("rows")
        .items()
        .iter()
        .filter(|x| f(x.get("weaponsBroken")) == 2.0 && !x.get("endReason").is_str("kill"))
        .count() as f64;
    assert_eq!(f(dual.get("outcomes").get("noWeaponLeft")), broke_two);
    for x in dual.get("rows").items() {
        assert!(f(x.get("weaponsBroken")) < 2.0 || x.get("endReason").is_str("noWeaponLeft"));
    }
    assert_eq!(
        dual.get("durability"),
        &durability_stats(dual.get("rows").items())
    );
    assert_eq!(
        solo.get("durability"),
        &durability_stats(solo.get("rows").items())
    );
    for x in dual.get("rows").items() {
        if f(x.get("weaponsBroken")) == 2.0 {
            let breaks = x.get("breaks").items();
            assert!(
                f(breaks.first().expect("a break").get("t"))
                    <= f(breaks.last().expect("a break").get("t"))
            );
        }
    }
}

#[test]
fn paired_builds_with_different_weapons_each_fight_with_their_own_equipment() {
    // ORACLE-DERIVED (durabilityAccounting "paired builds with different weapons"): with no shared `weapon`, each
    // entry's own wielded weapon paces its first blow, the fragile build wears out, the sturdy one does not, and the
    // caller's items are unchanged.
    let fragile = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set("maxCondition", n(6.0));
        it.set("currentCondition", n(6.0));
        it
    };
    let sturdy = {
        let mut it = weapon(113.0, 9.0, 1.0);
        it.set("maxCondition", n(100000.0));
        it.set("currentCondition", n(100000.0));
        it
    };
    let a = desc().sim(Some(fragile.clone()));
    let sturdy_ch = desc().sim(Some(sturdy.clone()));
    let seeds = nums((300..316).map(f64::from));
    let paired = dfo_core::simulate_fight::simulate_paired_fights(
        &[
            obj([("id", s("fragile")), ("ch", a.clone())]),
            obj([("id", s("sturdy")), ("ch", sturdy_ch.clone())]),
        ],
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(1e9)),
            ("durability", b(true)),
            ("trace", b(true)),
            ("maxSeconds", n(30.0)),
            ("seeds", seeds),
        ]),
        &book(),
    )
    .expect("a paired batch");
    let rows = paired.get("rows").items();
    let ra = rows[0].get("result");
    let rb = rows[1].get("result");
    assert_eq!(ra.get("seeds"), rb.get("seeds"));
    let first = |ch: &Value, item: &Value| {
        let mut s = dfo_core::simulate_fight::create_attack_schedule(
            ch,
            &obj([
                ("target", reference_foe(30.0, "tough")),
                ("health", n(1e9)),
                ("weapon", dfo_core::model_blow::weapon_of(item, false)),
            ]),
            &book(),
        )
        .expect("a schedule")
        .expect("a positive schedule");
        s.next().expect("a first blow").t
    };
    let fa = first(&a, &fragile);
    let fb = first(&sturdy_ch, &sturdy);
    assert!((f(ra.get("rows").at(0).get("trace").at(0).get("t")) - fa).abs() < 1e-12);
    assert!((f(rb.get("rows").at(0).get("trace").at(0).get("t")) - fb).abs() < 1e-12);
    assert_ne!(fa, fb, "the two weapons really differ");
    assert!(f(ra.get("durability").get("fightsWithBreak")) > 0.0);
    assert_eq!(f(rb.get("durability").get("fightsWithBreak")), 0.0);
    for x in rb.get("rows").items() {
        assert_eq!(
            f(x.get("condition").get("main")),
            100000.0 - f(x.get("wear")),
            "the sturdy item lost only its own ordinary wear"
        );
    }
    assert_eq!(f(rb.get("outcomes").get("noWeaponLeft")), 0.0);
    assert_eq!(
        ra.get("durability"),
        &durability_stats(ra.get("rows").items())
    );
    assert_eq!(
        rb.get("durability"),
        &durability_stats(rb.get("rows").items())
    );
    // The caller's items are unchanged: the batch priced copies, not the values it was handed.
    assert_eq!(f(fragile.get("currentCondition")), 6.0);
    assert_eq!(f(sturdy.get("currentCondition")), 100000.0);
}
