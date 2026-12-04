//! The share code's contract: a round-trip corpus, canonicalization, every single-bit flip refused,
//! malformed frames refused with a named fault, the frozen v1 tables equal the live sources, and the
//! theory build fits in 700 characters.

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
        let code = encode(build).expect("the build shares");
        let back = decode(&code).unwrap_or_else(|fault| panic!("{fault:?}: {code}"));
        // `encode` writes the canonical form, so the round trip returns the canonical build.
        let canonical = dfo_core::build::canonical(build);
        assert_eq!(back.name, canonical.name);
        assert_eq!(back.character, canonical.character);
        assert_eq!(back.gear, canonical.gear);
        assert_eq!(back.firmament, canonical.firmament);
        assert_eq!(back.scenario, canonical.scenario);
        // `notes` and `stash` are file-only and never travel; the name is the user's label and does.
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
    let back = decode(&encode(&build).unwrap()).unwrap();
    assert_eq!(back.gear, build.gear);
}

/// Review finding 2: the code is canonical. `-0`, an unsorted `mastered` list and trailing empty sockets all
/// share one code with their canonical form.
#[test]
fn encode_is_canonical() {
    let base = theory_build();

    // A build with every float at -0, and the same build with every float at +0.
    let negative = {
        let mut b = base.clone();
        b.character.level = -0.0;
        b.character.stats[0] = -0.0;
        b.character.reflexes = -0.0;
        b.character.career = Some(dfo_core::build::CareerRecord::theory());
        for value in b.character.career.as_mut().unwrap().fields.values_mut() {
            *value = -0.0;
        }
        b.character.renown = Some(-0.0);
        b.firmament.budget = Some(Budget::new(-0.0, -0.0));
        b.scenario.pierce = -0.0;
        b.scenario.health_share = -0.0;
        b
    };
    let positive = {
        let mut b = negative.clone();
        b.character.level = 0.0;
        b.character.stats[0] = 0.0;
        b.character.reflexes = 0.0;
        for value in b.character.career.as_mut().unwrap().fields.values_mut() {
            *value = 0.0;
        }
        b.character.renown = Some(0.0);
        b.firmament.budget = Some(Budget::new(0.0, 0.0));
        b.scenario.pierce = 0.0;
        b.scenario.health_share = 0.0;
        b
    };
    assert_eq!(
        encode(&negative).unwrap(),
        encode(&positive).unwrap(),
        "-0 is 0 everywhere"
    );

    let mut unsorted = base.clone();
    unsorted.character.mastered = vec![34, 19, 29];
    let mut sorted = base.clone();
    sorted.character.mastered = vec![19, 29, 34];
    assert_eq!(encode(&unsorted).unwrap(), encode(&sorted).unwrap());

    let mut trailing = base.clone();
    trailing
        .gear
        .slots
        .get_mut(&Slot::right_hand())
        .unwrap()
        .sockets = vec![None, None, None];
    let mut none = base.clone();
    none.gear
        .slots
        .get_mut(&Slot::right_hand())
        .unwrap()
        .sockets = vec![];
    assert_eq!(encode(&trailing).unwrap(), encode(&none).unwrap());

    let mut param_zero = base.clone();
    param_zero.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(
            118,
            9,
            Rarity::Rare,
            vec![Line {
                kind: AffixKind::Skill,
                param: Some(Param::Id(-0.0)),
                value: 1.0,
            }],
        ),
    );
    let mut param_pos = base.clone();
    param_pos.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(
            118,
            9,
            Rarity::Rare,
            vec![Line {
                kind: AffixKind::Skill,
                param: Some(Param::Id(0.0)),
                value: 1.0,
            }],
        ),
    );
    assert_eq!(
        encode(&param_zero).unwrap(),
        encode(&param_pos).unwrap(),
        "-0 in a param is 0"
    );
}

/// A NaN can reach the wire only through a field `validate` does not yet refuse; `encode` is defined for any
/// `Build`, so a NaN round-trips exactly (the bit pattern is preserved).
#[test]
fn a_nan_round_trips_exactly() {
    let mut build = theory_build();
    build.scenario.stacks = f64::NAN;
    let code = encode(&build).unwrap();
    let back = decode(&code).unwrap();
    assert!(back.scenario.stacks.is_nan());
}

#[test]
fn infinity_round_trips_exactly() {
    let mut build = theory_build();
    build.character.reflexes = f64::INFINITY;
    build.character.level = f64::NEG_INFINITY;
    let back = decode(&encode(&build).unwrap()).unwrap();
    assert_eq!(back.character.reflexes, f64::INFINITY);
    assert_eq!(back.character.level, f64::NEG_INFINITY);
}

#[test]
fn a_build_too_long_for_the_wire_is_refused_by_encode() {
    // A 256-byte text cap: one more byte is refused on encode, as it would be on decode.
    let mut build = theory_build();
    build.character.martial_path = None;
    build.notes = "x".repeat(1_000);
    // Notes never travel, so this stays fine.
    assert!(encode(&build).is_ok());
    build.name = "x".repeat(300);
    assert_eq!(encode(&build), Err(ShareFault::Table("string", 300)));
}

#[test]
fn every_single_bit_flip_is_refused() {
    let code = encode(&full_build()).unwrap();
    let body_start = PREFIX.len();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    for (index, ch) in code.bytes().enumerate().skip(body_start) {
        let position = alphabet.iter().position(|a| *a == ch).unwrap();
        for bit in 0..6 {
            let mut bytes = code.clone().into_bytes();
            bytes[index] = alphabet[position ^ (1 << bit)];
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
    let mut bytes = encode(&theory_build()).unwrap().into_bytes();
    let at = PREFIX.len() + 10;
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    assert!(decode(&String::from_utf8(bytes).unwrap()).is_err());
}

#[test]
fn an_unknown_version_is_refused() {
    let mut bytes = base64_decode_raw(&encode(&theory_build()).unwrap()[PREFIX.len()..]);
    bytes[0] = 2;
    // The CRC must stay valid, so recompute it over the changed frame.
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::UnknownVersion(2)));
}

#[test]
fn set_flags_are_refused() {
    let mut bytes = base64_decode_raw(&encode(&theory_build()).unwrap()[PREFIX.len()..]);
    bytes[1] = 1;
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::Flags(1)));
}

#[test]
fn a_truncated_code_is_refused() {
    let code = encode(&theory_build()).unwrap();
    for shorten in [1, 2, 4, 8] {
        let candidate = &code[..code.len() - shorten];
        assert!(decode(candidate).is_err(), "{shorten} short was accepted");
    }
}

#[test]
fn trailing_bytes_are_refused() {
    let mut bytes = base64_decode_raw(&encode(&theory_build()).unwrap()[PREFIX.len()..]);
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
    let code = encode(&theory_build()).unwrap();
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
    let code = encode(&theory_build()).unwrap();
    assert_eq!(decode(&format!("{code}!")), Err(ShareFault::Base64));
}

#[test]
fn a_body_one_past_a_multiple_of_four_is_refused() {
    let code = encode(&theory_build()).unwrap();
    let body = &code[PREFIX.len()..];
    // Make the body length 1 mod 4 by trimming or padding: no base64url body can be that shape.
    let target = (body.len() / 4) * 4 + 1;
    let candidate = if target < body.len() {
        format!("{PREFIX}{}", &body[..target])
    } else {
        format!("{PREFIX}{}", "A".repeat(target))
    };
    assert_eq!(decode(&candidate), Err(ShareFault::Base64));
}

/// Review finding 3: a frame whose text field is not UTF-8 is `Utf8`, not `Truncated`.
#[test]
fn bad_utf8_in_a_text_field_is_its_own_fault() {
    // Re-encode the theory build with the name's byte replaced by an invalid UTF-8 byte and a fixed CRC.
    let build = theory_build();
    let mut bytes = base64_decode_raw(&encode(&build).unwrap()[PREFIX.len()..]);
    // Layout: version, flags, then the name: len varint (<= 127 means one byte), then the bytes.
    let name_len_at = 2;
    let name_at = name_len_at + 1;
    assert!(bytes[name_len_at] < 0x80);
    bytes[name_at] = 0xff; // never valid UTF-8 on its own
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::Utf8));
}

/// Review finding 3: a duplicate or out-of-order slot is refused. The slot byte is found by diffing two frames
/// with the same gear count that differ only in the off-hand slot.
#[test]
fn duplicate_or_unordered_slots_are_refused() {
    let base = full_build();
    let moved = {
        let mut b = base.clone();
        // Move the off hand to another real slot so the piece count is unchanged.
        let item = b.gear.slots.remove(&Slot::left_hand()).unwrap();
        b.gear.slots.insert(Slot(20), item);
        b
    };
    let a = base64_decode_raw(&encode(&base).unwrap()[PREFIX.len()..]);
    let other = base64_decode_raw(&encode(&moved).unwrap()[PREFIX.len()..]);
    let at = a
        .iter()
        .zip(&other)
        .position(|(x, y)| x != y)
        .expect("the two frames differ");
    // The first differing byte is the off-hand slot (21 vs 20).
    assert_eq!(
        (a[at], other[at]),
        (21, 20),
        "the differing byte is the slot"
    );
    let mut bytes = a;
    bytes[at] = 19; // duplicate the main hand's slot, out of order
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(
        decode(&candidate),
        Err(ShareFault::Table("slot order", 19)),
        "a duplicate slot is refused"
    );
}

#[test]
fn overlong_varints_are_refused() {
    // A two-byte varint `0x80 0x00` is zero written the long way; the decoder refuses it. The name length sits
    // right after version and flags.
    let mut bytes = base64_decode_raw(&encode(&theory_build()).unwrap()[PREFIX.len()..]);
    let name_len_at = 2;
    let value = bytes[name_len_at];
    assert!(
        value < 0x80,
        "the theory name's length is a one-byte varint"
    );
    bytes[name_len_at] = value | 0x80;
    bytes.insert(name_len_at + 1, 0);
    let crc = crc32_test(&bytes[..bytes.len() - 4]);
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc.to_le_bytes());
    let candidate = format!("{PREFIX}{}", base64_encode_raw(&bytes));
    assert_eq!(decode(&candidate), Err(ShareFault::BadVarint));
}

#[test]
fn the_theory_full_build_fits_seven_hundred_characters() {
    let code = encode(&full_build()).unwrap();
    assert!(
        code.len() <= 700,
        "the full build is {} characters",
        code.len()
    );
    let theory = encode(&theory_build()).unwrap();
    assert!(theory.len() < code.len());
    println!(
        "share code: {} characters (full), {} (theory)",
        code.len(),
        theory.len()
    );
}

/// Review finding 1: the frozen tables are literals; the live sources must still equal them.
#[test]
fn the_frozen_tables_equal_live() {
    use dfo_core::share::{
        v1_affixes, v1_encounters, v1_gems, v1_imprints, v1_legendaries, v1_nodes, v1_paths,
        v1_presets, v1_traits,
    };
    assert_eq!(
        v1_nodes(),
        dfo_core::generated::firmament::FIRM_NODES
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>()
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
        dfo_core::gear_profile::all_records()
            .iter()
            .map(|r| r.get("id").as_str().unwrap_or(""))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        v1_imprints(),
        dfo_core::imprints::weapon_imprints()
            .iter()
            .map(|r| r.get("id").as_str().unwrap_or(""))
            .collect::<Vec<_>>()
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
