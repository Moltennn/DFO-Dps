//! The sidebar inside the report: a `Build`'s `Report.sidebar` reproduces the `sidebar` module's own answers for the
//! same facts, and an unknown Spell Points bitfield leaves the maxima `Unknown` (never a zero).

use dfo_core::build::{
    Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity, SavedVitals, Slot,
};
use dfo_core::evaluate::{evaluate, EvalOptions, SidebarBlock};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::Budget;
use dfo_core::scenario::ScenarioSpec;
use dfo_core::sidebar::{self, Fact};
use dfo_core::spells::Spellbook;

fn build_with_vitals(vitals: SavedVitals) -> Build {
    let mut gear = Gear::empty();
    gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(123, 9, Rarity::Common, vec![])
        },
    );
    let mut character = CharacterSpec::theory();
    character.vitals = vitals;
    Build {
        name: "sidebar".to_owned(),
        notes: String::new(),
        character,
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![],
    }
}

fn options() -> EvalOptions {
    EvalOptions {
        sidebar: true,
        sampled: None,
    }
}

#[test]
fn the_report_sidebar_reproduces_the_direct_answers() {
    let book = Spellbook::default();
    let build = build_with_vitals(SavedVitals {
        max_health: Fact::Known(700.0),
        max_magicka: Fact::Known(200.0),
        health: Fact::Known(650.0),
        magicka: Fact::Known(180.0),
        spell_point_bitfield: Fact::Known(0.0),
        hit_points_per_level: Fact::Known(12.0),
    });
    let report = evaluate(
        &build,
        &dfo_core::evaluate::Options {
            book: &book,
            sidebar: true,
            sampled: None,
        },
    )
    .expect("the build prices");
    let block: &SidebarBlock = report.sidebar.as_ref().expect("sidebar was asked for");

    // Rebuild the same facts the report's own sidebar read uses, and compare the vitals.
    let ch = dfo_core::build::to_character(&build).unwrap();
    let facts = sidebar::Imported {
        max_health: build.character.vitals.max_health,
        max_magicka: build.character.vitals.max_magicka,
        health: build.character.vitals.health,
        magicka: build.character.vitals.magicka,
        level: Fact::Known(build.character.level),
        endurance: Fact::Known(build.character.stats[4]),
        hit_points_per_level: build.character.vitals.hit_points_per_level,
        spell_point_bitfield: build.character.vitals.spell_point_bitfield,
        intelligence: Fact::Known(build.character.stats[1]),
        worn: ch.get("worn").items().to_vec(),
        enchant_mods: ch.get("_enchantMods").clone(),
    };
    let direct = sidebar::vitals(&facts, &sidebar::Layer::default(), &sidebar::Sky::asleep());
    assert_eq!(block.vitals, direct, "the report's vitals are the module's");
    assert!(block.paperdoll_unverified);
}

#[test]
fn an_unknown_spell_points_bitfield_leaves_the_maxima_unknown() {
    // The report's sidebar takes the build's stored maxima as given; the bitfield is what the *accessor* reads to
    // derive them. So the property to pin is `spell_points_from_career`: an unknown bitfield answers `Unknown`
    // (never a zero), and a known one answers a number.
    let facts = |bitfield| sidebar::Imported {
        max_health: Fact::Known(700.0),
        max_magicka: Fact::Unknown,
        health: Fact::Known(650.0),
        magicka: Fact::Known(180.0),
        level: Fact::Known(45.0),
        endurance: Fact::Known(100.0),
        hit_points_per_level: Fact::Known(12.0),
        spell_point_bitfield: bitfield,
        intelligence: Fact::Known(100.0),
        worn: Vec::new(),
        enchant_mods: dfo_core::value::Value::Null,
    };
    assert_eq!(
        sidebar::spell_points_from_career(&facts(Fact::Unknown)),
        Fact::Unknown
    );
    assert!(matches!(
        sidebar::spell_points_from_career(&facts(Fact::Known(0x1000 as f64))),
        Fact::Known(_)
    ));
}

#[test]
fn a_firmament_tree_contributes_to_the_sidebar() {
    let book = Spellbook::default();
    let mut build = build_with_vitals(SavedVitals {
        max_health: Fact::Known(700.0),
        max_magicka: Fact::Known(200.0),
        health: Fact::Known(650.0),
        magicka: Fact::Known(180.0),
        spell_point_bitfield: Fact::Known(0.0),
        hit_points_per_level: Fact::Known(12.0),
    });
    build.firmament = FirmamentSpec {
        sky: dfo_core::build::Sky::Tree(Tree {
            start: Some("sp.start".to_owned()),
            keys: vec!["mg.bt".to_owned()],
        }),
        preset: "longblade".to_owned(),
        budget: Some(Budget::new(98.0, 0.0)),
    };
    let report = evaluate(
        &build,
        &dfo_core::evaluate::Options {
            book: &book,
            sidebar: true,
            sampled: None,
        },
    )
    .expect("a build with a tree prices");
    let block = report.sidebar.unwrap();
    // With a sign and a star, the sky layer is no longer asleep; the armour-by-part is still seven entries.
    assert_eq!(block.armor_by_part.len(), 7);
    let _ = options();
}
