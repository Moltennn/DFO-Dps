//! Ported from `test/allowance.test.js` §327-421 (the headline group): the non-relay targets carry no allowance and
//! keep the per-hit TTK, and the allowance is per player (a group scales the pool, not the allowance).
//!
//! LOCAL INVARIANTS on known values. The JS measured these on the GEARED theory build; the same local answers are
//! recorded here (`node /tmp/opencode/forge/allowanceHeadline.mjs`). The relay law itself is frozen in tests/allowance.rs.

mod ported_common;

use dfo_core::theory::theory_character;
use ported_common::*;

fn geared() -> Value {
    theory_character(&obj([
        ("gearLB", n(240.0)),
        ("gearCS", n(540.0)),
        ("damagePct", n(40.0)),
    ]))
    .expect("the geared theory character")
}

#[test]
fn a_non_relay_target_carries_no_allowance_and_keeps_the_per_hit_ttk() {
    // ORACLE-DERIVED: a plain reference foe and a curbing boss both have `allowance: null`; the curbing boss's ttk is
    // its per-hit ttkCapOnly.
    let ch = geared();
    let plain = analyze(
        &ch,
        &obj([("target", reference_foe(45.0, "tough")), ("health", n(0.0))]),
    )
    .to_value();
    assert!(
        plain.get("allowance").is_nullish(),
        "a plain foe has no allowance"
    );

    let curb_target = {
        let mut t = reference_foe(45.0, "tough");
        t.set("isBoss", b(true));
        t.set("hitCap", n(0.0));
        t
    };
    let curb = analyze(
        &ch,
        &obj([
            ("target", curb_target),
            ("traits", arr(vec![s("curbing")])),
            ("health", n(5000.0)),
        ]),
    )
    .to_value();
    assert!(
        curb.get("allowance").is_nullish(),
        "a curbing boss has no allowance"
    );
    assert!(
        near_eps(f(curb.get("ttk")), f(curb.get("ttkCapOnly")), 1e-12),
        "a curbing boss keeps the per-hit TTK"
    );
}

#[test]
fn the_allowance_is_per_player_a_group_scales_the_pool_not_the_allowance() {
    // ORACLE-DERIVED: a four-player gate has `allowance.players` 4 and a 12000-per-player share (48000 pool); four equal
    // players kill in the time one does.
    let ch = geared();
    let g4 = dfo_core::analyze::gate_target(&n(45.0), &obj([("players", n(4.0))]));
    assert_eq!(f(g4.get("allowance").get("players")), 4.0);
    assert_eq!(g4.get("allowance").get("phases").items().len(), 2);
    let four = analyze(
        &ch,
        &obj([
            ("target", g4.clone()),
            ("health", g4.get("maxHealth").clone()),
            ("rri", b(true)),
            ("stacks", n(5.0)),
        ]),
    )
    .to_value();
    let solo = analyze(
        &ch,
        &obj([
            (
                "target",
                dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined),
            ),
            ("health", n(12000.0)),
            ("rri", b(true)),
            ("stacks", n(5.0)),
        ]),
    )
    .to_value();
    assert!(
        near_eps(f(four.get("ttk")), f(solo.get("ttk")), 1e-9),
        "four equal players kill in the time one does: {} vs {}",
        f(four.get("ttk")),
        f(solo.get("ttk"))
    );
    assert_eq!(f(four.get("allowance").get("share")), 12000.0);
}
