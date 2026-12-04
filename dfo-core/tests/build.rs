//! The Build layer's public contract: a build mirrors the theory character byte for byte, every issue
//! code has a case, boundary values never panic, and no call mutates its input.
//!
//! This is a LOCAL INVARIANT test set: it prices with the same `analyze` the CLI uses, so a drift in the
//! build path or the model shows here. The golden vectors are the model's own (`tests/theory.rs`).

use dfo_core::analyze::analyze;
use dfo_core::build::{
    canonical, errors, to_character, to_scenario, validate, AffixKind, Build, CareerRecord,
    CharacterSpec, FieldPath, FirmamentSpec, Gear, Gender, IssueCode, ItemSpec, Line, Origin,
    RaceId, Rarity, Severity, Sky, Slot,
};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::{Hands, RefFoe, ScenarioSpec, TargetSpec};
use dfo_core::spells::Spellbook;
use dfo_core::target::MAX_ENEMY_TYPE_BONUS;
use dfo_core::value::Value::{self, Num, Obj};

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
        name: "Level 45 theory long blade".to_owned(),
        notes: String::new(),
        character: CharacterSpec::theory(),
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![],
    }
}

/// A build mirroring `theory_character`, priced through the build path, equals the theory builder's card
/// byte for byte.
#[test]
fn a_build_mirroring_the_theory_character_prices_the_same_card() {
    let book = Spellbook::default();
    let build = theory_build();
    let ch = to_character(&build).expect("the theory build prices");
    let theory = dfo_core::theory::theory_character(&Obj(vec![("blade".to_owned(), Num(123.0))]))
        .expect("the theory character");
    let scenario = to_scenario(&build, &ch).expect("the theory scenario");
    let build_card = analyze(&ch, &scenario, &book).to_value();
    let theory_card = analyze(&theory, &scenario, &book).to_value();
    assert_eq!(
        dfo_core::value::write(&build_card),
        dfo_core::value::write(&theory_card),
        "the build path and the theory builder must price the same card"
    );
}

#[test]
fn every_issue_code_has_a_case() {
    let mut build = theory_build();
    let base: std::collections::BTreeSet<String> = validate(&build)
        .iter()
        .map(|i| format!("{:?}", i.code))
        .collect();
    for want in ["SkyUnknown", "RenownUnknown", "Unmodelled14631"] {
        assert!(base.contains(want), "missing {want}: {base:?}");
    }
    // A build with no career warns `CareerUnknown`.
    let mut no_career = build.clone();
    no_career.character.career = None;
    assert!(errors(&no_career).is_empty());
    assert!(validate(&no_career)
        .iter()
        .any(|i| i.code == IssueCode::CareerUnknown));
    build.name = "x".repeat(65);
    build.character.level = -1.0;
    build.character.race = RaceId(99);
    build.character.stats[1] = MAX_ENEMY_TYPE_BONUS + 1.0;
    build.character.mastered = vec![34, 34, 35];
    build.character.martial_path = Some("nope".to_owned());
    build.firmament.preset = "nope".to_owned();
    build.scenario.health_share = 2.0;
    let mut bad = ItemSpec::minted(118, 0, Rarity::Rare, vec![]);
    bad.sockets = vec![Some("nope".to_owned()); 9];
    bad.enchantments = (0..11)
        .map(|i| dfo_core::build::Enchantment { kind: i, param: 0 })
        .collect();
    bad.enchantments[0].kind = 99;
    bad.imprints = vec!["nope".to_owned()];
    build.gear.slots.insert(Slot(18), bad);
    let mut illegal = ItemSpec::minted(
        107,
        0,
        Rarity::Rare,
        vec![Line {
            kind: AffixKind::Armor,
            param: None,
            value: 999.0,
        }],
    );
    illegal.origin = Origin::Minted;
    build.gear.slots.insert(Slot(12), illegal);
    // A Minted Common with a line is refused; an Imported one warns.
    let mut common = ItemSpec::minted(
        118,
        0,
        Rarity::Common,
        vec![Line {
            kind: AffixKind::Damage,
            param: None,
            value: 5.0,
        }],
    );
    common.origin = Origin::Minted;
    build.gear.slots.insert(Slot(23), common);
    // Condition and career paths, a slot past the table, and imported over-counts.
    let mut with_condition = ItemSpec::minted(118, 0, Rarity::Rare, vec![]);
    with_condition.condition = Some((5.0, 1.0));
    build.gear.slots.insert(Slot(26), with_condition);
    build.gear.slots.insert(
        Slot(200),
        ItemSpec {
            origin: Origin::Imported,
            rarity: Rarity::Rare,
            lines: std::iter::repeat_n(
                Line {
                    kind: AffixKind::Damage,
                    param: None,
                    value: 1.0,
                },
                9,
            )
            .collect(),
            imprints: std::iter::repeat_n("nope".to_owned(), 9).collect(),
            ..ItemSpec::minted(118, 0, Rarity::Common, vec![])
        },
    );
    let mut career = std::collections::BTreeMap::new();
    career.insert(dfo_core::build::CareerField::AttackModifierFlags, -1.0);
    build.character.career = Some(dfo_core::build::CareerRecord {
        name: "custom".to_owned(),
        fields: career,
    });
    build.character.mastered = (0..36).map(|i| i as u8).collect();
    build.character.mastered.push(34); // a duplicate, so `DuplicateSkill` has its case
    build.character.reflexes = -1.0;
    build.character.renown = Some(-1.0);
    build.character.vitals.health = dfo_core::sidebar::Fact::Known(-1.0);
    build.scenario.health = 1e12;
    build.scenario.stacks = 6.0;
    build.scenario.potency_pct = 1e5;
    build.scenario.pierce = 1e5;
    build.scenario.target = TargetSpec::Gate {
        level: Some(99.0),
        players: 1e6,
        blow_x: 1e5,
        health: Some(1e12),
        traits: vec![],
    };
    build.scenario.hands = Hands::Dual;
    build.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(118, 0, Rarity::Rare, vec![]),
    );
    let codes: std::collections::BTreeSet<String> = validate(&build)
        .iter()
        .map(|i| format!("{:?}", i.code))
        .collect();
    for want in [
        "NameTooLong",
        "Negative",
        "UnknownRace",
        "StatAboveCap",
        "DuplicateSkill",
        "UnknownSkill",
        "UnknownPath",
        "SkyUnknown",
        "UnknownBuild",
        "RatioOutOfRange",
        "WrongSlotGroup",
        "TooManySockets",
        "UnknownGem",
        "TooManyEnchantments",
        "UnknownEnchantment",
        "UnknownImprint",
        "Gear",
        "HandLawConflict",
        "CommonCarriesLines",
        "TooManyMastered",
        "TooManyLines",
        "TooManyImprints",
        "AboveLimit",
        "LevelOutOfRange",
    ] {
        assert!(codes.contains(want), "missing {want}: {codes:?}");
    }
    // `players < 1` is its own arm (not the upper bound above).
    let mut few = theory_build();
    few.scenario.target = TargetSpec::Gate {
        level: None,
        players: 0.5,
        blow_x: 1.0,
        health: None,
        traits: vec![],
    };
    assert!(validate(&few)
        .iter()
        .any(|i| i.code == IssueCode::PlayersBelowOne));
    // The condition and career paths are their own variants, not Line/Scenario.
    let issues = validate(&build);
    let paths: Vec<&dfo_core::build::FieldPath> = issues.iter().map(|i| &i.path).collect();
    assert!(
        paths
            .iter()
            .any(|p| matches!(p, dfo_core::build::FieldPath::Condition(_))),
        "a bad condition is pathed Condition(slot): {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| matches!(p, dfo_core::build::FieldPath::Career(_))),
        "a bad career field is pathed Career(field): {paths:?}"
    );
    let mut tree = build.clone();
    tree.firmament.sky = Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec!["nope".to_owned()],
    });
    tree.firmament.budget = Some(Budget::new(0.0, 0.0));
    assert!(validate(&tree)
        .iter()
        .any(|i| i.code == IssueCode::TreeFault));
}

/// A Common piece with lines is an error when Minted and only a warning when Imported, and the mint refuses
/// neither a Minted Common with no lines nor an Imported one.
#[test]
fn common_pieces_refuse_lines_by_origin() {
    let line = Line {
        kind: AffixKind::Damage,
        param: None,
        value: 5.0,
    };
    let mut minted = theory_build();
    minted.gear.slots.insert(
        Slot(23),
        ItemSpec::minted(118, 0, Rarity::Common, vec![line.clone()]),
    );
    assert!(validate(&minted).iter().any(|i| {
        i.code == IssueCode::CommonCarriesLines
            && i.path == dfo_core::build::FieldPath::Line(Slot(23), 0)
    }));
    // The mint itself refuses the line: `common_item` is the single path.
    let item = ItemSpec::minted(118, 0, Rarity::Common, vec![line.clone()]);
    assert!(item.mint().is_err(), "a Minted Common line is refused");
    let mut imported = theory_build();
    imported.gear.slots.insert(
        Slot(23),
        ItemSpec {
            origin: Origin::Imported,
            ..ItemSpec::minted(118, 0, Rarity::Common, vec![line])
        },
    );
    let issue = validate(&imported)
        .into_iter()
        .find(|i| i.code == IssueCode::CommonCarriesLines)
        .expect("an imported common's line warns");
    assert_eq!(issue.severity, dfo_core::build::Severity::Warning);
}

/// Review finding 0: an Imported Common keeps its own lines through `mint` (`loose_item` lays them), so the
/// Minted-only `affixes: []` reset does not drop a game piece's affixes.
#[test]
fn an_imported_common_keeps_its_lines_through_mint() {
    let line = Line {
        kind: AffixKind::Damage,
        param: None,
        value: 5.0,
    };
    let mut imported = ItemSpec {
        origin: Origin::Imported,
        ..ItemSpec::minted(118, 0, Rarity::Common, vec![line])
    };
    imported.origin = Origin::Imported;
    let minted = imported.mint().expect("an Imported Common mints leniently");
    assert_eq!(
        minted.get("affixes").items().len(),
        1,
        "the imported line survives mint"
    );
    assert_eq!(
        minted.get("affixes").items()[0].get("value").to_number(),
        5.0
    );

    // A Minted Common, by contrast, has an empty affixes list (and refuses the line).
    let minted_common = ItemSpec::minted(118, 0, Rarity::Common, vec![]);
    let minted_value = minted_common.mint().expect("a plain Minted Common mints");
    assert!(minted_value.get("affixes").items().is_empty());
}

/// Review finding 9: `Hands::Main` with an off-hand piece is a hand-law conflict, and `Pair` reads the hand law,
/// not a template id.
/// Review finding 1: `Hands::Main` allows a shield (a non-weapon left-hand piece) and refuses an off-hand weapon.
#[test]
fn the_main_hand_layout_allows_a_shield_but_refuses_a_weapon() {
    let mut shield = theory_build();
    shield.scenario.hands = Hands::Main;
    shield.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(118, 9, Rarity::Common, vec![]),
    );
    shield.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(109, 0, Rarity::Common, vec![]),
    );
    assert!(
        !validate(&shield)
            .iter()
            .any(|i| i.code == IssueCode::HandLawConflict),
        "a sword and shield keep Hands::Main"
    );

    // An off-hand weapon in a main-hand build is refused.
    let mut weapon = theory_build();
    weapon.scenario.hands = Hands::Main;
    weapon.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(118, 9, Rarity::Common, vec![]),
    );
    assert!(
        validate(&weapon).iter().any(|i| {
            i.code == IssueCode::HandLawConflict
                && i.path == dfo_core::build::FieldPath::Slot(Slot::left_hand())
        }),
        "an off-hand weapon is refused under Hands::Main"
    );
}

#[test]
fn the_main_hand_layout_refuses_an_off_hand_piece() {
    let mut build = theory_build();
    build.scenario.hands = Hands::Main;
    build.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(118, 9, Rarity::Common, vec![]),
    );
    assert!(
        validate(&build).iter().any(|i| {
            i.code == IssueCode::HandLawConflict
                && i.path == dfo_core::build::FieldPath::Slot(Slot::left_hand())
        }),
        "a main-hand layout with an off-hand piece is refused"
    );

    // A shield in the off hand is fine for Dual beside a one-handed blade: the hand law lets it be held left.
    let mut dual = theory_build();
    dual.scenario.hands = Hands::Dual;
    dual.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(118, 9, Rarity::Common, vec![]),
    );
    dual.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(109, 0, Rarity::Common, vec![]),
    );
    assert!(dual
        .gear
        .slots
        .get(&Slot::left_hand())
        .is_some_and(|it| it.mint().is_ok()));
    assert!(!validate(&dual)
        .iter()
        .any(|i| i.code == IssueCode::HandLawConflict));

    // A Pair needs a Pistolet in each hand; a long sword in the main hand is refused.
    let mut pair = theory_build();
    pair.scenario.hands = Hands::Pair;
    assert!(validate(&pair)
        .iter()
        .any(|i| i.code == IssueCode::HandLawConflict));
    pair.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(562, 0, Rarity::Common, vec![]),
    );
    pair.gear.slots.insert(
        Slot::left_hand(),
        ItemSpec::minted(562, 0, Rarity::Common, vec![]),
    );
    assert!(!validate(&pair)
        .iter()
        .any(|i| i.code == IssueCode::HandLawConflict));
}

/// A slot outside the 27-slot table is refused rather than silently accepted.
#[test]
fn a_slot_past_the_table_is_refused() {
    let mut build = theory_build();
    build
        .gear
        .slots
        .insert(Slot(200), ItemSpec::minted(118, 0, Rarity::Common, vec![]));
    assert!(validate(&build).iter().any(|i| {
        i.code == IssueCode::WrongSlotGroup && i.path == dfo_core::build::FieldPath::Slot(Slot(200))
    }));
}

#[test]
fn boundary_values_never_panic() {
    let mut build = theory_build();
    build.character.level = f64::INFINITY;
    build.character.stats = [f64::NEG_INFINITY; 8];
    build.character.skills = [1e308; 35];
    build.character.reflexes = -0.0;
    build.scenario.pierce = f64::NAN;
    let _ = validate(&build);
    let _ = errors(&build);
    let _ = canonical(&build);
    let _ = to_character(&build);
    let _ = to_scenario(&build, &Value::Null);
    // An empty build and a full 27-slot build are both answerable.
    let mut empty = theory_build();
    empty.character.skills = [0.0; 35];
    empty.character.mastered = vec![];
    empty.gear = Gear::empty();
    let _ = validate(&empty);
    let _ = to_character(&empty);
    let mut full = theory_build();
    for slot in 0..27u8 {
        full.gear
            .slots
            .insert(Slot(slot), ItemSpec::minted(118, 0, Rarity::Common, vec![]));
    }
    let _ = validate(&full);
    let _ = to_character(&full);
}

#[test]
fn the_inputs_are_unchanged_after_every_call() {
    let build = theory_build();
    let before = format!("{build:?}");
    let _ = validate(&build);
    let _ = errors(&build);
    let _ = canonical(&build);
    if let Ok(ch) = to_character(&build) {
        let _ = to_scenario(&build, &ch);
    }
    assert_eq!(format!("{build:?}"), before, "no call mutates its input");
}

#[test]
fn a_career_defaults_to_the_theory_record_and_a_gender_round_trips() {
    let build = theory_build();
    // The theory character carries the Longblade career explicitly; `None` means no career (a save without one).
    assert_eq!(build.character.career, Some(CareerRecord::theory()));
    assert_eq!(CareerRecord::theory().name, "Longblade");
    assert_eq!(build.character.gender, Gender::Male);
    // A scenario-only change does not alter the character the build prices.
    let ch = to_character(&build).unwrap();
    assert_eq!(
        ch.get("career").get("name"),
        &Value::Str("Longblade".into())
    );
    assert_eq!(ch.get("gender"), &Value::Str("male".into()));
    // A build with `None` prices with a null career, as a save without one imports.
    let mut no_career = build.clone();
    no_career.character.career = None;
    let ch = to_character(&no_career).unwrap();
    assert_eq!(ch.get("career"), &Value::Null);
}

#[test]
fn warnings_still_evaluate_and_a_hard_error_stops() {
    let build = theory_build();
    // The untouched theory build's warnings do not stop a price.
    assert!(errors(&build).is_empty());
    assert!(validate(&build)
        .iter()
        .any(|i| i.severity == Severity::Warning));
    let mut broken = build.clone();
    broken.character.race = RaceId(0);
    assert!(errors(&broken).iter().any(|i| i.path == FieldPath::Race));
}

#[test]
fn a_reference_foe_takes_the_level_of_its_spec() {
    let mut build = theory_build();
    build.scenario.target = TargetSpec::Reference {
        preset: RefFoe::Soft,
        level: Some(12.0),
    };
    let ch = to_character(&build).unwrap();
    let scenario = to_scenario(&build, &ch).unwrap();
    assert_eq!(scenario.get("target").get("level").to_number(), 12.0);
}
