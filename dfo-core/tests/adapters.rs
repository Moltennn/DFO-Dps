//! Background adapters over a `Build`: each equals the CLI's own planner call for the same character and scenario,
//! and each result changes when the build changes.

use dfo_core::adapters;
use dfo_core::build::{Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity, Slot};
use dfo_core::maxprofile::Profiles;
use dfo_core::scenario::ScenarioSpec;
use dfo_core::spells::Spellbook;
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
        name: "theory".to_owned(),
        notes: String::new(),
        character: CharacterSpec::theory(),
        gear,
        firmament: FirmamentSpec::none(),
        scenario: ScenarioSpec::theory(),
        stash: vec![],
    }
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}

/// `marginals` over the build equals the raw call with the same character/scenario, and changes when the
/// character's stats change.
#[test]
fn marginals_matches_the_raw_call_and_tracks_the_build() {
    let book = Spellbook::default();
    let build = theory_build();
    let ch = dfo_core::build::to_character(&build).unwrap();
    let scenario = dfo_core::build::to_scenario(&build, &ch).unwrap();
    let baseline = dfo_core::analyze::analyze(&ch, &scenario, &book);
    let want = dfo_core::analyze::marginals(&ch, &baseline, &scenario, &book);
    let got = adapters::marginals(&build, &book).expect("the build prices");
    assert_eq!(dfo_core::value::write(&got), dfo_core::value::write(&want));

    // A different weapon changes the marginals (the weapon-skill row and the base it measures against).
    let mut other = build.clone();
    other.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(118, 9, Rarity::Common, vec![])
        },
    );
    let changed = adapters::marginals(&other, &book).unwrap();
    assert_ne!(
        dfo_core::value::write(&got),
        dfo_core::value::write(&changed),
        "marginals follows the build"
    );
}

#[test]
fn rank_weapons_matches_the_raw_call() {
    let book = Spellbook::default();
    let build = theory_build();
    let ch = dfo_core::build::to_character(&build).unwrap();
    let scenario = dfo_core::build::to_scenario(&build, &ch).unwrap();
    let want = dfo_core::analyze::rank_weapons(&ch, &scenario, &obj([("top", Num(20.0))]), &book);
    let got = adapters::rank_weapons(&build, 20.0, &book).expect("the build prices");
    assert_eq!(dfo_core::value::write(&got), dfo_core::value::write(&want));
}

/// `legal_gear` prices the build's main-hand template under its game build, and changes when the template does.
#[test]
fn legal_gear_derives_the_weapon_from_the_build() {
    let book = Spellbook::default();
    let build = theory_build();
    let extra = obj([("metric", Value::Str("uncapped".to_owned()))]);
    // The build's main hand is a 123 longblade; the planner's own default is also 123, so compare the two paths
    // by passing the same weapon through the raw call.
    let mut a = Profiles::new(&book);
    let raw = a
        .legal_gear(
            &Num(123.0),
            &obj([("metric", Value::Str("uncapped".to_owned()))]),
        )
        .expect("a legal longblade frontier");
    let mut b = Profiles::new(&book);
    let got = adapters::legal_gear(&build, &extra, &mut b).expect("the adapter answers");
    assert_eq!(dfo_core::value::write(&got), dfo_core::value::write(&raw));

    // A build whose main hand is a different weapon answers a different plan.
    let mut other = build.clone();
    other.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(122, 9, Rarity::Common, vec![])
        },
    );
    let mut c = Profiles::new(&book);
    let changed = adapters::legal_gear(&other, &extra, &mut c).unwrap();
    assert_ne!(
        dfo_core::value::write(&got),
        dfo_core::value::write(&changed),
        "legal_gear follows the build's weapon"
    );
}

/// `plan_enchants_with` derives the weapon, target and game build from the build, with the caller's knobs on top.
#[test]
fn plan_enchants_derives_from_the_build() {
    let book = Spellbook::default();
    let build = theory_build();
    let extra = obj([("soulGem", Value::Bool(false))]);
    // The adapter supplies weapon=123, gameBuild=14631, target from the scenario.
    let mut profiles = Profiles::new(&book);
    let got =
        adapters::plan_enchants_with(&build, &extra, &mut profiles).expect("the plan answers");
    // The raw planner with the same derived opts answers the same.
    let raw_opts = adapters::planner_opts(&build, &extra);
    let mut raw_profiles = Profiles::new(&book);
    let raw = dfo_core::enchant_plan::plan_enchants_with(&raw_opts, &mut raw_profiles);
    match raw {
        Ok(raw) => assert_eq!(
            dfo_core::value::write(&got),
            dfo_core::value::write(&raw),
            "the adapter plans like the raw call"
        ),
        Err(why) => panic!("the raw plan failed: {why}"),
    }
    // A build whose weapon differs answers a different plan.
    let mut other = build.clone();
    other.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(117, 9, Rarity::Common, vec![])
        },
    );
    let mut other_profiles = Profiles::new(&book);
    let changed = adapters::plan_enchants_with(&other, &extra, &mut other_profiles).unwrap();
    assert_ne!(
        dfo_core::value::write(&got),
        dfo_core::value::write(&changed),
        "plan_enchants follows the build's weapon"
    );
}

#[test]
fn an_unpriceable_build_is_refused_before_the_slow_run() {
    let book = Spellbook::default();
    let mut build = theory_build();
    build.character.level = 0.0; // validate refuses it
    assert!(adapters::marginals(&build, &book).is_err());
    assert!(adapters::rank_weapons(&build, 20.0, &book).is_err());
}

/// Adapter timings, ignored by default: `cargo test -p dfo-core --test adapters -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_bench_prints_adapter_costs() {
    use std::time::Instant;
    let book = Spellbook::default();
    let build = theory_build();
    let _ = adapters::marginals(&build, &book).unwrap();
    let started = Instant::now();
    let _ = adapters::marginals(&build, &book).unwrap();
    println!(
        "marginals: {:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );

    let started = Instant::now();
    let _ = adapters::rank_weapons(&build, 20.0, &book).unwrap();
    println!(
        "rank_weapons: {:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );

    let extra = obj([("metric", Value::Str("uncapped".to_owned()))]);
    let mut profiles = Profiles::new(&book);
    let started = Instant::now();
    let _ = adapters::legal_gear(&build, &extra, &mut profiles).unwrap();
    println!(
        "legal_gear: {:.1} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
}
