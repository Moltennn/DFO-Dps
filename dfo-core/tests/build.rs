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
use dfo_core::scenario::{CoreRules, GameBuild, Hands, RefFoe, ScenarioSpec, Swing, TargetSpec};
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
    for want in [
        "SkyUnknown",
        "CareerUnknown",
        "RenownUnknown",
        "Unmodelled14631",
    ] {
        assert!(base.contains(want), "missing {want}: {base:?}");
    }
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
            kind: AffixKind("armor"),
            param: None,
            value: 999.0,
        }],
    );
    illegal.origin = Origin::Minted;
    build.gear.slots.insert(Slot(12), illegal);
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
        "CareerUnknown",
        "RenownUnknown",
        "WrongSlotGroup",
        "TooManySockets",
        "UnknownGem",
        "TooManyEnchantments",
        "UnknownEnchantment",
        "UnknownImprint",
        "Gear",
        "HandLawConflict",
    ] {
        assert!(codes.contains(want), "missing {want}: {codes:?}");
    }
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
    assert_eq!(build.character.career, None);
    assert_eq!(CareerRecord::theory().name, "Longblade");
    assert_eq!(build.character.gender, Gender::Male);
    // A scenario-only change does not alter the character the build prices.
    let ch = to_character(&build).unwrap();
    assert_eq!(
        ch.get("career").get("name"),
        &Value::Str("Longblade".into())
    );
    assert_eq!(ch.get("gender"), &Value::Str("male".into()));
    let _ = (
        RefFoe::Tough,
        CoreRules::Overhaul,
        GameBuild::B14631,
        Swing::Random,
    );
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
