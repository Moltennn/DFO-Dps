//! The build file's contract: a committed golden v1 file reads and writes byte-identically, `NewerVersion` and a
//! wrong format are refused, the 1 MiB cap is enforced, and a test-only v0 file migrates into v1.

use dfo_buildfile::{read_build, write_build, FileFault, BUILD_VERSION, FORMAT};
use dfo_core::build::{
    AffixKind, Build, CareerRecord, CharacterSpec, Enchantment, FirmamentSpec, Gear, ItemSpec,
    Line, Origin, Param, Rarity, Slot,
};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::{
    CoreRules, EncounterId, GameBuild, Hands, ScenarioSpec, Swing, TargetSpec, Trait,
};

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
        name: "Golden theory".to_owned(),
        notes: "kept in the file".to_owned(),
        character: CharacterSpec::theory(),
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![ItemSpec::minted(118, 9, Rarity::Common, vec![])],
    }
}

/// A build exercising every DTO field.
fn full_build() -> Build {
    let mut build = theory_build();
    build.name = "Everything".to_owned();
    build.character.martial_path = Some("blademaster".to_owned());
    build.character.renown = Some(42.0);
    build.character.career = Some(CareerRecord::theory());
    build.character.vitals.health = dfo_core::sidebar::Fact::Known(700.0);
    build.scenario = ScenarioSpec {
        target: TargetSpec::Boss {
            level: 45.0,
            health: 5000.0,
            armor: 20.0,
            traits: vec![Trait::Warded, Trait::Thorned],
            mobile: Some(31),
        },
        core: CoreRules::Classic,
        game_build: GameBuild::B14512,
        rri: false,
        traits: vec![Trait::Wrathful],
        health: 0.0,
        swing: Swing::StrikeDown,
        crit_damage: false,
        passive_on: false,
        stacks: 3.0,
        rhythm: true,
        unaware: true,
        first_blow: true,
        health_share: 0.75,
        attacker_health_share: 0.5,
        backstab_uptime: 0.25,
        hands: Hands::Dual,
        bow_spam: true,
        potency_pct: 12.0,
        pierce: 4.0,
    };
    let mut item = ItemSpec {
        template: 118,
        material: 9,
        rarity: Rarity::Rare,
        record: None,
        lines: vec![Line {
            kind: AffixKind::Skill,
            param: Some(Param::Id(29.0)),
            value: 15.0,
        }],
        sockets: vec![Some("ruby".to_owned()), None],
        enchantments: vec![Enchantment { kind: 2, param: 10 }],
        imprints: vec![],
        condition: Some((100.0, 100.0)),
        name: Some("Testblade".to_owned()),
        origin: Origin::Imported,
    };
    item.sockets[0] = Some("perfect-ruby".to_owned());
    build.gear.slots.insert(Slot::right_hand(), item);
    let mut off = ItemSpec::minted(113, 0, Rarity::Common, vec![]);
    off.condition = Some((50.0, 50.0));
    build.gear.slots.insert(Slot::left_hand(), off);
    build.firmament = FirmamentSpec {
        sky: dfo_core::build::Sky::Tree(Tree {
            start: Some("sp.start".to_owned()),
            keys: vec!["mg.bt".to_owned()],
        }),
        preset: "longblade".to_owned(),
        budget: Some(Budget::new(98.0, 20.0)),
    };
    build
}

#[test]
fn the_golden_v1_file_reads_and_writes_byte_identically() {
    let golden = include_str!("fixtures/golden-v1.forge.json");
    let build = read_build(golden).expect("the golden file reads");
    assert_eq!(
        write_build(&build),
        golden,
        "a read rewrites byte-identically"
    );
    // And a fresh write of the same build is the golden file too.
    assert_eq!(write_build(&read_build(golden).unwrap()), golden);
}

#[test]
fn the_full_build_round_trips() {
    let build = full_build();
    let text = write_build(&build);
    let back = read_build(&text).expect("the written file reads");
    let canonical = dfo_core::build::canonical(&build);
    assert_eq!(back.name, canonical.name);
    assert_eq!(back.notes, canonical.notes);
    assert_eq!(back.character, canonical.character);
    assert_eq!(back.gear, canonical.gear);
    assert_eq!(back.firmament, canonical.firmament);
    assert_eq!(back.scenario, canonical.scenario);
    assert_eq!(back.stash, canonical.stash);
    assert_eq!(write_build(&back), text, "a second write is identical");
}

#[test]
fn the_document_carries_the_format_and_version_and_a_trailing_newline() {
    let text = write_build(&theory_build());
    assert!(text.starts_with("{"));
    assert!(text.contains(&format!("\"format\": \"{FORMAT}\"")));
    assert!(text.contains(&format!("\"version\": {BUILD_VERSION}")));
    assert!(text.ends_with('\n'));
    // Pretty 2-space indent.
    assert!(text.contains("\n  \"format\""));
    // LF only: no carriage returns.
    assert!(!text.contains('\r'));
}

#[test]
fn a_newer_version_is_refused_by_number() {
    let text = write_build(&theory_build())
        .replace(&format!("\"version\": {BUILD_VERSION}"), "\"version\": 999");
    assert_eq!(
        read_build(&text),
        Err(FileFault::NewerVersion {
            found: 999,
            supported: BUILD_VERSION,
        })
    );
}

#[test]
fn a_wrong_format_is_refused() {
    let text = write_build(&theory_build()).replace(FORMAT, "some-other-format");
    assert_eq!(read_build(&text), Err(FileFault::WrongFormat));
}

#[test]
fn a_non_json_document_is_refused() {
    assert_eq!(read_build("not json"), Err(FileFault::NotJson));
}

#[test]
fn an_unknown_field_is_refused() {
    let mut text = write_build(&theory_build());
    // Insert one extra top-level document key.
    text = text.replacen('{', "{\"extra\": 1,", 1);
    assert!(matches!(
        read_build(&text),
        Err(FileFault::NotJson | FileFault::Schema(_, _))
    ));
}

#[test]
fn an_oversize_file_is_refused() {
    let big = "x".repeat(dfo_buildfile::MAX_FILE + 1);
    assert_eq!(read_build(&big), Err(FileFault::TooLarge));
}

#[test]
fn a_v0_file_migrates_into_v1() {
    // The v0 shape: the same document, version 0, with `legacyNote` where v1 holds `notes`.
    let mut value: serde_json::Value = serde_json::from_str(&write_build(&theory_build())).unwrap();
    value["version"] = serde_json::json!(0);
    let notes = value["build"]["notes"].take();
    value["build"].as_object_mut().unwrap().remove("notes");
    value["build"]["legacyNote"] = notes;
    let text = serde_json::to_string_pretty(&value).unwrap();
    // The version-0 file is refused by the public reader (v0 is not a released version)...
    assert_eq!(read_build(&text), Err(FileFault::UnsupportedVersion(0)));
    // ...but the kept migration chain steps it into v1, and that reads.
    let migrated = dfo_buildfile::migrate_v0_for_test(&text).expect("the v0 step runs");
    let back = read_build(&migrated).expect("the migrated file reads");
    assert_eq!(back.name, theory_build().name);
    assert_eq!(back.notes, "kept in the file");
}

#[test]
fn an_invalid_build_is_refused() {
    let mut build = theory_build();
    build.character.level = 0.0;
    let text = write_build(&build);
    assert!(matches!(read_build(&text), Err(FileFault::Invalid(_))));
}

/// Every target kind survives the file.
#[test]
fn every_target_round_trips() {
    let variants = [
        TargetSpec::Reference {
            preset: dfo_core::scenario::RefFoe::Human,
            level: Some(30.0),
        },
        TargetSpec::Boss {
            level: 45.0,
            health: 4000.0,
            armor: 12.0,
            traits: vec![Trait::Curbing],
            mobile: Some(31),
        },
        TargetSpec::Gate {
            level: None,
            players: 3.0,
            blow_x: 2.0,
            health: Some(8000.0),
            traits: vec![Trait::Spellproof],
        },
        TargetSpec::Encounter {
            id: EncounterId::Abyss,
            level: Some(45.0),
            players: 4.0,
            traits: vec![Trait::Stoneskin],
        },
    ];
    for target in variants {
        let mut build = theory_build();
        build.scenario.target = target.clone();
        let back = read_build(&write_build(&build)).expect("a target round-trips");
        assert_eq!(back.scenario.target, target);
    }
}
