//! The trace and batch work caps, driven through the REAL fight and batch paths with the test-visible `limit_override`.
//!
//! These live in their OWN test binary (blocker 4): the override statics are process-wide, so a test that installs one
//! must not run beside a test that reads the same cap at production size. One binary, one test at a time (`--test-threads
//! 1` is not needed: the three tests below are `#[test]`s that each hold the same lock, but the gate also runs tests of
//! ONE binary across threads, so they take the lock explicitly).
//!
//! The production path is also exercised: `a_small_traced_batch_prices_under_the_production_cap` runs with NO override, so
//! the batch trace check is live at `MAX_BATCH_TRACE_ROWS` rather than dead behind a `usize::MAX` default (blocker 2).
//! LOCAL INVARIANTS: the JS has no trace cap.

use dfo_core::fault::{guard, CoreFault};
use dfo_core::simulate_fight::{
    limit_override, simulate_fight, simulate_fights, MAX_BATCH_TRACE_ROWS, MAX_TRACE_ROWS,
};
use dfo_core::spells::Spellbook;
use dfo_core::value::Value::{self, Bool, Num, Obj, Str};

fn s(text: &str) -> Value {
    Str(text.to_owned())
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Obj(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn theory() -> Value {
    dfo_core::theory::theory_character(&obj([("blade", Num(123.0))])).expect("theory character")
}

/// The override tests share the process-wide statics, so they run one at a time even inside this binary.
fn lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn fight_args() -> Value {
    obj([
        (
            "target",
            obj([("health", Num(5000.0)), ("maxHealth", Num(5000.0))]),
        ),
        ("health", Num(5000.0)),
        ("swing", s("StrikeDown")),
        ("trace", Bool(true)),
        ("maxBlows", Num(100.0)),
        ("maxSeconds", Num(60.0)),
    ])
}

/// No override at all: a small traced batch must price under the PRODUCTION `MAX_BATCH_TRACE_ROWS`. This is what a dead
/// check cannot do wrongly, and it fails if the batch trace limit were `usize::MAX`-only (it is live here).
#[test]
fn a_small_traced_batch_prices_under_the_production_cap() {
    let _serial = lock();
    let book = Spellbook::default();
    let ch = theory();
    let mut args = fight_args();
    args.set("trials", Num(3.0));
    args.set("maxBlows", Num(5.0));
    let out = simulate_fights(&ch, &args, &book).expect("a 3-trial traced batch prices");
    assert_eq!(out.get("trials"), &Num(3.0));
    // Each row kept its trace, and the rows are well under the batch cap.
    let rows = out.get("rows").items();
    assert!(rows.iter().all(|r| r.get("trace").truthy()));
    let kept: usize = rows
        .iter()
        .map(dfo_core::simulate_fight::trace_rows_of)
        .sum();
    assert!(kept <= MAX_BATCH_TRACE_ROWS, "kept {kept} rows");
}

/// Past the cap with a lower test-visible cap: `check_batch_trace_rows` is what refuses, tested through the real batch so
/// deleting its call site in `simulate_fights` lets the batch finish and fails here.
#[test]
fn a_traced_batch_past_the_retained_row_cap_is_refused() {
    let _serial = lock();
    // A cap the first fight already crosses: each 5-blow fight retains about 5 trace rows.
    let _limits = limit_override(MAX_TRACE_ROWS, 2, 0.0);
    let book = Spellbook::default();
    let ch = theory();
    let mut args = fight_args();
    args.set("trials", Num(3.0));
    args.set("maxBlows", Num(5.0));
    match guard(|| simulate_fights(&ch, &args, &book)) {
        Err(CoreFault::Range(message)) => {
            assert!(message.contains("trace rows"), "{message}");
        }
        other => panic!("a traced batch past the retained-row cap must refuse: {other:?}"),
    }
}

/// The per-fight `MAX_TRACE_ROWS` cap, through the real fight, so deleting a `push_trace` site fails this.
#[test]
fn a_trace_past_the_row_cap_is_a_range_error_not_an_out_of_memory() {
    let _serial = lock();
    let _limits = limit_override(2, MAX_BATCH_TRACE_ROWS, 0.0);
    let book = Spellbook::default();
    let ch = theory();
    let out = guard(|| simulate_fight(&ch, &fight_args(), &book));
    match out {
        Err(CoreFault::Range(message)) => {
            assert!(message.contains("trace"), "{message}");
            assert!(message.contains("2"), "{message}");
        }
        other => panic!("a trace past the (small) row cap must refuse: {other:?}"),
    }
}

/// The relay batch's own trace cap, through the real batch: `relay_trace_rows_of` sums `trace` + `traceAll` +
/// `claimLog`, and `check_batch_trace_rows` must be called after each relay fight. Deleting that call site in
/// `simulate_relay_fights` lets the batch finish and fails here. LOCAL INVARIANT: the JS has no trace cap.
#[test]
fn a_traced_relay_batch_past_the_retained_row_cap_is_refused() {
    let _serial = lock();
    // A cap the first relay fight already crosses: any kill claims many rows across trace, traceAll and claimLog.
    let _limits = limit_override(MAX_TRACE_ROWS, 2, 0.0);
    let book = Spellbook::default();
    let item = obj([
        ("group", s("Weapons")),
        ("templateIndex", Num(121.0)),
        ("material", Num(9.0)),
        ("name", s("sword")),
        ("flags", Num(0.0)),
        ("maxCondition", Num(1000.0)),
        ("currentCondition", Num(1000.0)),
        ("equipSlot", Num(19.0)),
    ]);
    let ch = dfo_core::save::character_from_save(
        &obj([
            ("name", s("fixture")),
            ("level", Num(30.0)),
            ("raceId", Num(1.0)),
            ("race", s("fixture")),
            (
                "stats",
                obj([
                    ("strength", Num(70.0)),
                    ("agility", Num(60.0)),
                    ("speed", Num(60.0)),
                    ("luck", Num(50.0)),
                ]),
            ),
            (
                "skills",
                dfo_core::value::Value::Arr(vec![Num(70.0), Num(40.0), Num(50.0)]),
            ),
            ("health", Num(100.0)),
            ("maxHealth", Num(100.0)),
            ("reflexes", Num(2.0)),
            (
                "career",
                obj([
                    ("weaponArmorShieldsBitfield", Num(0.0)),
                    ("abilityFlagsAndSpellPointsBitfield", Num(0.0)),
                    ("attackModifierFlags", Num(0.0)),
                ]),
            ),
            ("items", dfo_core::value::Value::Arr(vec![])),
            ("activeEffects", dfo_core::value::Value::Arr(vec![])),
            ("masterSkills", Bool(false)),
            ("masteredSkills", dfo_core::value::Value::Arr(vec![])),
            (
                "_mods",
                obj([
                    ("stats", Obj(vec![])),
                    ("skills", Obj(vec![])),
                    ("statMax", Obj(vec![])),
                ]),
            ),
            (
                "_enchantMods",
                obj([("skillMods", Obj(vec![])), ("chanceToHitMod", Num(0.0))]),
            ),
        ]),
        &obj([("online", Bool(false))]),
    );
    let mut args = obj([
        (
            "target",
            dfo_core::analyze::gate_target(&Num(45.0), &obj([("health", Num(2000.0))])),
        ),
        ("health", Num(2000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("trace", Bool(true)),
        (
            "seeds",
            dfo_core::value::Value::Arr(vec![Num(1.0), Num(2.0), Num(3.0)]),
        ),
    ]);
    args.set("seed", Num(1.0));
    match guard(|| dfo_core::relay_fight::simulate_relay_fights(&ch, &args, &book)) {
        Err(CoreFault::Range(message)) => {
            assert!(message.contains("trace rows"), "{message}");
        }
        other => panic!("a traced relay batch past the retained-row cap must refuse: {other:?}"),
    }
}

/// The running batch blow cap, through the real batch, so deleting its `check_batch_blows` call site fails this.
#[test]
fn a_running_batch_blow_count_past_the_cap_is_refused_through_the_real_batch() {
    let _serial = lock();
    let _limits = limit_override(MAX_TRACE_ROWS, MAX_BATCH_TRACE_ROWS, 1.0);
    let book = Spellbook::default();
    let ch = theory();
    let mut args = fight_args();
    args.set("trace", Bool(false));
    args.set("trials", Num(2.0));
    args.set("maxBlows", Num(10.0));
    match guard(|| simulate_fights(&ch, &args, &book)) {
        Err(CoreFault::Range(message)) => {
            assert!(message.contains("batch ran past"), "{message}");
        }
        other => panic!("a batch past the running blow cap must refuse: {other:?}"),
    }
}
