//! Ported from `test/lootCarry.test.js` §247-270: `carry:false` preserves the pre-change seeded floor stream (the literal
//! captured before the carry change), and `carry:true` (the default) differs from it.
//!
//! LOCAL INVARIANT on the recorded seeded stream. The JS compared against `LITERAL` (a run captured before the change);
//! the same literal is reproduced here (`node /tmp/opencode/forge/lootCarry.mjs`).

mod ported_common;

use dfo_core::simulate_fight::simulate_fight;
use ported_common::*;

#[test]
fn explicit_carry_false_preserves_the_original_seeded_floor_stream() {
    // ORACLE-DERIVED: seed 119 (0x77), a 25% humanoid slayer line, health 5000: ttk 269.4661224489796, 295 blows,
    // 5017 damage, no echo; the default carry differs from it and equals an explicit carry:true.
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "affixes",
        arr(vec![obj([
            ("id", s("slayer")),
            ("param", s("humanoid")),
            ("value", n(25.0)),
        ])]),
    );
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
    let mut target = reference_foe(30.0, "tough");
    target.set("group", s("humanoid"));
    let args = obj([
        ("target", target),
        ("health", n(5000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ("seed", n(0x77 as f64)),
        ("trace", b(true)),
    ]);
    let compact = |carry: Option<bool>| {
        let mut a = args.clone();
        if let Some(c) = carry {
            a.set("carry", b(c));
        }
        let r = simulate_fight(&ch, &a, &book()).expect("a fight");
        obj([
            ("seed", r.get("seed").clone()),
            ("ttk", r.get("ttk").clone()),
            ("kills", r.get("kill").clone()),
            ("blows", r.get("blows").clone()),
            ("damageDealt", r.get("damageDealt").clone()),
            ("meleeDamage", r.get("meleeDamage").clone()),
            ("echoDamage", r.get("echoDamage").clone()),
        ])
    };
    let off = compact(Some(false));
    let literal = obj([
        ("seed", n(119.0)),
        ("ttk", n(269.4661224489796)),
        ("kills", b(true)),
        ("blows", n(295.0)),
        ("damageDealt", n(5017.0)),
        ("meleeDamage", n(5017.0)),
        ("echoDamage", n(0.0)),
    ]);
    assert_eq!(off, literal, "carry:false is the recorded floor stream");
    let on = compact(None);
    let on_true = compact(Some(true));
    assert_eq!(on, on_true, "the default is carry:true");
    assert_ne!(on, literal, "carry moves the stream");
    // The exact carry-on card, so the port's own stream is pinned too.
    assert_eq!(f(on.get("ttk")), 265.8048979591837);
    assert_eq!(f(on.get("blows")), 291.0);
    assert_eq!(f(on.get("damageDealt")), 5007.0);
}
