//! A regression over the typed enums' names: each typed name is one the generated tables (the CLI's own
//! source for `--traits`, `--swing`, races and the shipped builds) carry, and each `from_name` accepts
//! exactly those. No list is copied here: the tables are read.

use dfo_core::generated::data::{BOSS_TRAITS, SWINGS};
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
fn the_swing_directions_are_the_generated_table() {
    // Every generated swing key is a `Swing`, and a key the table does not hold is refused.
    assert_eq!(Swing::from_name("random"), Some(Swing::Random));
    for row in SWINGS {
        let swing =
            Swing::from_name(row.key).unwrap_or_else(|| panic!("swing {} is typed", row.key));
        assert_eq!(swing.as_str(), row.key);
    }
    assert!(Swing::from_name("StrikeNope").is_none());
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
fn the_shipped_builds_are_the_generated_list() {
    // `model_blow::GAME_BUILDS` is the CLI's `--game-build` list. The cut is the first, the live build the
    // second; anything else normalises to the live build, as the CLI does.
    use dfo_core::model_blow::{CUT_GAME_BUILD, DEFAULT_GAME_BUILD, GAME_BUILDS};
    assert_eq!(
        GameBuild::from_name(GAME_BUILDS[0]).as_str(),
        CUT_GAME_BUILD
    );
    assert_eq!(
        GameBuild::from_name(CUT_GAME_BUILD).as_str(),
        CUT_GAME_BUILD
    );
    assert_eq!(
        GameBuild::from_name(DEFAULT_GAME_BUILD).as_str(),
        DEFAULT_GAME_BUILD
    );
    assert_eq!(GameBuild::from_name("nope").as_str(), DEFAULT_GAME_BUILD);
    // The core law only knows the two the model reads.
    assert_eq!(CoreRules::from_name("classic"), CoreRules::Classic);
    assert_eq!(CoreRules::from_name("Classic"), CoreRules::Classic);
    assert_eq!(CoreRules::from_name("overhaul"), CoreRules::Overhaul);
    assert_eq!(CoreRules::from_name("nope"), CoreRules::Overhaul);
}
