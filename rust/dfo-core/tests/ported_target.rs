//! Ported from `test/target.test.js` §181-247 and §271-339 (the local, oracle-pinned values): monster hide and natural
//! resistance use the career and stats, career tolerances have their precedence, element share, the saving throw, and the
//! material requirement is a damage multiplier.
//!
//! LOCAL INVARIANTS on known values. The JS compared these to the vendored body; the values below were printed by the
//! JavaScript and re-derived from the same `enemyTarget` mobile (`node /tmp/opencode/forge/target.mjs`). The frozen
//! `tests/target.rs` vectors sample about 17% of the bodies; these pin the named hides and tolerances.
//!
//! The tail (this file's last four tests) is ported from `test/targetBody.test.js` §135-203: F6's level refusals and F8's
//! one construction path — the stand-ins' bodies, compared field for field against `standInTarget`.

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

#[test]
fn a_missing_null_or_invalid_level_never_becomes_level_zero() {
    // ORACLE-DERIVED (targetBody F6): a monster takes its minted row's level (21 for the Daedra Lord 31) whatever the
    // caller passes or omits, labelled 'mint'; an explicit valid level is a labelled 'override' (30); any invalid level
    // (0, -1, 2.5, NaN, infinities) is REFUSED, never coerced to 0; a monster level that disagrees with the player level
    // is refused; a class foe has no level of its own (its player's must be handed) and the watchman's roll must be
    // answered.
    use dfo_core::boot::Boot;
    use dfo_core::mint::Refused;
    let boot = Boot::shipped();
    let opts = |level: Option<f64>| EnemyOpts {
        level,
        ..Default::default()
    };
    let lord = enemy_target(31.0, &opts(None), &boot, Some(&mut || 0.5)).expect("a monster body");
    assert_eq!(lord.level, Some(21.0));
    assert_eq!(lord.level_source.as_deref(), Some("mint"));
    let over =
        enemy_target(31.0, &opts(Some(30.0)), &boot, Some(&mut || 0.5)).expect("an override");
    assert_eq!(over.level, Some(30.0));
    assert_eq!(over.level_source.as_deref(), Some("override"));
    for bad in [0.0, -1.0, 2.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            enemy_target(31.0, &opts(Some(bad)), &boot, Some(&mut || 0.5)),
            Err(Refused),
            "level {bad}"
        );
        // A class foe's player level is refused by the same law.
        assert_eq!(
            enemy_target(128.0, &opts(Some(bad)), &boot, Some(&mut || 0.5)),
            Err(Refused),
            "class level {bad}"
        );
    }
    // The two levels must agree when both are handed.
    assert_eq!(
        enemy_target(
            31.0,
            &EnemyOpts {
                level: Some(20.0),
                player_level: Some(21.0),
                ..Default::default()
            },
            &boot,
            Some(&mut || 0.5)
        ),
        Err(Refused)
    );
    // A class foe has no level of its own: the player's must be handed.
    assert_eq!(
        enemy_target(128.0, &opts(None), &boot, Some(&mut || 0.5)),
        Err(Refused)
    );
    // The watchman (146) rolls Range(3, 7) unless `exact_level`, so without `rolls` there is no level to mint.
    assert_eq!(
        enemy_target(
            146.0,
            &EnemyOpts {
                level: Some(20.0),
                ..Default::default()
            },
            &boot,
            None
        ),
        Err(Refused)
    );
}

#[test]
fn the_breach_skyketch_and_abyss_bodies_are_one_construction_path() {
    // ORACLE-DERIVED (targetBody F8): the stand-ins are armour 60 on seven parts, every metal bites (minMetalToHit 0),
    // skills 100, the Daedra Lord at 21 and the Iron Atronach at 16; each encounter's body is standInTarget's field for
    // field — combatLevel, all 35 skills, armourValues, minMetalToHit, careerIndex, affinity, mobileType, isClass and the
    // eight stats, the fields `compareBody` reads (upstreamBodies.mjs:107-122) — the content level stays the boss's own
    // field, and the traits ride as before.
    use dfo_core::boot::Boot;
    use dfo_core::mint::stand_in_target;
    let boot = Boot::shipped();
    let ruhn = stand_in_target(31.0, &boot).expect("Ruhn");
    let iron = stand_in_target(36.0, &boot).expect("Iron");
    assert_eq!(ruhn.armor_values, vec![60.0; 7]);
    assert_eq!(iron.armor_values, vec![60.0; 7]);
    assert_eq!(ruhn.min_metal_to_hit, Some(0.0));
    assert_eq!(iron.min_metal_to_hit, Some(0.0));
    assert_eq!(ruhn.level, Some(21.0));
    assert_eq!(iron.level, Some(16.0));
    let skills_of = |t: &dfo_core::target::Target| {
        (0..35)
            .map(|i| {
                t.skills
                    .iter()
                    .find(|(id, _)| *id == i64::from(i))
                    .map_or(0.0, |(_, v)| *v)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(skills_of(&ruhn), vec![100.0; 35]);
    assert_eq!(skills_of(&iron), vec![100.0; 35]);
    assert_eq!(ruhn.live.stats, [50.0; 8]);
    assert_eq!(iron.live.stats, [50.0; 8]);
    // Each encounter's body is standInTarget's, over the fields `compareBody` reads (upstreamBodies.mjs:107-122):
    // combatLevel, all 35 skills, the armour values, minMetalToHit, careerIndex, affinity, isClass, mobileType, stats.
    let same_body = |enc: &Value, body: &dfo_core::target::Target, what: &str| {
        assert_eq!(
            f(enc.get("combatLevel")),
            body.combat_level.unwrap(),
            "{what} combatLevel"
        );
        let skills = enc.get("skills");
        for (id, level) in &body.skills {
            assert_eq!(f(skills.get(&id.to_string())), *level, "{what} skill {id}");
        }
        assert_eq!(
            enc.get("armorValues")
                .items()
                .iter()
                .map(f)
                .collect::<Vec<_>>(),
            body.armor_values,
            "{what} armour"
        );
        assert_eq!(
            f(enc.get("minMetalToHit")),
            body.min_metal_to_hit.unwrap(),
            "{what} metal"
        );
        assert_eq!(
            f(enc.get("careerIndex")),
            body.career_index.unwrap(),
            "{what} careerIndex"
        );
        assert_eq!(
            enc.get("affinity").as_str(),
            body.affinity.as_deref(),
            "{what} affinity"
        );
        assert_eq!(
            f(enc.get("mobileType")),
            body.mobile_type.unwrap(),
            "{what} mobileType"
        );
        assert_eq!(
            enc.get("isClass").truthy(),
            body.is_class.unwrap(),
            "{what} isClass"
        );
        for (i, stat) in STAT_KEYS.iter().enumerate() {
            assert_eq!(
                f(enc.get("stats").get(stat)),
                body.live.stats[i],
                "{what} {stat}"
            );
        }
    };
    same_body(
        &dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined),
        &ruhn,
        "gate",
    );
    for level in [1.0, 30.0, 45.0] {
        for (id, body) in [("breach", &ruhn), ("skyketch", &iron), ("abyss", &iron)] {
            let enc = dfo_core::encounters::encounter_target(&s(id), &n(level), &Value::Undefined);
            same_body(&enc, body, &format!("{id} at {level}"));
        }
        // The content level stays the boss's own field, not its body's.
        assert_eq!(
            f(
                dfo_core::encounters::encounter_target(
                    &s("skyketch"),
                    &n(level),
                    &Value::Undefined
                )
                .get("level")
            ),
            level
        );
    }
    assert_eq!(
        dfo_core::encounters::encounter_target(&s("skyketch"), &n(45.0), &Value::Undefined)
            .get("bossTraits")
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["frostproof", "stoneskin"]
    );
    assert_eq!(
        dfo_core::encounters::encounter_target(&s("abyss"), &n(45.0), &Value::Undefined)
            .get("bossTraits")
            .items()
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["spellproof", "stoneskin"]
    );
}
