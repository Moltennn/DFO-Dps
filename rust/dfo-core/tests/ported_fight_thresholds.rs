//! Ported from `test/fight.test.js` §41-56 and `test/berserker.test.js` §63-75: axe mastery pays only below the half
//! line, blunt at and above it (both at the boundary), and Frenzy reads the ATTACKER's health only.
//!
//! LOCAL INVARIANTS on known values. The JS checked these against `weaponPastPct`/`martialBlowPct` upstream; the recorded
//! local answers are the same at `gameBuild: '14512'` (`node /tmp/opencode/forge/fightBerserker.mjs`).

mod ported_common;

use dfo_core::model_blow::{martial_blow_pct, martial_pace, mastery_pct, weapon_of};
use ported_common::*;

/// A mastered attacker at skill 130 with the weapon's own skill id.
fn mastered(template: f64, skill: f64) -> (Value, Value) {
    let item = weapon(template, 9.0, 1.0);
    let mut ch = Desc::new()
        .level(1.0)
        .online(true)
        .master_skills(true)
        .mastered(&[skill])
        .skills(0.0)
        .skill(skill as usize, 130.0)
        .sim(Some(item.clone()));
    ch.set(
        "stats",
        obj([
            ("strength", n(50.0)),
            ("speed", n(50.0)),
            ("agility", n(50.0)),
        ]),
    );
    (ch, weapon_of(&item, false))
}

fn at(ch: &Value, w: &Value, share: f64) -> f64 {
    mastery_pct(
        ch,
        w,
        &obj([("healthShare", n(share)), ("gameBuild", s("14512"))]),
    )
}

#[test]
fn axe_pays_only_below_half_and_blunt_at_and_above() {
    // ORACLE-DERIVED (fight 1): at gameBuild 14512, axe (skill 31) pays 18 below 0.5 (the boundary itself 0); blunt
    // (skill 32) pays 18 at and above 0.5, 0 below - each of the JS's seven shares.
    let (axe_ch, axe_w) = mastered(127.0, 31.0);
    for (share, want) in [
        (0.9, 0.0),
        (0.75, 0.0),
        (0.6, 0.0),
        (0.5, 0.0),
        (0.49, 18.0),
        (0.4, 18.0),
        (0.2, 18.0),
    ] {
        assert_eq!(at(&axe_ch, &axe_w, share), want, "axe at {share}");
    }
    let (blunt_ch, blunt_w) = mastered(126.0, 32.0);
    for (share, want) in [
        (0.9, 18.0),
        (0.75, 18.0),
        (0.6, 18.0),
        (0.5, 18.0),
        (0.49, 0.0),
        (0.4, 0.0),
        (0.2, 0.0),
    ] {
        assert_eq!(at(&blunt_ch, &blunt_w, share), want, "blunt at {share}");
    }
}

#[test]
fn frenzy_reads_the_attackers_health_not_the_foes() {
    // ORACLE-DERIVED: attackerHealthShare 0.4 -> 20 blow pct; 1 -> 0; absent -> 0 (full health).
    let ch = obj([("martialPath", s("berserker"))]);
    let blow = |opts: Value| martial_blow_pct(&ch, None, &opts);
    // The attacker's health moves the blow ...
    assert_eq!(blow(obj([("attackerHealthShare", n(0.4))])), 20.0);
    assert_eq!(blow(obj([("attackerHealthShare", n(0.25))])), 20.0);
    assert_eq!(blow(obj([("attackerHealthShare", n(1.0))])), 0.0);
    assert_eq!(blow(obj([])), 0.0, "the default is full health");
    // ... and the FOE's health alone never does: one value whatever the foe's health.
    let seen: std::collections::BTreeSet<u64> = [0.9, 0.5, 0.25, 0.0]
        .iter()
        .map(|theirs| {
            blow(obj([
                ("attackerHealthShare", n(0.4)),
                ("healthShare", n(*theirs)),
            ]))
            .to_bits()
        })
        .collect();
    assert_eq!(
        seen.len(),
        1,
        "the foe's health never moves the attacker's Frenzy"
    );
    let _ = martial_pace(&ch, &obj([]));
}
