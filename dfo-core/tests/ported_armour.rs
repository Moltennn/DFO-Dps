//! Ported from `test/armour.test.js`: a piece lands on its own body part, a weapon in the left hand is not a shield, the
//! reduction row is the piece's material value / 2, and condition moves the band.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/armour.mjs` against `src/target.js`). The hide / natural-resistance part of the JS
//! file is a differential against the vendored body, whose numbers are frozen in `tests/target.rs` vectors; it is not
//! re-derived here.

mod ported_common;

use dfo_core::model_blow::weapon_of;
use dfo_core::target::{
    armour_condition_multiplier, armour_material_id, armour_reduction, equip_armour,
    has_worn_equipment, left_hand_shield, struck_slot_item, Item, Strike, Target, Weapon,
};
#[allow(unused_imports)]
use ported_common::*;

/// The JS's `{}` strike in `armourReduction` (edged rows, `sharpEdge` absent -> false).
const PLAIN: Strike = Strike {
    natural: 0.0,
    blunt: false,
    unarmed: false,
    sharp_edge: false,
};

fn piece(template: f64, material: f64, cond: f64) -> Item {
    Item {
        is_armor: true,
        template_index: Some(template),
        material: Some(material),
        current_condition: Some(cond * 1000.0),
        max_condition: Some(1000.0),
        ..Default::default()
    }
}

#[test]
fn a_piece_lands_on_its_own_body_part_and_a_shield_in_the_left_hand() {
    // ORACLE-DERIVED: cuirass->Chest(3), helm->Head(0), greaves->Legs(5), boots->Feet(6), buckler->LeftHand shield.
    let mut t = Target::default();
    let pieces = [
        piece(102.0, 519.0, 1.0),
        piece(107.0, 512.0, 1.0),
        piece(104.0, 512.0, 1.0),
        piece(108.0, 512.0, 1.0),
        piece(109.0, 0.0, 1.0),
    ];
    equip_armour(&mut t, &pieces, false);
    let slot = |part: f64| struck_slot_item(Some(&t), part).and_then(|it| it.template_index);
    assert_eq!(slot(0.0), Some(107.0), "Head");
    assert_eq!(slot(3.0), Some(102.0), "Chest");
    assert_eq!(slot(5.0), Some(104.0), "Legs");
    assert_eq!(slot(6.0), Some(108.0), "Feet");
    assert_eq!(slot(1.0), None, "RightArm is bare");
    assert_eq!(slot(2.0), None, "LeftArm is bare");
    assert_eq!(slot(4.0), None, "Hands are bare");
    assert_eq!(
        left_hand_shield(Some(&t)).and_then(|it| it.template_index),
        Some(109.0)
    );
    assert!(has_worn_equipment(Some(&t)));
    assert!(!has_worn_equipment(Some(&Target::default())));
}

#[test]
fn a_weapon_in_the_left_hand_is_not_a_shield() {
    // ORACLE-DERIVED: a weapon in slot 21 (`LeftHand`) is not a shield, and the Daedra Lord's hide (career 31, x0.95)
    // still takes a 100-point edged blow to 95.
    let t = Target {
        equip_slots: vec![(
            21.0,
            Item {
                is_armor: false,
                template_index: Some(121.0),
                material: Some(9.0),
                ..Default::default()
            },
        )],
        ..daedra_lord()
    };
    assert_eq!(left_hand_shield(Some(&t)), None);
    assert_eq!(
        dfo_core::target::target_part_damage(
            Some(&t),
            100.0,
            3.0,
            Some(&Weapon {
                skill_id: Some(SKILLS_LONG_BLADE),
                ..Default::default()
            }),
            false,
        ),
        95.0,
        "the Daedra Lord hide still applies"
    );
}

/// `enemyTarget(31)`: a gearless Daedra Lord (career group daedra, hide x0.95), 50s stats so natural resistance is 0.
fn daedra_lord() -> Target {
    Target {
        is_player: false,
        is_class: Some(false),
        career_index: Some(31.0),
        live: dfo_core::target::Live {
            stats: [50.0; 8],
            ..Default::default()
        },
        ..Default::default()
    }
}

const SKILLS_LONG_BLADE: f64 = 29.0;

#[test]
fn only_the_struck_parts_piece_replaces_the_hide() {
    // ORACLE-DERIVED (armour "only the struck part's piece replaces the hide"): a gearless Daedra Lord takes 100 to 95
    // on every part; a daedric cuirass (102) on Chest takes it to 34, while Head and Legs keep the hide's 95.
    let w = Weapon {
        skill_id: Some(SKILLS_LONG_BLADE),
        ..Default::default()
    };
    let mut t = daedra_lord();
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&w), false),
        95.0
    );
    equip_armour(&mut t, &[piece(102.0, 521.0, 1.0)], false);
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&w), false),
        34.0,
        "chest: the cuirass, not the hide"
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 0.0, Some(&w), false),
        95.0,
        "head: still the hide"
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 5.0, Some(&w), false),
        95.0,
        "legs: still the hide"
    );
}

#[test]
fn a_weapon_in_the_left_hand_is_not_a_shield_bare() {
    // ORACLE-DERIVED: `hasWornEquipment(enemyTarget(31))` is false - a gearless monster wears nothing.
    assert!(!has_worn_equipment(Some(&daedra_lord())));
}

#[test]
fn the_reduction_row_is_the_materials_value_over_two() {
    // ORACLE-DERIVED: leather (3/2) 1; iron (7/2) 3; daedric (21/2) 10; a shield by material; 100 at row 1 is 88, row 10 is 34.
    assert_eq!(armour_material_id(Some(&piece(102.0, 0.0, 1.0))), 1.0);
    assert_eq!(armour_material_id(Some(&piece(102.0, 512.0, 1.0))), 3.0);
    assert_eq!(armour_material_id(Some(&piece(102.0, 521.0, 1.0))), 10.0);
    assert_eq!(armour_material_id(Some(&piece(109.0, 0.0, 1.0))), 1.0);
    assert_eq!(armour_material_id(Some(&piece(109.0, 521.0, 1.0))), 10.0);
    let leather = armour_reduction(Some(&piece(102.0, 0.0, 1.0)), 100.0, PLAIN);
    let daedric = armour_reduction(Some(&piece(102.0, 521.0, 1.0)), 100.0, PLAIN);
    assert_eq!(leather, 88.0, "edged row 1: x0.88");
    assert_eq!(daedric, 34.0, "edged row 10: x0.34");
    assert!(daedric < leather);
}

#[test]
fn condition_moves_the_band_and_a_worn_piece_protects_less() {
    // ORACLE-DERIVED: 1/0.92/0.75 -> 1; 0.5 -> 1.1; 0.2 -> 1.2; 0.05 and 0 -> 1.5. WITH the wear module's sharp edge:
    // 0.92 -> fround(0.85), 0.8 -> fround(0.95): a sharp piece above 76% still reduces, and better than the plain band.
    let at = |pct: f64| armour_condition_multiplier(Some(&piece(102.0, 521.0, pct)), false);
    assert_eq!(at(1.0), 1.0);
    assert_eq!(at(0.92), 1.0);
    assert_eq!(at(0.75), 1.0);
    assert_eq!(at(0.5), 1.1f32 as f64);
    assert_eq!(at(0.2), 1.2f32 as f64);
    assert_eq!(at(0.05), 1.5f32 as f64);
    assert_eq!(at(0.0), 1.5f32 as f64);
    let sharp = |pct: f64| armour_condition_multiplier(Some(&piece(102.0, 521.0, pct)), true);
    assert_eq!(sharp(0.92), 0.85f32 as f64, "a sharp piece above 92%");
    assert_eq!(sharp(0.8), 0.95f32 as f64, "a sharp piece above 76%");
    assert_eq!(
        sharp(0.5),
        1.1f32 as f64,
        "below 76% the sharp flag is irrelevant"
    );
    // A worn piece protects less than the same piece whole.
    let whole = armour_reduction(Some(&piece(102.0, 521.0, 1.0)), 100.0, PLAIN);
    let worn = armour_reduction(Some(&piece(102.0, 521.0, 0.5)), 100.0, PLAIN);
    assert!(worn > whole, "a worn piece protects less");
}

// ── material, condition and the shield (armour.test.js 139, 145-161) ─────────

fn blunt() -> Weapon {
    Weapon {
        skill_id: Some(32.0),
        ..Default::default()
    }
}

fn edged() -> Weapon {
    Weapon {
        skill_id: Some(SKILLS_LONG_BLADE),
        ..Default::default()
    }
}

#[test]
fn armor_values_is_a_separate_fixed_hit_chance_field() {
    // ORACLE-DERIVED (armour 139): a class foe starts at 100; `armorValues: true` clamps the chest to 60; placement
    // alone leaves the field byte-identical.
    use dfo_core::boot::Boot;
    use dfo_core::mint::{enemy_target, EnemyOpts};
    let opts = EnemyOpts {
        level: Some(30.0),
        ..Default::default()
    };
    let mut t = enemy_target(128.0, &opts, &Boot::shipped(), None).expect("a class foe");
    assert_eq!(t.armor_values.first().copied(), Some(100.0));
    equip_armour(&mut t, &[piece(102.0, 521.0, 1.0)], true);
    assert_eq!(
        t.armor_values.first().copied(),
        Some(60.0),
        "the class clamp"
    );
    let mut u = enemy_target(128.0, &opts, &Boot::shipped(), None).expect("a class foe");
    let before = u.armor_values.clone();
    equip_armour(&mut u, &[piece(102.0, 521.0, 1.0)], false);
    assert_eq!(
        u.armor_values, before,
        "placement alone does not rewrite it"
    );
}

#[test]
fn unarmed_blunt_and_edged_blows_read_different_rows() {
    // ORACLE-DERIVED (armour 145): on a daedric cuirass, unarmed (no weapon) is 30, blunt 40, edged 34 for a 100-point
    // blow.
    let mut t = daedra_lord();
    equip_armour(&mut t, &[piece(102.0, 521.0, 1.0)], false);
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, None, false),
        30.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&blunt()), false),
        40.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&edged()), false),
        34.0
    );
}

#[test]
fn the_reduction_rounds_half_to_even_and_never_goes_below_zero() {
    // ORACLE-DERIVED (armour 146): 5 x 0.34 -> 2, 1 x 0.34 -> 0, a -0.16 natural still 2, and a 1-point blow on the hide
    // rounds to 1.
    assert_eq!(
        armour_reduction(Some(&piece(102.0, 521.0, 1.0)), 5.0, PLAIN),
        2.0
    );
    assert_eq!(
        armour_reduction(Some(&piece(102.0, 521.0, 1.0)), 1.0, PLAIN),
        0.0
    );
    assert_eq!(
        armour_reduction(
            Some(&piece(102.0, 521.0, 1.0)),
            5.0,
            Strike {
                natural: -0.16,
                ..PLAIN
            }
        ),
        2.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&daedra_lord()), 1.0, 3.0, Some(&edged()), false),
        1.0
    );
}

#[test]
fn strong_and_weak_shield_spots_block_at_their_own_chance() {
    // ORACLE-DERIVED (armour 147): a buckler blocks 30 on a strong spot and 20 on a weak one; LeftArm 87.5 (0.3 x 70 +
    // 0.7 x 95) and Chest 90 (0.2 x 70 + 0.8 x 95).
    let mut t = daedra_lord();
    equip_armour(&mut t, &[piece(109.0, 0.0, 1.0)], false);
    let shield = left_hand_shield(Some(&t));
    assert_eq!(
        dfo_core::target::shield_block_chance(&t, true, shield),
        30.0
    );
    assert_eq!(
        dfo_core::target::shield_block_chance(&t, false, shield),
        20.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 2.0, Some(&edged()), false),
        87.5
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&edged()), false),
        90.0
    );
}

#[test]
fn the_incoming_kind_and_the_shields_own_material_and_condition() {
    // ORACLE-DERIVED (armour 148): a leather buckler gives 87.5 edged / 88.7 blunt / 84.2 unarmed; a daedric one 75.5;
    // a 5% one 77.3 (a worn shield protects less).
    let at = |material: f64, cond: f64, w: Option<&Weapon>| {
        let mut t = daedra_lord();
        equip_armour(&mut t, &[piece(109.0, material, cond)], false);
        dfo_core::target::target_part_damage(Some(&t), 100.0, 2.0, w, false)
    };
    assert_eq!(at(0.0, 1.0, Some(&edged())), 87.5);
    assert_eq!(at(0.0, 1.0, Some(&blunt())), 88.7);
    assert_eq!(at(0.0, 1.0, None), 84.2);
    assert_eq!(at(521.0, 1.0, Some(&edged())), 75.5);
    assert_eq!(at(521.0, 0.05, Some(&edged())), 77.3);
}

#[test]
fn a_shield_blocks_only_when_its_average_beats_the_piece_under_it() {
    // ORACLE-DERIVED (armour 149): a daedric cuirass beats a leather buckler on the chest (34), but the Head is blocked
    // at the weak-spot chance (90).
    let mut t = daedra_lord();
    equip_armour(
        &mut t,
        &[piece(102.0, 521.0, 1.0), piece(109.0, 0.0, 1.0)],
        false,
    );
    assert!(!dfo_core::target::shield_beats_under_armour(
        Some(&t),
        3.0,
        None,
        false
    ));
    assert!(dfo_core::target::shield_beats_under_armour(
        Some(&t),
        0.0,
        None,
        false
    ));
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&edged()), false),
        34.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 0.0, Some(&edged()), false),
        90.0
    );
}

#[test]
fn a_shield_can_never_or_always_block_at_the_ends_of_the_chance() {
    // ORACLE-DERIVED (armour 150): a zero-stat foe's tower chance is -10 (never blocked: the hide); a 100-stat foe's is
    // 120 (always: the shield row).
    let low = Target {
        career: dfo_core::target::Career::default(),
        ..daedra_lord()
    };
    let mut low = low;
    low.live.stats = [0.0; 8];
    equip_armour(&mut low, &[piece(112.0, 0.0, 1.0)], false);
    assert_eq!(
        dfo_core::target::shield_block_chance(&low, true, left_hand_shield(Some(&low))),
        -10.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&low), 100.0, 0.0, Some(&edged()), false),
        dfo_core::target::intrinsic_damage(Some(&low), 100.0, Some(&edged()), false)
    );
    let mut high = daedra_lord();
    high.live.stats = [100.0; 8];
    equip_armour(&mut high, &[piece(112.0, 0.0, 1.0)], false);
    assert_eq!(
        dfo_core::target::shield_block_chance(&high, true, left_hand_shield(Some(&high))),
        120.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&high), 100.0, 0.0, Some(&edged()), false),
        dfo_core::target::shield_reduction(
            left_hand_shield(Some(&high)),
            100.0,
            Strike {
                natural: dfo_core::target::natural_damage_resistance(Some(&high)),
                ..PLAIN
            }
        )
    );
}

#[test]
fn a_shield_also_lowers_the_hit_chance_armor_values_on_its_covered_parts() {
    // ORACLE-DERIVED (armour 151): a tower shield (112) covers Head, LeftArm, Hands and Legs, taking 100 to 80 there and
    // leaving RightArm, Chest and Feet at 100.
    let mut t = daedra_lord();
    t.armor_values = vec![100.0; 7];
    equip_armour(&mut t, &[piece(112.0, 0.0, 1.0)], true);
    assert_eq!(
        t.armor_values,
        [80.0, 100.0, 80.0, 100.0, 80.0, 80.0, 100.0]
    );
}

#[test]
fn an_arrow_uses_the_same_target_defence_path_as_a_melee_blow() {
    // ORACLE-DERIVED (armour 152): a geared foe cuts an arrow's blow exactly as it cuts a blade's (the target-defence
    // path reads the armour, not the incoming kind), and the analysed per-swing figure is strictly lower on the geared
    // foe than on the gearless one. A short bow pulls x1, so the direction alone is not confounding it.
    let arrow_item = weapon(129.0, 9.0, 1.0);
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 60.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(33, 120.0)
        .skill(34, 20.0)
        .sim(Some(arrow_item.clone()));
    let gearless = target_value(7.0, false, "Darkness", "humanoid", [-50.0; 7], &[], -1.0);
    let geared = target_value(
        7.0, false, "Darkness", "humanoid", [30.0; 7], ALL_SLOTS, -1.0,
    );
    let w = weapon_of(&arrow_item, false);
    let a = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", gearless),
            ("core", s("overhaul")),
            ("weapon", w.clone()),
            ("swing", s("StrikeDown")),
        ]),
        &book(),
    );
    let b = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", geared),
            ("core", s("overhaul")),
            ("weapon", w),
            ("swing", s("StrikeDown")),
        ]),
        &book(),
    );
    assert!(
        a.weapon.get("ranged").truthy(),
        "an archery weapon is ranged"
    );
    assert!(
        b.per_swing < a.per_swing,
        "the arrow is reduced by the worn armour: {} vs {}",
        b.per_swing,
        a.per_swing
    );
    // The per-part path agrees: an arrow and a blade take the same value on every part of the geared foe.
    let shaped = dfo_core::blow_outcomes::defence_target(&target_value(
        7.0, false, "Darkness", "humanoid", [30.0; 7], ALL_SLOTS, -1.0,
    ));
    let arrow = Weapon {
        skill_id: Some(33.0),
        ..Default::default()
    };
    let blade = edged();
    for part in 0..7 {
        assert_eq!(
            dfo_core::target::target_part_damage(
                Some(&shaped),
                100.0,
                f64::from(part),
                Some(&arrow),
                false
            ),
            dfo_core::target::target_part_damage(
                Some(&shaped),
                100.0,
                f64::from(part),
                Some(&blade),
                false
            ),
            "part {part}"
        );
    }
}

#[test]
fn a_pair_of_stats_moves_the_chance_and_the_block_stays_an_expected_value() {
    // ORACLE-DERIVED (armour 153): a str70/int50/will80/agi90/end60/per50/speed80/luck100 foe's tower chance is
    // 92 strong / 26 weak; the weak-spot expectation (p x blocked + (1-p) x under) is 81.5 (blocked 63, under 88).
    let mut t = daedra_lord();
    t.live.stats = [70.0, 50.0, 80.0, 90.0, 60.0, 50.0, 80.0, 100.0];
    equip_armour(&mut t, &[piece(112.0, 0.0, 1.0)], false);
    let shield = left_hand_shield(Some(&t));
    assert_eq!(
        dfo_core::target::shield_block_chance(&t, true, shield),
        92.0
    );
    assert_eq!(
        dfo_core::target::shield_block_chance(&t, false, shield),
        26.0
    );
    let nat = dfo_core::target::natural_damage_resistance(Some(&t));
    let edged_strike = Strike {
        natural: nat,
        ..PLAIN
    };
    let blocked = dfo_core::target::shield_reduction(shield, 100.0, edged_strike);
    let under = 88.0;
    let p = 26.0 / 100.0;
    assert_eq!(
        blocked, 63.0,
        "the tower's own row after the natural resistance"
    );
    assert!(
        near_eps(p * blocked + (1.0 - p) * under, 81.5, 1e-9),
        "blocked {blocked} under {under}"
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&edged()), false),
        81.5
    );
}

// ── boss armour and integration (armour.test.js 154-161) ────────────────────
//
// The targets are the JavaScript's own `gateTarget(45)` / `enemyTarget(mobile, { level })` after `equipArmour`, rebuilt
// field for field from the JS print at `node /tmp/opencode/forge/dump.mjs` (armorValues included, which a hand-built
// `Target` would have to repeat).

/// The blown-up target Value the blow path reads: the seven worn slots and the minted armorValues.
fn target_value(
    mobile: f64,
    is_class: bool,
    affinity: &str,
    group: &str,
    armor_values: [f64; 7],
    slots: &[(f64, f64, f64)],
    min_metal: f64,
) -> Value {
    let mut slot_obj = Value::Obj(vec![]);
    for (slot, tpl, mat) in slots {
        slot_obj.set(
            &format!("{}", *slot as i64),
            obj([
                ("group", s("Armor")),
                ("templateIndex", n(*tpl)),
                ("material", n(*mat)),
                ("maxCondition", n(32768.0)),
                ("currentCondition", n(32768.0)),
            ]),
        );
    }
    obj([
        ("isPlayer", b(false)),
        ("isClass", b(is_class)),
        ("level", n(45.0)),
        (
            "combatLevel",
            n(if mobile == 31.0 && !is_class {
                21.0
            } else {
                45.0
            }),
        ),
        ("mobileType", n(mobile)),
        ("careerIndex", n(mobile)),
        ("group", s(group)),
        ("affinity", s(affinity)),
        (
            "armorValues",
            arr(armor_values.iter().map(|v| n(*v)).collect()),
        ),
        ("minMetalToHit", n(min_metal)),
        ("spareGear", b(false)),
        ("health", n(100.0)),
        ("maxHealth", n(100.0)),
        (
            "stats",
            obj([
                ("strength", n(50.0)),
                ("intelligence", n(50.0)),
                ("willpower", n(50.0)),
                ("agility", n(50.0)),
                ("endurance", n(50.0)),
                ("personality", n(50.0)),
                ("speed", n(50.0)),
                ("luck", n(50.0)),
            ]),
        ),
        (
            "skills",
            Value::Obj(
                (0..35)
                    .map(|i| (format!("{i}"), n(100.0)))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("activeEffects", arr(vec![])),
        ("career", Value::Null),
        ("equip", obj([("slots", slot_obj)])),
    ])
}

const ALL_SLOTS: &[(f64, f64, f64)] = &[
    (12.0, 107.0, 521.0),
    (13.0, 106.0, 521.0),
    (15.0, 105.0, 521.0),
    (18.0, 102.0, 521.0),
    (20.0, 103.0, 521.0),
    (23.0, 104.0, 521.0),
    (26.0, 108.0, 521.0),
];

/// `enemyTarget(31, { level: 45 })` with all seven parts daedric: the fixed -50 hit-chance armour, the worn pieces.
fn e31_geared() -> Value {
    target_value(31.0, false, "Daedra", "daedra", [-50.0; 7], ALL_SLOTS, 5.0)
}

/// `gateTarget(45)` after `equipArmour([cuirass])`: the fixed 60 stays, one chest piece is worn.
fn g45_cuirass() -> Value {
    let mut t = breached();
    let mut slots = Value::Obj(vec![]);
    slots.set(
        "18",
        obj([
            ("group", s("Armor")),
            ("templateIndex", n(102.0)),
            ("material", n(521.0)),
            ("maxCondition", n(32768.0)),
            ("currentCondition", n(32768.0)),
        ]),
    );
    t.set("equip", obj([("slots", slots)]));
    t
}

/// `gateTarget(45)` after `equipArmour(ALL_PARTS)`: the fixed 60 stays, the pieces are worn, and the allowance the
/// real gate carries is kept.
fn g45_geared() -> Value {
    let mut t = breached();
    let mut slots = Value::Obj(vec![]);
    for (slot, tpl, mat) in ALL_SLOTS {
        slots.set(
            &format!("{}", *slot as i64),
            obj([
                ("group", s("Armor")),
                ("templateIndex", n(*tpl)),
                ("material", n(*mat)),
                ("maxCondition", n(32768.0)),
                ("currentCondition", n(32768.0)),
            ]),
        );
    }
    t.set("equip", obj([("slots", slots)]));
    t
}

/// `enemyTarget(7, { level: 45 })` with a daedric cuirass on the chest (its row armour 25, the chest -5).
fn e7_chest() -> Value {
    target_value(
        7.0,
        false,
        "Darkness",
        "humanoid",
        [25.0, 25.0, 25.0, -5.0, 25.0, 25.0, 25.0],
        &[(18.0, 102.0, 521.0)],
        -1.0,
    )
}

fn breached() -> Value {
    let mut t = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    t.set("bossTraits", arr(vec![]));
    t
}

fn fixed_weapon() -> Value {
    let item = obj([
        ("group", s("Weapons")),
        ("templateIndex", n(121.0)),
        ("material", n(9.0)),
        ("minDamage", n(100.0)),
        ("maxDamage", n(100.0)),
        ("maxCondition", n(100.0)),
        ("currentCondition", n(100.0)),
    ]);
    let mut w = weapon_of(&item, false);
    w.set("min", n(100.0));
    w.set("max", n(100.0));
    w
}

fn integration_character() -> Value {
    Desc::new()
        .level(45.0)
        .stat("strength", 60.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .stat("endurance", 50.0)
        .stat("willpower", 50.0)
        .skills(0.0)
        .skill(29, 100.0)
        .skill(34, 0.0)
        .sim(None)
}

#[test]
fn the_boss_gate_keeps_its_fixed_sixty_and_a_gearless_hide() {
    // ORACLE-DERIVED (armour 154): the gate's first armorValue is 60, it wears nothing, has no shield, and a 100-point
    // edged blow on the chest is the Daedra Lord's 95 hide.
    let gate = breached();
    assert_eq!(f(gate.get("armorValues").at(0)), 60.0);
    let shaped = dfo_core::blow_outcomes::defence_target(&gate);
    assert!(!dfo_core::target::has_worn_equipment(Some(&shaped)));
    assert_eq!(dfo_core::target::left_hand_shield(Some(&shaped)), None);
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&shaped), 100.0, 3.0, Some(&edged()), false),
        95.0,
        "Daedra Lord hide"
    );
}

#[test]
fn boss_armour_and_worn_gear_are_separate() {
    // ORACLE-DERIVED (armour 155): the geared gate's armorValues stay at 60; the chest becomes 34 and other parts keep
    // the 95 hide.
    let geared = g45_cuirass();
    let shaped = dfo_core::blow_outcomes::defence_target(&geared);
    assert_eq!(
        f(geared.get("armorValues").at(0)),
        60.0,
        "the fixed armour is untouched"
    );
    assert!(dfo_core::target::has_worn_equipment(Some(&shaped)));
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&shaped), 100.0, 3.0, Some(&edged()), false),
        34.0,
        "the chest piece replaces the hide"
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&shaped), 100.0, 0.0, Some(&edged()), false),
        95.0,
        "other parts keep it"
    );
}

#[test]
fn armour_resolves_before_the_boss_traits_and_the_per_hit_cap() {
    // ORACLE-DERIVED (armour 156): an all-part daedric foe with stoneskin and a 20-point cap gives perSwing 23.04 and
    // cappedPerSwing 12.8 - armour (targetPartDamage), then the trait (resistBlow), then the cap, in that order.
    let mut target = e31_geared();
    target.set("bossTraits", arr(vec![s("stoneskin")]));
    target.set("hitCap", n(20.0));
    let ch = integration_character();
    let r = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", target),
            ("core", s("overhaul")),
            ("weapon", fixed_weapon()),
            ("swing", s("StrikeLeft")),
        ]),
        &book(),
    );
    assert!(
        near_eps(r.per_swing, 23.04, 1e-9),
        "perSwing {}",
        r.per_swing
    );
    assert!(
        near_eps(r.capped_per_swing, 12.8, 1e-9),
        "capped {}",
        r.capped_per_swing
    );
    assert!(r.capped_per_swing < r.per_swing);
    assert_eq!(r.cap_source, s("hit cap"));
}

#[test]
fn armour_plus_the_breach_allowance_lowers_the_blow_and_lengthens_the_kill() {
    // ORACLE-DERIVED (armour 157): an all-part daedric gate cuts the capped blow 98.77833333333335 -> 35.24333333333333
    // and the allowance-bound kill 125.13149589732825 -> 343.5987797180737 s.
    let ch = integration_character();
    let w = fixed_weapon();
    let bare = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", breached()),
            ("health", n(12000.0)),
            ("weapon", w.clone()),
        ]),
        &book(),
    );
    let geared = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", g45_geared()),
            ("health", n(12000.0)),
            ("weapon", w),
        ]),
        &book(),
    );
    assert!(
        geared.allowance.is_some(),
        "the relay allowance is still produced"
    );
    assert!(
        near_eps(bare.capped_per_swing, 98.77833333333335, 1e-9),
        "bare {}",
        bare.capped_per_swing
    );
    assert!(
        near_eps(geared.capped_per_swing, 35.24333333333333, 1e-9),
        "geared {}",
        geared.capped_per_swing
    );
    assert!(near_eps(bare.ttk.expect("ttk"), 125.13149589732825, 1e-9));
    assert!(near_eps(geared.ttk.expect("ttk"), 343.5987797180737, 1e-9));
}

#[test]
fn single_and_dual_wield_both_resolve_the_target_armour_once() {
    // ORACLE-DERIVED (armour 158): a worn all-part foe reads wornArmour true on both hands; the pair's dps
    // (4.535988054755793) beats the single's (4.21936640654032) but stays under twice it.
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 60.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 120.0)
        .skill(34, 40.0)
        .sim(Some(weapon(121.0, 9.0, 1.0)));
    let t = e31_geared();
    let single = dfo_core::analyze::analyze(
        &ch,
        &obj([("target", t.clone()), ("core", s("overhaul"))]),
        &book(),
    );
    let mut dual_ch = ch.clone();
    let mut off = dual_ch.get("weapon").clone();
    off.set("equipSlot", n(21.0));
    dual_ch.set("offWeapon", off);
    let dual = dfo_core::analyze::analyze(
        &dual_ch,
        &obj([("target", t), ("core", s("overhaul")), ("dual", b(true))]),
        &book(),
    );
    assert!(single.target_defense.worn_armour);
    match &dual.hands {
        dfo_core::analyze::Hands::Dual { off_hand, .. } => {
            assert!(off_hand.target_defense.worn_armour)
        }
        _ => panic!("a dual card"),
    }
    assert!(
        near_eps(single.dps, 4.21936640654032, 1e-9),
        "single {}",
        single.dps
    );
    assert!(
        near_eps(dual.dps, 4.535988054755793, 1e-9),
        "dual {}",
        dual.dps
    );
    assert!(dual.dps > single.dps);
    assert!(
        dual.dps < single.dps * 2.0,
        "the off hand is a share, not a second full blow"
    );
}

#[test]
fn a_gearless_reference_foe_and_the_gate_are_untouched() {
    // ORACLE-DERIVED (armour 159): a tough reference foe and the gearless gate read wornArmour false; the gate's
    // hideAt100 is 95, and a gearless part's damage is the plain intrinsic figure.
    let ch = integration_character();
    let tough = reference_foe(45.0, "tough");
    let r = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", tough.clone()),
            ("core", s("overhaul")),
            ("weapon", fixed_weapon()),
        ]),
        &book(),
    );
    assert!(!r.target_defense.worn_armour);
    let gate = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", breached()),
            ("core", s("overhaul")),
            ("weapon", fixed_weapon()),
        ]),
        &book(),
    );
    assert!(!gate.target_defense.worn_armour);
    assert_eq!(gate.target_defense.hide_at_100, 95.0);
    let shaped = dfo_core::blow_outcomes::defence_target(&tough);
    let d = f(r.damage.get("plainRolls").at(0));
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&shaped), d, 3.0, Some(&edged()), false),
        dfo_core::target::intrinsic_damage(Some(&shaped), d, Some(&edged()), false)
    );
}

#[test]
fn hit_chance_and_worn_armour_share_the_same_body_part_roll() {
    // ORACLE-DERIVED (armour 160): a foe whose row armour is 25 (chest -5 under a daedric cuirass) gives a joint
    // perSwing of 3.608; the product of two separate averages (3.496) is 0.112 away, so the correlation is real.
    let t = e7_chest();
    let w = fixed_weapon();
    let ch = Desc::new()
        .level(1.0)
        .stat("strength", 50.0)
        .stat("agility", 50.0)
        .stat("speed", 50.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 10.0)
        .skill(34, 0.0)
        .sim(None);
    let r = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", t.clone()),
            ("core", s("overhaul")),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
        ]),
        &book(),
    );
    let shaped = dfo_core::blow_outcomes::defence_target(&t);
    let weights = dfo_core::target::body_part_weights(dfo_core::target::Core::Overhaul);
    let c = f(r.hit.get("crit").get("chance"));
    let mean = |xs: &[f64]| xs.iter().sum::<f64>() / xs.len() as f64;
    let plains = r.damage.get("plainRolls").items();
    let crits = r.damage.get("critRolls").items();
    let mut joint = 0.0;
    let (mut all_plain, mut all_crit) = (0.0, 0.0);
    for (part, weight) in weights.iter().enumerate() {
        let pd: Vec<f64> = plains
            .iter()
            .map(|d| {
                dfo_core::target::target_part_damage(
                    Some(&shaped),
                    f(d),
                    part as f64,
                    Some(&weapon_struct(&w)),
                    false,
                )
            })
            .collect();
        let cd: Vec<f64> = crits
            .iter()
            .map(|d| {
                dfo_core::target::target_part_damage(
                    Some(&shaped),
                    f(d),
                    part as f64,
                    Some(&weapon_struct(&w)),
                    false,
                )
            })
            .collect();
        let p_plain = f(r.hit.get("byPart").get("plain").at(part));
        let p_crit = f(r.hit.get("byPart").get("crit").at(part));
        joint += weight * ((1.0 - c) * p_plain * mean(&pd) + c * p_crit * mean(&cd));
        all_plain += weight * mean(&pd);
        all_crit += weight * mean(&cd);
    }
    assert!(
        near_eps(r.per_swing, joint, 1e-9),
        "perSwing {} vs joint {}",
        r.per_swing,
        joint
    );
    let product =
        (1.0 - c) * f(r.hit.get("hitPlain")) * all_plain + c * f(r.hit.get("hitCrit")) * all_crit;
    assert!(
        (r.per_swing - product).abs() > 1e-3,
        "the separate averages would be a different number"
    );
}

fn weapon_struct(item: &Value) -> dfo_core::target::Weapon {
    let w = weapon_of(item, false);
    dfo_core::target::Weapon {
        skill_id: w.get("skillId").num_or(29.0).into(),
        material: Some(w.get("material").num_or(9.0)),
        ..Default::default()
    }
}

#[test]
fn the_body_part_expectation_keeps_the_table_not_an_average_piece() {
    // ORACLE-DERIVED (golden pcaao 134): the struck-part table is exactly [0,1,1,1,2,2,2,3,3,3,3,4,4,4,5,5,5,5,6,6]; the
    // overhaul weights are seven, sum to 1, Chest is 4/20 and Head 1/20; a hit chance lands strictly inside (0, 1).
    // (armour 161): a chest-only daedric piece gives the chest 34 and the head 95.
    assert_eq!(
        dfo_core::generated::data::PCAAO_BODY_PARTS,
        &[
            0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 3.0, 4.0, 4.0, 4.0, 5.0, 5.0, 5.0,
            5.0, 6.0, 6.0
        ]
    );
    let weights = dfo_core::target::body_part_weights(dfo_core::target::Core::Overhaul);
    assert_eq!(weights.len(), 7);
    assert!(near_eps(
        weights.iter().sum::<f64>(),
        1.0000000000000002,
        1e-12
    ));
    assert_eq!(weights[3], 0.2, "Chest is four of the twenty entries");
    assert_eq!(weights[0], 0.05, "Head is one");
    let mut t = daedra_lord();
    equip_armour(&mut t, &[piece(102.0, 521.0, 1.0)], false);
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 3.0, Some(&edged()), false),
        34.0
    );
    assert_eq!(
        dfo_core::target::target_part_damage(Some(&t), 100.0, 0.0, Some(&edged()), false),
        95.0
    );
}
