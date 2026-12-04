//! The build file's contract: a committed golden v1 file reads and writes byte-identically, every unknown value
//! is refused by name, `NewerVersion` and a wrong format are refused, the 1 MiB cap is enforced, non-finite
//! numbers are refused on write, and a test-only v0 file migrates through the same loop as the reader.

use dfo_buildfile::{read_build, write_build, FileFault, BUILD_VERSION, FORMAT};
use dfo_core::build::{
    AffixKind, Build, CareerField, CareerRecord, CharacterSpec, Enchantment, FirmamentSpec, Gear,
    ItemSpec, Line, Origin, Param, Rarity, Slot,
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

fn write(build: &Build) -> String {
    write_build(build).expect("the build writes")
}

#[test]
fn the_golden_v1_file_reads_and_writes_byte_identically() {
    let golden = include_str!("fixtures/golden-v1.forge.json");
    let build = read_build(golden).expect("the golden file reads");
    assert_eq!(write(&build), golden, "a read rewrites byte-identically");
    assert_eq!(write(&read_build(golden).unwrap()), golden);
}

#[test]
fn a_full_build_round_trips() {
    let build = theory_build();
    let text = write(&build);
    let back = read_build(&text).expect("the written file reads");
    let canonical = dfo_core::build::canonical(&build);
    assert_eq!(back.character, canonical.character);
    assert_eq!(back.gear, canonical.gear);
    assert_eq!(back.firmament, canonical.firmament);
    assert_eq!(back.scenario, canonical.scenario);
    assert_eq!(write(&back), text, "a second write is identical");
}

#[test]
fn the_document_carries_the_format_version_and_trailing_newline() {
    let text = write(&theory_build());
    assert!(text.contains(&format!("\"format\": \"{FORMAT}\"")));
    assert!(text.contains(&format!("\"version\": {BUILD_VERSION}")));
    assert!(text.ends_with('\n'));
    assert!(text.contains("\n  \"format\""));
    assert!(!text.contains('\r'));
}

/// Review finding 7: extreme but finite floats round-trip exactly, through a field `validate` does not cap
/// (reflexes and pierce) so the test is about the wire, not the model's bounds.
#[test]
fn extreme_floats_round_trip() {
    let mut build = theory_build();
    build.character.reflexes = 1e21;
    build.scenario.pierce = 1e-300;
    let text = write(&build);
    let back = read_build(&text).expect("extreme floats read");
    assert_eq!(back.character.reflexes, 1e21);
    assert_eq!(back.scenario.pierce, 1e-300);

    // A value past 2^53 keeps its exact double through the integral-printing serializer.
    let mut build = theory_build();
    build.character.reflexes = 9_007_199_254_740_993.0;
    let back = read_build(&write(&build)).unwrap();
    assert_eq!(back.character.reflexes, 9_007_199_254_740_993.0);
}

/// Review finding 6: `write_build` refuses a non-finite number.
#[test]
fn a_non_finite_number_is_refused_on_write() {
    let mut build = theory_build();
    build.scenario.stacks = f64::NAN;
    match write_build(&build) {
        Err(FileFault::Schema(path, _)) => assert_eq!(path, "scenario.stacks"),
        other => panic!("a NaN must be refused: {other:?}"),
    }
    let mut build = theory_build();
    build.character.reflexes = f64::INFINITY;
    assert!(matches!(write_build(&build), Err(FileFault::Schema(_, _))));
}

// ── unknown values, each refused by name ──────────────────────────────

/// Replace one string field in the serialized build with a wrong value and require the reader to refuse it with
/// the given schema path.
fn refuses(text: &str, want_path: &str) {
    match read_build(text) {
        Err(FileFault::Schema(path, _)) => assert_eq!(path, want_path, "refusal path"),
        other => panic!("want a schema refusal at {want_path}, got {other:?}"),
    }
}

fn with_json_field(text: &str, key: &str, value: serde_json::Value) -> String {
    let mut doc: serde_json::Value = serde_json::from_str(text).unwrap();
    set_nested(&mut doc["build"], key, value);
    serde_json::to_string(&doc).unwrap()
}

/// Set `key` (dotted, with numeric path segments indexing arrays) deep in `value`.
fn set_nested(value: &mut serde_json::Value, key: &str, new: serde_json::Value) {
    let mut cur = value;
    let parts: Vec<&str> = key.split('.').collect();
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        if let Ok(index) = part.parse::<usize>() {
            if last {
                cur[index] = new.clone();
                return;
            }
            cur = &mut cur[index];
        } else if last {
            cur[part] = new.clone();
            return;
        } else {
            cur = &mut cur[part];
        }
    }
}

#[test]
fn every_unknown_value_is_refused_by_name() {
    let base = write(&theory_build());
    refuses(
        &with_json_field(&base, "character.gender", "neuter".into()),
        "character.gender",
    );
    refuses(
        &with_json_field(&base, "gear.0.item.rarity", "epic".into()),
        "gear[0].item.rarity",
    );
    refuses(
        &with_json_field(&base, "gear.0.item.origin", "smuggled".into()),
        "gear[0].item.origin",
    );
    refuses(
        &with_json_field(&base, "scenario.core", "middle".into()),
        "scenario.core",
    );
    refuses(
        &with_json_field(&base, "scenario.gameBuild", "99999".into()),
        "scenario.gameBuild",
    );
    refuses(
        &with_json_field(&base, "scenario.swing", "StrikeNope".into()),
        "scenario.swing",
    );
    refuses(
        &with_json_field(&base, "scenario.hands", "three".into()),
        "scenario.hands",
    );
    refuses(
        &with_json_field(&base, "scenario.target.preset", "nope".into()),
        "scenario.target.preset",
    );
    // A trait the registry does not name.
    refuses(
        &with_json_field(&base, "scenario.traits", serde_json::json!(["nope"])),
        "scenario.traits[0]",
    );
}

#[test]
fn an_unknown_encounter_or_affix_kind_is_refused() {
    let mut build = theory_build();
    build.scenario.target = TargetSpec::Encounter {
        id: EncounterId::Breach,
        level: None,
        players: 1.0,
        traits: vec![],
    };
    let base = write(&build);
    refuses(
        &with_json_field(&base, "scenario.target.id", "nowhere".into()),
        "scenario.target.id",
    );

    // An unknown affix kind on a worn piece.
    let mut build = theory_build();
    build.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(
            118,
            9,
            Rarity::Rare,
            vec![Line {
                kind: AffixKind::Damage,
                param: None,
                value: 5.0,
            }],
        ),
    );
    let base = write(&build);
    refuses(
        &with_json_field(&base, "gear.0.item.lines.0.kind", "vibes".into()),
        "gear[0].item.lines[0].kind",
    );
}

#[test]
fn an_unknown_career_field_is_refused() {
    let mut build = theory_build();
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(CareerField::AttackModifierFlags, 0.0);
    build.character.career = Some(CareerRecord {
        name: "Custom".to_owned(),
        fields,
    });
    let base = write(&build);
    let mut doc: serde_json::Value = serde_json::from_str(&base).unwrap();
    doc["build"]["character"]["career"]["fields"]["bogusKey"] = serde_json::json!(1);
    let text = serde_json::to_string(&doc).unwrap();
    refuses(&text, "character.career.bogusKey");
}

#[test]
fn a_wrong_length_stats_or_skills_is_refused() {
    let base = write(&theory_build());
    let mut doc: serde_json::Value = serde_json::from_str(&base).unwrap();
    doc["build"]["character"]["stats"] = serde_json::json!([1, 2, 3]);
    let text = serde_json::to_string(&doc).unwrap();
    match read_build(&text) {
        Err(FileFault::Schema(path, _)) => assert_eq!(path, "character.stats"),
        other => panic!("want stats refusal, got {other:?}"),
    }
    let mut doc: serde_json::Value = serde_json::from_str(&base).unwrap();
    doc["build"]["character"]["skills"] = serde_json::json!([1, 2, 3]);
    let text = serde_json::to_string(&doc).unwrap();
    assert!(matches!(read_build(&text), Err(FileFault::Schema(p, _)) if p == "character.skills"));
}

// ── version / format / caps ───────────────────────────────────────────

#[test]
fn a_newer_version_is_refused_by_number_even_with_unknown_fields() {
    let mut doc: serde_json::Value = serde_json::from_str(&write(&theory_build())).unwrap();
    doc["version"] = serde_json::json!(999);
    // An unknown key a v2 body might carry; the header is checked before the body, so this is `NewerVersion`.
    doc["build"]["futureField"] = serde_json::json!(true);
    let text = serde_json::to_string(&doc).unwrap();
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
    let text = write(&theory_build()).replace(FORMAT, "some-other-format");
    assert_eq!(read_build(&text), Err(FileFault::WrongFormat));
}

#[test]
fn a_non_json_document_is_refused() {
    assert_eq!(read_build("not json"), Err(FileFault::NotJson));
}

#[test]
fn an_unknown_field_is_refused() {
    let mut text = write(&theory_build());
    text = text.replacen('{', "{\"extra\": 1,", 1);
    // The unknown top-level key is read by the plain header parse (which ignores it), then the body parse's
    // `deny_unknown_fields` sees it.
    assert!(matches!(read_build(&text), Err(FileFault::Schema(_, _))));
}

#[test]
fn an_oversize_file_is_refused() {
    let big = "x".repeat(dfo_buildfile::MAX_FILE + 1);
    assert_eq!(read_build(&big), Err(FileFault::TooLarge));
}

#[test]
fn an_invalid_build_is_refused() {
    let mut build = theory_build();
    build.character.level = 0.0;
    // `write_build` writes it (level is finite); `read_build` refuses it on `validate`.
    let text = write(&build);
    assert!(matches!(read_build(&text), Err(FileFault::Invalid(_))));
}

// ── migration ────────────────────────────────────────────────────────

#[test]
fn a_v0_file_migrates_through_the_loop() {
    let mut value: serde_json::Value = serde_json::from_str(&write(&theory_build())).unwrap();
    value["version"] = serde_json::json!(0);
    let notes = value["build"]["notes"].take();
    value["build"].as_object_mut().unwrap().remove("notes");
    value["build"]["legacyNote"] = notes;
    let text = serde_json::to_string_pretty(&value).unwrap();
    // A released reader refuses v0...
    assert_eq!(read_build(&text), Err(FileFault::UnsupportedVersion(0)));
    // ...but the kept loop steps it into v1, and that reads.
    let migrated = dfo_buildfile::migrate_v0_for_test(&text).expect("the v0 step runs");
    let back = read_build(&migrated).expect("the migrated file reads");
    assert_eq!(back.notes, "kept in the file");
}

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
        let back = read_build(&write(&build)).expect("a target round-trips");
        assert_eq!(back.scenario.target, target);
    }
}

/// A build exercising every DTO field round-trips (guards against a silently dropped field).
#[test]
fn a_full_dto_round_trips() {
    let mut build = theory_build();
    build.character.martial_path = Some("blademaster".to_owned());
    build.character.renown = Some(42.0);
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(CareerField::AttackModifierFlags, 3.0);
    build.character.career = Some(CareerRecord {
        name: "Custom".to_owned(),
        fields,
    });
    build.scenario = ScenarioSpec {
        target: TargetSpec::Boss {
            level: 45.0,
            health: 5000.0,
            armor: 20.0,
            traits: vec![Trait::Warded],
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
    let text = write(&build);
    let back = read_build(&text).expect("the full build reads");
    let canonical = dfo_core::build::canonical(&build);
    assert_eq!(back.character, canonical.character);
    assert_eq!(back.gear, canonical.gear);
    assert_eq!(back.firmament, canonical.firmament);
    assert_eq!(back.scenario, canonical.scenario);
    assert_eq!(back.stash, canonical.stash);
}
