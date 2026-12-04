//! The `Build` → `character_from_save` seam: the in-memory record's model-read fields survive the
//! normalization unchanged for a hand-made build, and the worn list carries each piece's slot.

use dfo_core::build::{
    to_character, Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity, Slot,
};
use dfo_core::scenario::ScenarioSpec;
use dfo_core::value::Value::Num;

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

#[test]
fn the_character_reads_the_builds_own_fields() {
    let build = theory_build();
    let ch = to_character(&build).unwrap();
    assert_eq!(ch.get("level").to_number(), 45.0);
    assert_eq!(ch.get("race").to_js_string(), "darkelf");
    assert_eq!(ch.get("raceId").to_number(), 4.0);
    assert_eq!(ch.get("stats").get("strength").to_number(), 100.0);
    assert_eq!(ch.get("skills").prop(&Num(29.0)).to_number(), 200.0);
    assert_eq!(
        ch.get("masteredSkills").items().len(),
        3,
        "the mastered list is the build's"
    );
    assert!(ch.get("online").truthy());
    // The worn list holds the one piece, with its slot stamped.
    let worn = ch.get("worn");
    assert_eq!(worn.items().len(), 1);
    assert_eq!(worn.at(0).get("equipSlot").to_number(), 19.0);
    // The fold is `character_from_save`'s, not the build's own.
    assert!(matches!(ch.get("_mods"), dfo_core::value::Value::Obj(_)));
    assert!(ch.get("weapon").truthy());
}

#[test]
fn a_hand_made_build_defaults_to_the_theory_career() {
    let build = theory_build();
    let ch = to_character(&build).unwrap();
    let career = ch.get("career");
    assert_eq!(career.get("name").to_js_string(), "Longblade");
    assert_eq!(
        career.get("weaponArmorShieldsBitfield").to_number(),
        131072.0
    );
}
