//! Ported from `test/target.test.js` §181-247 and §271-339 (the local, oracle-pinned values): monster hide and natural
//! resistance use the career and stats, career tolerances have their precedence, element share, the saving throw, and the
//! material requirement is a damage multiplier.
//!
//! LOCAL INVARIANTS on known values. The JS compared these to the vendored body; the values below were printed by the
//! JavaScript and re-derived from the same `enemyTarget` mobile (`node /tmp/opencode/forge/target.mjs`). The frozen
//! `tests/target.rs` vectors sample about 17% of the bodies; these pin the named hides and tolerances.

mod ported_common;

use dfo_core::mint::{enemy_target, material_requirement_multiplier, EnemyOpts};
use dfo_core::target::{
    career_tolerance, element_share, intrinsic_damage, natural_damage_resistance, Career, Target,
    Tolerance, Weapon,
};
use ported_common::*;

fn foe(mobile: f64) -> Target {
    enemy_target(
        mobile,
        &EnemyOpts {
            player_level: Some(45.0),
            exact_level: true,
            ..Default::default()
        },
        &dfo_core::boot::Boot::from_code(0),
        Some(&mut || 0.5),
    )
    .expect("a minted foe")
}

fn blade() -> Weapon {
    Weapon {
        skill_id: Some(29.0),
        ..Weapon::default()
    }
}

fn blunt() -> Weapon {
    Weapon {
        skill_id: Some(32.0),
        ..Weapon::default()
    }
}

#[test]
fn monster_hide_and_natural_resistance_use_the_career_and_stats() {
    // ORACLE-DERIVED: the named hides.
    for (mobile, weapon, want) in [
        (31.0, blade(), 95.0),  // Daedra Lord x0.95
        (36.0, blade(), 90.0),  // Iron Atronach edged x0.9
        (36.0, blunt(), 60.0),  // Iron Atronach blunt x0.6
        (38.0, blunt(), 140.0), // Ice Atronach blunt x1.4
        (15.0, blade(), 80.0),  // Skeletal Warrior x0.8
        (22.0, blade(), 71.0),  // Gargoyle edged x0.71
        (22.0, blunt(), 121.0), // Gargoyle blunt x1.21
        (2.0, blade(), 126.0),  // Spriggan edged x1.26
        (34.0, blade(), 100.0), // animal x1
    ] {
        let t = foe(mobile);
        assert_eq!(
            intrinsic_damage(Some(&t), 100.0, Some(&weapon), false),
            want,
            "mobile {mobile}"
        );
    }
    // A career stat block adds natural resistance, and the hide subtracts it once.
    let career = Career {
        stats: [
            Some(80.0), // strength
            None,       // intelligence
            Some(90.0), // willpower
            None,       // agility
            Some(70.0), // endurance
            None,       // personality
            None,       // speed
            None,       // luck
        ],
        ..Default::default()
    };
    let strong = enemy_target(
        31.0,
        &EnemyOpts {
            player_level: Some(45.0),
            exact_level: true,
            career: Some(career),
            ..Default::default()
        },
        &dfo_core::boot::Boot::from_code(0),
        Some(&mut || 0.5),
    )
    .expect("a strong daedra");
    assert!(
        near_eps(natural_damage_resistance(Some(&strong)), 0.11, 1e-6),
        "natural {}",
        natural_damage_resistance(Some(&strong))
    );
    assert_eq!(
        intrinsic_damage(Some(&strong), 100.0, Some(&blade()), false),
        84.0,
        "x0.95 less the 11% natural resistance, rounded once"
    );
}

#[test]
fn career_tolerances_have_their_precedence_and_element_share() {
    // ORACLE-DERIVED: Resistant outranks Immune; each flag maps to its own tolerance; a missing flag is Normal.
    let c = |k: &str, v: f64| {
        let mut cc = Career::default();
        match k {
            "r" => cc.resistance_flags = Some(v),
            "i" => cc.immunity_flags = Some(v),
            "l" => cc.low_tolerance_flags = Some(v),
            "c" => cc.critical_weakness_flags = Some(v),
            _ => {}
        }
        cc
    };
    assert_eq!(
        career_tolerance(&c("r", 8.0), 8.0),
        Tolerance::Resistant,
        "Resistant outranks Immune"
    );
    assert_eq!(career_tolerance(&c("i", 8.0), 8.0), Tolerance::Immune);
    assert_eq!(career_tolerance(&c("l", 8.0), 8.0), Tolerance::LowTolerance);
    assert_eq!(
        career_tolerance(&c("c", 8.0), 8.0),
        Tolerance::CriticalWeakness
    );
    assert_eq!(career_tolerance(&Career::default(), 8.0), Tolerance::Normal);
    // Both flags set: Resistant wins.
    let both = Career {
        resistance_flags: Some(8.0),
        immunity_flags: Some(8.0),
        ..Default::default()
    };
    assert_eq!(career_tolerance(&both, 8.0), Tolerance::Resistant);

    // Element share.
    let res = Target {
        career: c("r", 8.0),
        ..Default::default()
    };
    assert_eq!(element_share(Some(&res), Some("fire")), 0.5);
    assert_eq!(
        element_share(
            Some(&Target {
                career: c("i", 8.0),
                ..Default::default()
            }),
            Some("fire")
        ),
        0.0
    );
    assert_eq!(
        element_share(
            Some(&Target {
                career: Career::default(),
                ..Default::default()
            }),
            Some("fire")
        ),
        1.0
    );
    assert_eq!(
        element_share(Some(&res), Some("frost")),
        1.0,
        "an element it does not name"
    );
}

#[test]
fn the_material_requirement_is_a_damage_multiplier_not_a_to_hit_term() {
    // ORACLE-DERIVED: (5,2) 0.4, (4,2) 0.6, (5,4) 0.8, the 0.9 penalty cap, exactly at and above 1, and hard mode 0.
    assert!(near_eps(
        material_requirement_multiplier(Some(5.0), Some(Some(2.0)), true),
        0.4,
        1e-6
    ));
    assert!(near_eps(
        material_requirement_multiplier(Some(4.0), Some(Some(2.0)), true),
        0.6,
        1e-6
    ));
    assert!(near_eps(
        material_requirement_multiplier(Some(5.0), Some(Some(4.0)), true),
        0.8,
        1e-6
    ));
    assert!(near_eps(
        material_requirement_multiplier(Some(9.0), Some(Some(0.0)), true),
        0.1,
        1e-6
    ));
    assert!(near_eps(
        material_requirement_multiplier(Some(6.0), Some(Some(1.0)), true),
        0.1,
        1e-6
    ));
    assert_eq!(
        material_requirement_multiplier(Some(5.0), Some(Some(5.0)), true),
        1.0,
        "exactly at the requirement"
    );
    assert_eq!(
        material_requirement_multiplier(Some(5.0), Some(Some(9.0)), true),
        1.0,
        "above the requirement"
    );
    assert_eq!(
        material_requirement_multiplier(Some(-1.0), Some(Some(0.0)), true),
        1.0
    );
    assert_eq!(
        material_requirement_multiplier(Some(5.0), Some(Some(2.0)), false),
        0.0,
        "hard mode refuses the blow"
    );
}
