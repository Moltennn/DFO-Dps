//! Background adapters over a `Build`: each equals the CLI's own planner call for the same character and scenario.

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

/// `marginals` over the build equals the raw call with the same character/scenario.
#[test]
fn marginals_matches_the_raw_call() {
    let book = Spellbook::default();
    let build = theory_build();
    let ch = dfo_core::build::to_character(&build).unwrap();
    let scenario = dfo_core::build::to_scenario(&build, &ch).unwrap();
    let baseline = dfo_core::analyze::analyze(&ch, &scenario, &book);
    let want = dfo_core::analyze::marginals(&ch, &baseline, &scenario, &book);
    let got = adapters::marginals(&build, &book).expect("the build prices");
    assert_eq!(dfo_core::value::write(&got), dfo_core::value::write(&want));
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

/// `legal_gear` and `rank_all` share the max-profile frontier. The adapter refuses an unpriceable build up front,
/// then delegates; the raw call is the same planner. `legal_gear` is the cheapest to run.
#[test]
fn legal_gear_matches_the_raw_call() {
    let book = Spellbook::default();
    let build = theory_build();
    let opts = obj([("metric", Value::Str("uncapped".to_owned()))]);
    let mut a = Profiles::new(&book);
    let mut b = Profiles::new(&book);
    let want = a
        .legal_gear(&Num(123.0), &opts)
        .expect("a legal longblade frontier");
    let got = adapters::legal_gear(&build, 123, &opts, &mut b).expect("the adapter answers");
    assert_eq!(dfo_core::value::write(&got), dfo_core::value::write(&want));
}

/// `plan_enchants_with` delegates to the same planner with the caller's own opts.
#[test]
fn plan_enchants_matches_the_raw_call() {
    let book = Spellbook::default();
    let build = theory_build();
    let opts = obj([
        ("pieces", Value::Arr(vec![])),
        ("soulGem", Value::Bool(false)),
    ]);
    let mut profiles = Profiles::new(&book);
    // An empty piece list is the planner's own "nothing to plan" answer; both paths see it the same way.
    let want = dfo_core::enchant_plan::plan_enchants_with(&opts, &mut profiles);
    let got = adapters::plan_enchants_with(&build, &opts, &mut Profiles::new(&book));
    match (want, got) {
        (Err(a), Err(dfo_core::build::Fault::Target(b))) => assert_eq!(a, b),
        (Ok(a), Ok(b)) => assert_eq!(dfo_core::value::write(&a), dfo_core::value::write(&b)),
        (a, b) => panic!("the two paths disagree: {a:?} vs {b:?}"),
    }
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

    let opts = obj([("metric", Value::Str("uncapped".to_owned()))]);
    let mut profiles = Profiles::new(&book);
    let started = Instant::now();
    let _ = adapters::legal_gear(&build, 123, &opts, &mut profiles).unwrap();
    println!(
        "legal_gear: {:.1} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
}
