//! Every numeric field `validate` reads must refuse NaN and ±infinity. This red-first sweep enumerates the
//! fields by mutating each in turn and requiring a `NonFinite` error.

use dfo_core::build::{
    validate, AffixKind, Build, CareerRecord, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Line,
    Param, Rarity, Severity, Sky, Slot,
};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::{RefFoe, ScenarioSpec, TargetSpec};

fn theory_build() -> Build {
    let mut gear = Gear::empty();
    gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(123, 9, Rarity::Common, vec![])
        },
    );
    Build {
        name: "theory".to_owned(),
        notes: String::new(),
        character: CharacterSpec::theory(),
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![],
    }
}

/// Each case: a name, and how to set a chosen field to a given value.
type Case = (&'static str, Box<dyn Fn(&mut Build, f64)>);

fn cases() -> Vec<Case> {
    vec![
        ("level", Box::new(|b, v| b.character.level = v)),
        ("stat", Box::new(|b, v| b.character.stats[0] = v)),
        ("skill", Box::new(|b, v| b.character.skills[0] = v)),
        ("reflexes", Box::new(|b, v| b.character.reflexes = v)),
        ("renown", Box::new(|b, v| b.character.renown = Some(v))),
        (
            "career field",
            Box::new(|b, v| {
                let mut career = CareerRecord::theory();
                career
                    .fields
                    .insert(dfo_core::build::CareerField::AttackModifierFlags, v);
                b.character.career = Some(career);
            }),
        ),
        (
            "vitals.max_health",
            Box::new(|b, v| b.character.vitals.max_health = dfo_core::sidebar::Fact::Known(v)),
        ),
        (
            "vitals.max_magicka",
            Box::new(|b, v| b.character.vitals.max_magicka = dfo_core::sidebar::Fact::Known(v)),
        ),
        (
            "vitals.health",
            Box::new(|b, v| b.character.vitals.health = dfo_core::sidebar::Fact::Known(v)),
        ),
        (
            "vitals.magicka",
            Box::new(|b, v| b.character.vitals.magicka = dfo_core::sidebar::Fact::Known(v)),
        ),
        (
            "vitals.spell_point_bitfield",
            Box::new(|b, v| {
                b.character.vitals.spell_point_bitfield = dfo_core::sidebar::Fact::Known(v)
            }),
        ),
        (
            "vitals.hit_points_per_level",
            Box::new(|b, v| {
                b.character.vitals.hit_points_per_level = dfo_core::sidebar::Fact::Known(v)
            }),
        ),
        (
            "gear line value",
            Box::new(|b, v| {
                b.gear.slots.insert(
                    Slot::right_hand(),
                    ItemSpec::minted(
                        118,
                        9,
                        Rarity::Rare,
                        vec![Line {
                            kind: AffixKind::Damage,
                            param: None,
                            value: v,
                        }],
                    ),
                );
            }),
        ),
        (
            "gear line param id",
            Box::new(|b, v| {
                b.gear.slots.insert(
                    Slot::right_hand(),
                    ItemSpec::minted(
                        118,
                        9,
                        Rarity::Rare,
                        vec![Line {
                            kind: AffixKind::Skill,
                            param: Some(Param::Id(v)),
                            value: 1.0,
                        }],
                    ),
                );
            }),
        ),
        (
            "gear condition",
            Box::new(|b, v| {
                b.gear.slots.insert(
                    Slot::right_hand(),
                    ItemSpec {
                        condition: Some((v, 100.0)),
                        ..ItemSpec::minted(118, 9, Rarity::Common, vec![])
                    },
                );
            }),
        ),
        (
            "firmament budget",
            Box::new(|b, v| {
                b.firmament.budget = Some(Budget::new(v, 0.0));
                b.firmament.sky = Sky::Tree(Tree {
                    start: Some("sp.start".to_owned()),
                    keys: vec![],
                });
            }),
        ),
        ("scenario.health", Box::new(|b, v| b.scenario.health = v)),
        ("scenario.stacks", Box::new(|b, v| b.scenario.stacks = v)),
        (
            "scenario.health_share",
            Box::new(|b, v| b.scenario.health_share = v),
        ),
        (
            "scenario.attacker_health_share",
            Box::new(|b, v| b.scenario.attacker_health_share = v),
        ),
        (
            "scenario.backstab_uptime",
            Box::new(|b, v| b.scenario.backstab_uptime = v),
        ),
        (
            "scenario.potency_pct",
            Box::new(|b, v| b.scenario.potency_pct = v),
        ),
        ("scenario.pierce", Box::new(|b, v| b.scenario.pierce = v)),
        (
            "target boss level",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Boss {
                    level: v,
                    health: 1000.0,
                    armor: 0.0,
                    traits: vec![],
                    mobile: None,
                }
            }),
        ),
        (
            "target boss health",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Boss {
                    level: 45.0,
                    health: v,
                    armor: 0.0,
                    traits: vec![],
                    mobile: None,
                }
            }),
        ),
        (
            "target boss armor",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Boss {
                    level: 45.0,
                    health: 1000.0,
                    armor: v,
                    traits: vec![],
                    mobile: None,
                }
            }),
        ),
        (
            "target gate players",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Gate {
                    level: None,
                    players: v,
                    blow_x: 1.0,
                    health: None,
                    traits: vec![],
                }
            }),
        ),
        (
            "target gate blow_x",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Gate {
                    level: None,
                    players: 1.0,
                    blow_x: v,
                    health: None,
                    traits: vec![],
                }
            }),
        ),
        (
            "target gate health",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Gate {
                    level: None,
                    players: 1.0,
                    blow_x: 1.0,
                    health: Some(v),
                    traits: vec![],
                }
            }),
        ),
        (
            "target encounter players",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Encounter {
                    id: dfo_core::scenario::EncounterId::Breach,
                    level: None,
                    players: v,
                    traits: vec![],
                }
            }),
        ),
        (
            "target reference level",
            Box::new(|b, v| {
                b.scenario.target = TargetSpec::Reference {
                    preset: RefFoe::Tough,
                    level: Some(v),
                }
            }),
        ),
    ]
}

#[test]
fn every_numeric_field_refuses_non_finite() {
    let mut failures = Vec::new();
    for (name, set) in cases() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut build = theory_build();
            set(&mut build, bad);
            let errors = validate(&build)
                .into_iter()
                .filter(|i| i.severity == Severity::Error)
                .collect::<Vec<_>>();
            if !errors
                .iter()
                .any(|i| i.code == dfo_core::build::IssueCode::NonFinite)
            {
                failures.push(format!("{name} = {bad} was accepted: {errors:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
