//! Ported from `test/postBreakSchedule.test.js` §126-158, §194-206 and §222-245: the local half of the post-break schedule —
//! the exact five-tick gap from a break to the survivor's next blow, the swing in flight completing, the single-schedule
//! control, and durability on = off. The machine comparison (the vendored game) is lost; every literal here was printed by
//! the JavaScript's production `simulateFight` (`node /tmp/opencode/forge/postBreak.mjs`, `pb4.mjs`, `pb5.mjs`).

mod ported_common;

use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::{create_tier_cache, simulate_fight_cached, FightRolls};
use ported_common::*;

fn desc() -> Desc {
    Desc::new()
        .level(30.0)
        .race(1.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0)
}

struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}

/// `postBreakSchedule.test.js`'s `build()` + `fight()`: a condition 0.1 roll, a 1e7 pool, trace and durability.
fn fight(main: &Value, off: Option<&Value>, dual: bool, seed: f64, max_blows: f64) -> Value {
    let mut ch = desc().sim(Some(main.clone()));
    if let Some(off) = off {
        ch.set("offWeapon", off.clone());
        ch.set("_dual", b(dual));
    }
    let mut args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(1e7)),
        ("weapon", dfo_core::model_blow::weapon_of(main, false)),
        ("seed", n(seed)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(max_blows)),
    ]);
    if off.is_some() && dual {
        args.set("dual", b(true));
    }
    let mut condition = Fixed(0.1);
    simulate_fight_cached(
        &ch,
        &args,
        &book(),
        &mut create_tier_cache(),
        FightRolls {
            cws: None,
            condition: Some(&mut condition),
        },
    )
    .expect("a fight")
}

fn item(template: f64, condition: f64) -> Value {
    let mut it = weapon(template, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(condition));
    it
}

fn times(run: &Value) -> Vec<f64> {
    run.get("trace")
        .items()
        .iter()
        .map(|e| f(e.get("t")))
        .collect()
}

fn hands(run: &Value) -> Vec<String> {
    run.get("trace")
        .items()
        .iter()
        .map(|e| e.get("hand").as_str().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn a_dual_main_hand_break_waits_the_swing_in_flight_plus_two_ticks() {
    // ORACLE-DERIVED (postBreakSchedule 3): the main hand at condition 1 breaks on blow 0; the next blow is 5 ticks later
    // (3 to finish the swing + 2 to hit), exactly, then one swing apart; only the main survives; the breaking blow still
    // lands its melee whole.
    let main = item(121.0, 1.0);
    let off = item(121.0, 1000.0);
    let run = fight(&main, Some(&off), true, 0.0, 8.0);
    let tick = f(run.get("schedule").get("mainTick"));
    let near_eps = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near_eps(tick, 0.18306122448979592), "tick {tick}");
    let t = times(&run);
    assert_eq!(hands(&run), ["main"; 8]);
    assert!(
        near_eps(t[1] - t[0], 5.0 * tick),
        "five ticks: {}",
        t[1] - t[0]
    );
    assert!(near_eps(t[2] - t[1], 5.0 * tick));
    assert!(near_eps(t[0], 0.36612244897959184));
    assert!(near_eps(t[1], 1.2814285714285714));
    let first = run.get("trace").at(0);
    assert!(first.get("broke").truthy());
    // After the break the main hand is gone: the next blow (trace[1]) is the off hand's replacement, and the row records
    // what is still equipped.
    assert_eq!(
        run.get("trace").at(1).get("equippedAfter"),
        &obj([("main", b(true)), ("off", b(false))])
    );
    assert!(first.get("meleeApplied").truthy());
    assert_eq!(f(first.get("blowDamage")), 4.0);
    assert_eq!(f(first.get("damage")), 4.0);
}

#[test]
fn a_dual_off_hand_break_waits_the_flurry_blow_in_flight_plus_two_ticks() {
    // ORACLE-DERIVED (postBreakSchedule 4): the off hand at condition 1 breaks on blow 1; the next blow (the lone main's)
    // is 5 ticks after that flurry blow's hit; hands main, off, then main; the off hand's breaking blow still lands.
    let main = item(121.0, 1000.0);
    let off = item(121.0, 1.0);
    let run = fight(&main, Some(&off), true, 0.0, 8.0);
    let tick = f(run.get("schedule").get("mainTick"));
    let near_eps = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let t = times(&run);
    assert_eq!(
        hands(&run),
        ["main", "off", "main", "main", "main", "main", "main", "main"]
    );
    assert!(near_eps(t[1], 1.0983673469387756));
    assert!(
        near_eps(t[2] - t[1], 5.0 * tick),
        "five ticks: {}",
        t[2] - t[1]
    );
    assert!(near_eps(t[2], 2.013673469387755));
    let b = run.get("trace").at(1);
    assert!(b.get("broke").truthy());
    assert!(b.get("meleeApplied").truthy());
    assert_eq!(f(b.get("blowDamage")), f(b.get("damage")));
    assert!(f(b.get("blowDamage")) > 0.0);
}

#[test]
fn a_single_schedule_with_an_unused_off_weapon_is_the_pair_lead_swing() {
    // ORACLE-DERIVED (postBreakSchedule 5): `_dual` false and no `dual` arg: the schedule is single (the off weapon never
    // swings), every blow is main, and the main hand at condition 1 breaks on its first blow; the blows keep the fresh
    // lead swing's cadence (tick 0.18306122448979592, the same five-tick spacing).
    let main = item(121.0, 1.0);
    let off = item(121.0, 1000.0);
    let run = fight(&main, Some(&off), false, 0.0, 8.0);
    assert_eq!(run.get("schedule").get("schedule").as_str(), Some("single"));
    let tick = f(run.get("schedule").get("tick"));
    let near_eps = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near_eps(tick, 0.18306122448979592), "tick {tick}");
    assert_eq!(hands(&run), ["main"; 8]);
    let t = times(&run);
    assert!(near_eps(t[1] - t[0], 5.0 * tick));
    assert!(near_eps(t[0], 0.36612244897959184));
    assert!(near_eps(t[3], 3.1120408163265307));
    assert!(run.get("trace").at(0).get("broke").truthy());
}

#[test]
fn a_held_burden_fraction_pays_a_whole_tick_in_the_swing_in_flight() {
    // ORACLE-DERIVED (postBreakSchedule 7's local bounds; its swing-machine comparison is lost): a weak wielder
    // (Strength 10) with a condition-3 off hand owes a fractional burden the schedule reports as 0.4842015371477366
    // ticks — after 0.4 and before 0.5, so three off blows pay one whole held tick. The off hand breaks on that third
    // blow (the pair's sixth hit, index 5), and the held tick is then paid at the survivor's tick: the gap from the break
    // blow to the next survivor hit is 1.1477938775510204 s, over six 0.15 s ticks.
    use dfo_core::rolls::Rolls;
    use dfo_core::simulate_fight::{
        create_attack_schedule, create_tier_cache, simulate_fight_cached, FightRolls,
    };
    struct Fixed(f64);
    impl Rolls for Fixed {
        fn roll(&mut self) -> f64 {
            self.0
        }
    }
    let main = weapon(121.0, 9.0, 1.0);
    let mut off = weapon(120.0, 9.0, 1.0);
    off.set("equipSlot", n(21.0));
    let strength_10 = Desc::new()
        .level(30.0)
        .race(1.0)
        .stat("strength", 10.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0);
    let mut ch = strength_10.sim(Some(main.clone()));
    ch.set("offWeapon", off.clone());
    ch.set("_dual", b(true));
    let sched = create_attack_schedule(
        &ch,
        &obj([
            ("target", reference_foe(30.0, "soft")),
            ("health", n(1e7)),
            ("dual", b(true)),
        ]),
        &book(),
    )
    .expect("a schedule")
    .expect("a dual schedule");
    let hold = f(sched.assumptions.get("offHandHoldTicks"));
    assert!(
        hold > 0.4 && hold < 0.5,
        "a fractional burden ({hold} ticks)"
    );
    assert!(near_eps(hold, 0.4842015371477366, 1e-12), "hold {hold}");
    // The third off blow (index 5 in the pair's trace; condition 3 breaks it there) and the survivor's next hit.
    let run = |condition: f64| {
        let mut it = off.clone();
        it.set("currentCondition", n(condition));
        let mut c = strength_10.sim(Some(main.clone()));
        c.set("offWeapon", it);
        c.set("_dual", b(true));
        let mut condition_rolls = Fixed(0.1);
        simulate_fight_cached(
            &c,
            &obj([
                ("target", reference_foe(30.0, "soft")),
                ("health", n(1e7)),
                ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
                ("seed", n(0.0)),
                ("durability", b(true)),
                ("trace", b(true)),
                ("maxBlows", n(8.0)),
                ("dual", b(true)),
            ]),
            &book(),
            &mut create_tier_cache(),
            FightRolls {
                cws: None,
                condition: Some(&mut condition_rolls),
            },
        )
        .expect("a fight")
    };
    // The fixture's own condition (3) is the one that breaks on the third off blow.
    let r = run(3.0);
    let trace = r.get("trace").items();
    assert!(
        trace[5].get("broke").truthy(),
        "the off hand breaks on its third blow"
    );
    assert_eq!(trace[5].get("hand").as_str(), Some("off"));
    let gap = f(trace[6].get("t")) - f(trace[5].get("t"));
    assert!(
        gap > 6.0 * 0.15,
        "the break swing's tail plus its held tick: {gap}"
    );
    assert!(near_eps(gap, 1.1477938775510204, 1e-12), "gap {gap}");
}

#[test]
fn with_no_break_durability_changes_nothing_and_each_off_blow_drifts_by_the_averaged_hold() {
    // ORACLE-DERIVED (postBreakSchedule 8): nothing breaks over six blows; durability on and off give the same times;
    // each off blow before a hit adds the exchange's averaged held burden (0.09 ticks) of drift, and nothing else.
    let main = item(121.0, 1000.0);
    let off = item(121.0, 1000.0);
    let on = fight(&main, Some(&off), true, 3.0, 6.0);
    let off_run = {
        let mut ch = desc().sim(Some(main.clone()));
        ch.set("offWeapon", off.clone());
        ch.set("_dual", b(true));
        dfo_core::simulate_fight::simulate_fight(
            &ch,
            &obj([
                ("target", reference_foe(30.0, "tough")),
                ("health", n(1e7)),
                ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
                ("seed", n(3.0)),
                ("dual", b(true)),
                ("trace", b(true)),
                ("maxBlows", n(6.0)),
            ]),
            &book(),
        )
        .expect("a fight")
    };
    assert!(on.get("breaks").items().is_empty(), "nothing breaks");
    assert_eq!(
        times(&on),
        times(&off_run),
        "durability on = durability off"
    );
    let tick = f(on.get("schedule").get("mainTick"));
    let hold = f(on.get("schedule").get("offHandHoldTicks"));
    let near_eps = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(hold > 0.0 && hold < 0.2, "a fractional burden ({hold})");
    assert!(near_eps(hold, 0.08999999999999986), "hold {hold}");
    // The machine's hits at this tick (no held tick owed yet), so the drift below is measured against them.
    let machine = [
        0.36612244897959184,
        1.0983673469387756,
        1.8306122448979596,
        2.5628571428571436,
        3.2951020408163276,
        4.027346938775511,
    ];
    let t = times(&off_run);
    assert_eq!(t.len(), 6);
    for (i, m) in machine.iter().enumerate() {
        let off_blows_before = (i / 2) as f64;
        let drift = t[i] - m;
        assert!(
            near_eps(drift, off_blows_before * hold * tick),
            "blow {i}: drift {drift} vs {off_blows_before} x {hold} ticks"
        );
    }
    assert!(near_eps(t[0], machine[0]));
    assert!(near_eps(t[1], machine[1]));
}
