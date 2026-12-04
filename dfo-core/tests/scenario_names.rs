//! A regression over the typed enums' name round-trips: every `Trait`, `RefFoe`, `EncounterId` and `Swing`
//! that the CLI accepts is one the typed layer names, and the CLI's normalisations (`GameBuild`,
//! `CoreRules`) land on the same value the CLI does.

use dfo_core::generated::data::BOSS_TRAITS;
use dfo_core::scenario::{CoreRules, EncounterId, GameBuild, RefFoe, Swing, Trait};

#[test]
fn the_trait_names_are_the_generated_table() {
    for name in BOSS_TRAITS {
        let t = Trait::from_name(name).unwrap_or_else(|| panic!("trait {name} is typed"));
        assert_eq!(t.as_str(), *name);
    }
    assert!(Trait::from_name("nope").is_none());
}

#[test]
fn the_reference_foes_and_encounters_round_trip() {
    for foe in [RefFoe::Soft, RefFoe::Tough, RefFoe::Armoured, RefFoe::Human] {
        assert_eq!(RefFoe::from_name(foe.as_str()), Some(foe));
    }
    assert!(RefFoe::from_name("nope").is_none());
    for id in [
        EncounterId::Breach,
        EncounterId::Skyketch,
        EncounterId::Abyss,
    ] {
        assert_eq!(EncounterId::from_name(id.as_str()), Some(id));
    }
    assert!(EncounterId::from_name("nope").is_none());
}

#[test]
fn a_swing_names_random_or_one_direction() {
    assert_eq!(Swing::from_name("random"), Some(Swing::Random));
    for d in [
        "StrikeLeft",
        "StrikeRight",
        "StrikeUp",
        "StrikeDownRight",
        "StrikeDownLeft",
        "StrikeDown",
    ] {
        assert_eq!(Swing::from_name(d), Some(Swing::Dir(d)));
    }
    assert!(Swing::from_name("nope").is_none());
}

#[test]
fn the_clis_normalisations_land_on_the_right_value() {
    assert_eq!(GameBuild::from_name("14512"), GameBuild::B14512);
    assert_eq!(GameBuild::from_name("14631"), GameBuild::B14631);
    assert_eq!(GameBuild::from_name("nope"), GameBuild::B14631);
    assert_eq!(CoreRules::from_name("classic"), CoreRules::Classic);
    assert_eq!(CoreRules::from_name("Classic"), CoreRules::Classic);
    assert_eq!(CoreRules::from_name("overhaul"), CoreRules::Overhaul);
}
