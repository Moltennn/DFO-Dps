//! The share code's contract: a round-trip corpus, every single-bit flip refused, malformed frames refused
//! with a named fault, the frozen v1 tables equal their generated sources, and the theory build fits in 700
//! characters.

use dfo_core::build::{
    AffixKind, Build, CharacterSpec, Enchantment, FirmamentSpec, Gear, ItemSpec, Line, Origin,
    Param, Rarity, Slot,
};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::{
    CoreRules, EncounterId, GameBuild, Hands, RefFoe, ScenarioSpec, Swing, TargetSpec, Trait,
};
use dfo_core::share::{decode, encode, ShareFault, PREFIX, VERSION};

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
        notes: "not shared".to_owned(),
        character: CharacterSpec::theory(),
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![ItemSpec::minted(118, 9, Rarity::Common, vec![])],
    }
}

/// A build that exercises every field the wire carries.
fn full_build() -> Build {
    let mut build = theory_build();
    build.name = "Everything".to_owned();
    build.character.martial_path = Some("blademaster".to_owned());
    build.character.renown = Some(42.0);
    build.character.career = Some(dfo_core::build::CareerRecord::theory());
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
    item.sockets.push(Some("perfect-sapphire".to_owned()));
    build.gear.slots.insert(Slot::right_hand(), item);
    let mut off = ItemSpec::minted(113, 0, Rarity::Common, vec![]);
    off.condition = Some((50.0, 50.0));
    build.gear.slots.insert(Slot::left_hand(), off);
    build.firmament = FirmamentSpec {
        sky: dfo_core::build::Sky::Tree(Tree {
            start: Some("sp.start".to_owned()),
            keys: vec!["mg.bt".to_owned(), "sh.bt".to_owned()],
        }),
        preset: "longblade".to_owned(),
        budget: Some(Budget::new(98.0, 20.0)),
    };
    // And an encounter target, to cover that arm on its own.
    build
}

fn encounter_build() -> Build {
    let mut build = theory_build();
    build.scenario.target = TargetSpec::Encounter {
        id: EncounterId::Breach,
        level: Some(45.0),
        players: 4.0,
        traits: vec![Trait::Stoneskin],
    };
    build.scenario.traits = vec![Trait::Curbing];
    build
}

#[test]
fn a_round_trip_corpus_comes_back_identical() {
    let mut corpus = vec![theory_build(), full_build(), encounter_build()];
    let mut gate = theory_build();
    gate.scenario.target = TargetSpec::Gate {
        level: None,
        players: 2.0,
        blow_x: 1.5,
        health: None,
        traits: vec![Trait::Flameproof],
    };
    corpus.push(gate);
    let mut reference = theory_build();
    reference.scenario.target = TargetSpec::Reference {
        preset: RefFoe::Human,
        level: Some(30.0),
    };
    corpus.push(reference);
    for build in &corpus {
        let code = encode(build);
        let back = decode(&code).unwrap_or_else(|fault| panic!("{fault:?}: {code}"));
        // `notes` and `stash` are file-only and never travel.
        assert_eq!(back.name, build.name);
        assert_eq!(back.character, build.character);
        assert_eq!(back.gear, build.gear);
        assert_eq!(back.firmament, build.firmament);
        assert_eq!(back.scenario, build.scenario);
        assert!(back.notes.is_empty());
        assert!(back.stash.is_empty());
    }
}

#[test]
fn a_max_socket_build_round_trips() {
    let mut build = theory_build();
    let mut item = ItemSpec::minted(118, 9, Rarity::Rare, vec![]);
    item.sockets = (0..8).map(|_| Some("perfect-ruby".to_owned())).collect();
    build.gear.slots.insert(Slot::right_hand(), item);
    let back = decode(&encode(&build)).unwrap();
    assert_eq!(back.gear, build.gear);
}

#[test]
fn every_single_bit_flip_is_refused() {
    let build = full_build();
    let code = encode(&build);
    let body_start = PREFIX.len();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    for (index, ch) in code.bytes().enumerate().skip(body_start) {
        let position = alphabet.iter().position(|a| *a == ch).unwrap();
        // Flip each of the six base64 bits; flipping a bit that only changes padding bits of the final
        // character is still a changed code, and the CRC catches every one.
        for bit in 0..6 {
            let mut bytes = code.clone().into_bytes();
            let flipped = position ^ (1 << bit);
            bytes[index] = alphabet[flipped];
            let candidate = String::from_utf8(bytes).unwrap();
            if candidate == code {
                continue;
            }
            assert!(
                decode(&candidate).is_err(),
                "a one-bit change at {index} was accepted: {candidate}"
            );
        }
    }
}

#[test]
fn a_forwarded_code_with_one_changed_byte_is_refused() {
    // A cheap regression of the CRC alone: flip a byte in the middle of a valid code.
    let code = encode(&theory_build());
    let mut bytes = code.into_bytes();
    let at = PREFIX.len() + 10;
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    assert!(decode(&String::from_utf8(bytes).unwrap()).is_err());
}

#[test]
fn an_unknown_version_is_refused() {
    // Rebuild the frame with version 2 under the current tables.
    let code = encode(&theory_build());
    let mut bytes = base64_decode_raw(&code[PREFIX.len()..]);
    bytes[0] = 2;
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::UnknownVersion(2)));
}

#[test]
fn set_flags_are_refused() {
    let code = encode(&theory_build());
    let mut bytes = base64_decode_raw(&code[PREFIX.len()..]);
    bytes[1] = 1;
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::Flags(1)));
}

#[test]
fn a_truncated_code_is_refused() {
    let code = encode(&theory_build());
    for shorten in [1, 2, 4, 8] {
        let candidate = &code[..code.len() - shorten];
        assert!(
            decode(candidate).is_err(),
            "{shorten} characters short was accepted"
        );
    }
}

#[test]
fn trailing_bytes_are_refused() {
    let code = encode(&theory_build());
    let mut bytes = base64_decode_raw(&code[PREFIX.len()..]);
    // Insert a byte before the CRC and recompute the CRC so only the trailing check can fire.
    let crc_at = bytes.len() - 4;
    bytes.insert(crc_at, 0);
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::Trailing));
}

#[test]
fn a_wrong_prefix_is_refused() {
    let code = encode(&theory_build());
    let candidate = format!("X{}", &code[PREFIX.len()..]);
    assert_eq!(decode(&candidate), Err(ShareFault::Prefix));
}

#[test]
fn oversize_text_is_refused_before_decoding() {
    let candidate = format!("{PREFIX}{}", "A".repeat(9 * 1024));
    assert_eq!(decode(&candidate), Err(ShareFault::TooLong));
}

#[test]
fn a_non_base64_character_is_refused() {
    let code = encode(&theory_build());
    let candidate = format!("{code}!");
    assert_eq!(decode(&candidate), Err(ShareFault::Base64));
}

#[test]
fn the_theory_full_build_fits_seven_hundred_characters() {
    let code = encode(&full_build());
    assert!(
        code.len() <= 700,
        "the full build is {} characters",
        code.len()
    );
    // The minimal theory build is smaller still.
    assert!(encode(&theory_build()).len() < code.len());
    println!(
        "share code: {} characters (full), {} (theory)",
        code.len(),
        encode(&theory_build()).len()
    );
}

#[test]
fn the_frozen_tables_equal_their_sources() {
    use dfo_core::share::{
        v1_affixes, v1_encounters, v1_gems, v1_imprints, v1_legendaries, v1_nodes, v1_paths,
        v1_presets, v1_traits,
    };
    assert_eq!(
        v1_nodes(),
        &dfo_core::generated::firmament::FIRM_NODES
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>()[..]
    );
    assert_eq!(
        v1_affixes(),
        dfo_core::generated::loot_rarity::AFFIX_KIND_NAMES
    );
    assert_eq!(v1_gems(), dfo_core::generated::gem_grades::ALL_GEM_IDS);
    assert_eq!(v1_traits(), dfo_core::generated::data::BOSS_TRAITS);
    assert_eq!(v1_encounters(), &dfo_core::encounters::ENCOUNTER_IDS);
    assert_eq!(
        v1_legendaries(),
        &dfo_core::gear_profile::all_records()
            .iter()
            .map(|r| r.get("id").as_str().unwrap_or(""))
            .collect::<Vec<_>>()[..]
    );
    assert_eq!(
        v1_imprints(),
        &dfo_core::imprints::weapon_imprints()
            .iter()
            .map(|r| r.get("id").as_str().unwrap_or(""))
            .collect::<Vec<_>>()[..]
    );
    let paths: Vec<&str> = v1_paths().to_vec();
    assert_eq!(paths.len(), 15);
    let presets: Vec<&str> = v1_presets().to_vec();
    assert!(!presets.is_empty());
    assert_eq!(presets[0], "longblade");
    assert_eq!(VERSION, 1);
}

// ── helpers: the frame without going through the public decoder ──

fn base64_decode_raw(text: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for byte in text.bytes() {
        let value = alphabet.iter().position(|a| *a == byte).unwrap() as u32;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn base64_encode_raw(bytes: &[u8]) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(alphabet[(triple >> 18) as usize & 0x3f] as char);
        out.push(alphabet[(triple >> 12) as usize & 0x3f] as char);
        if chunk.len() > 1 {
            out.push(alphabet[(triple >> 6) as usize & 0x3f] as char);
        }
        if chunk.len() > 2 {
            out.push(alphabet[triple as usize & 0x3f] as char);
        }
    }
    out
}

fn crc32_test(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xffff_ffff
}
