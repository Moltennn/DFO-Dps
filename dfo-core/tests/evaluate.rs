//! The evaluate API's contract.
//!
//! LOCAL INVARIANT: the theory build is priced with the same `analyze` the CLI uses, so the report is a
//! typed view of the model, not a second model.

use dfo_core::build::{
    to_character, to_scenario, Build, CharacterSpec, Enchantment, FirmamentSpec, Gear, ItemSpec,
    Rarity, Slot,
};
use dfo_core::evaluate::{evaluate, Caveat, EvalOptions, Evaluator, Fault, Options};
use dfo_core::scenario::ScenarioSpec;
use dfo_core::spells::Spellbook;
use std::sync::Arc;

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

fn options(book: &Spellbook) -> Options<'_> {
    Options {
        book,
        sidebar: true,
        sampled: None,
    }
}

fn eval_options() -> EvalOptions {
    EvalOptions {
        sidebar: true,
        sampled: None,
    }
}

fn evaluator(book: &Spellbook) -> Evaluator {
    Evaluator::new(book.clone())
}

#[test]
fn report_fields_equal_the_analysis_fields() {
    let book = Spellbook::default();
    let build = theory_build();
    let report = evaluate(&build, &options(&book)).expect("the theory build prices");
    let ch = to_character(&build).unwrap();
    let scenario = to_scenario(&build, &ch).unwrap();
    let analysis = dfo_core::analyze::analyze_checked(&ch, &scenario, &book).unwrap();
    let card = analysis.to_value();
    assert_eq!(report.headline.dps, card.get("dps").to_number());
    assert_eq!(
        report.headline.capped_dps,
        card.get("cappedDps").to_number()
    );
    assert_eq!(report.hit.chance, card.get("hit").get("hit").to_number());
    assert_eq!(report.damage.min, card.get("damage").get("min").to_number());
    assert_eq!(
        report.cadence.swings_per_second,
        card.get("cadence").get("aps").to_number()
    );
    assert_eq!(report.raw, card, "the raw Analysis value is kept");
    assert_eq!(report.attributes.len(), 8);
    assert!(report.sidebar.is_some());
    assert_eq!(
        report.model.core_version,
        env!("CARGO_PKG_VERSION"),
        "the report records the core version"
    );
    assert!(!report.model.manifest_digest.is_empty());
    for want in [
        Caveat::SkyUnknown,
        Caveat::CareerUnknown,
        Caveat::RenownUnknown,
        Caveat::Unmodelled14631,
    ] {
        assert!(report.caveats.contains(&want), "missing {want:?}");
    }
}

#[test]
fn the_report_skills_are_the_worn_weapons() {
    let book = Spellbook::default();
    let build = theory_build();
    let report = evaluate(&build, &options(&book)).expect("prices");
    // The theory blade is a Long Blade (skill 29), and the card always reads Critical Strike and
    // Backstabbing.
    let ids: Vec<u8> = report.skills.iter().map(|s| s.id).collect();
    assert!(ids.contains(&29), "the main hand's Long Blade: {ids:?}");
    assert!(ids.contains(&34), "Critical Strike: {ids:?}");
    assert!(ids.contains(&19), "Backstabbing: {ids:?}");
    // A short blade build's report reads Short Blade (28), not Long Blade.
    let mut short = build.clone();
    short.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec {
            condition: Some((100.0, 100.0)),
            ..ItemSpec::minted(117, 9, Rarity::Common, vec![])
        },
    );
    let report = evaluate(&short, &options(&book)).expect("prices");
    let ids: Vec<u8> = report.skills.iter().map(|s| s.id).collect();
    assert!(ids.contains(&28), "the short blade's skill: {ids:?}");
    assert!(!ids.contains(&29), "not a Long Blade: {ids:?}");
}

#[test]
fn a_memo_hit_returns_the_same_arc() {
    let book = Spellbook::default();
    let build = theory_build();
    let mut ev = evaluator(&book);
    let first = ev.evaluate(&build, &eval_options()).expect("prices");
    let second = ev.evaluate(&build, &eval_options()).expect("prices");
    assert!(Arc::ptr_eq(&first, &second), "a memo hit is the same Arc");
}

#[test]
fn a_scenario_edit_reuses_the_character() {
    let book = Spellbook::default();
    let build = theory_build();
    let mut ev = evaluator(&book);
    ev.evaluate(&build, &eval_options()).unwrap();
    let mut moved = build.clone();
    moved.scenario.health_share = 0.5;
    ev.evaluate(&moved, &eval_options()).unwrap();
    assert!(ev.has_character(&moved), "the character key is unchanged");
    assert_eq!(ev.cached_reports(), 2);
}

/// Review finding 1: the memo key must not collide two builds whose enchantment params or imported
/// materials differ only above a `u8`. Each pair differs, so each pair prices two distinct entries.
#[test]
fn enchantment_params_and_materials_above_a_byte_do_not_collide() {
    let book = Spellbook::default();
    let build = theory_build();
    // Two pieces whose first enchantment param differs only in the high byte (10 vs 266).
    let mut a = build.clone();
    a.gear.slots.insert(
        Slot(18),
        ItemSpec {
            enchantments: vec![Enchantment { kind: 2, param: 10 }],
            ..ItemSpec::minted(102, 0, Rarity::Common, vec![])
        },
    );
    let mut b = a.clone();
    b.gear.slots.get_mut(&Slot(18)).unwrap().enchantments[0].param = 266;
    let mut ev = evaluator(&book);
    let ra = ev.evaluate(&a, &eval_options()).expect("a prices");
    let rb = ev.evaluate(&b, &eval_options()).expect("b prices");
    assert!(!Arc::ptr_eq(&ra, &rb), "two params past 255 are distinct");

    // Two imported pieces whose material differs only in the high byte (0 vs 256).
    let mut a = build.clone();
    a.gear.slots.insert(
        Slot(18),
        ItemSpec {
            material: 0,
            origin: dfo_core::build::Origin::Imported,
            ..ItemSpec::minted(102, 0, Rarity::Common, vec![])
        },
    );
    let mut b = a.clone();
    b.gear.slots.get_mut(&Slot(18)).unwrap().material = 256;
    let mut ev = evaluator(&book);
    let _ = ev.evaluate(&a, &eval_options()).unwrap();
    let _ = ev.evaluate(&b, &eval_options()).unwrap();
    assert_eq!(ev.cached_reports(), 2, "two materials are distinct keys");
}

/// Review finding 4: a real `Fault::Core` raised inside `Evaluator::evaluate` clears the memo. A `Build`
/// alone cannot reach a core cap (the model clamps what it reads), so the test hook arms the next price to
/// panic with the core's own `RangeError` on the real `evaluate` path; the evaluator must answer
/// `Fault::Core` and drop every cached value.
#[test]
fn a_real_core_fault_through_evaluate_clears_the_memo() {
    let book = Spellbook::default();
    let build = theory_build();
    let mut ev = evaluator(&book);
    ev.evaluate(&build, &eval_options()).unwrap();
    assert!(ev.cached_reports() > 0, "the good build is cached");
    // A scenario-moved build has a novel evaluation key, so the price runs rather than a memo hit.
    let mut moved = build.clone();
    moved.scenario.health_share = 0.5;
    dfo_core::evaluate::arm_core_fault_for_test();
    let fault = ev.evaluate(&moved, &eval_options()).unwrap_err();
    assert!(
        matches!(fault, Fault::Core(_)),
        "the armed fault is the core's RangeError: {fault:?}"
    );
    assert_eq!(ev.cached_reports(), 0, "a Core fault clears the memo");
    // The memo works again after the fault.
    ev.evaluate(&build, &eval_options()).unwrap();
    assert_eq!(ev.cached_reports(), 1);
}

#[test]
fn an_invalid_build_is_a_fault() {
    let book = Spellbook::default();
    let mut build = theory_build();
    build.character.level = 0.0;
    let mut ev = evaluator(&book);
    let fault = ev.evaluate(&build, &eval_options()).unwrap_err();
    assert!(matches!(fault, Fault::Invalid(_)));
    assert_eq!(ev.cached_reports(), 0);
}

/// A timing bench, ignored by default:
/// `cargo test -p dfo-core --test evaluate -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_bench_prints_p50_and_p95() {
    use std::time::Instant;
    let book = Spellbook::default();
    let build = theory_build();
    let opts = eval_options();
    let _ = evaluate(&build, &options(&book)).unwrap();
    let mut cold = Vec::new();
    for _ in 0..200 {
        let mut ev = evaluator(&book);
        let started = Instant::now();
        let _ = ev.evaluate(&build, &opts).unwrap();
        cold.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut warm = Vec::new();
    let mut ev = evaluator(&book);
    let _ = ev.evaluate(&build, &opts).unwrap();
    for _ in 0..1_000 {
        let started = Instant::now();
        let _ = ev.evaluate(&build, &opts).unwrap();
        warm.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let pct = |mut xs: Vec<f64>, p: f64| {
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let i = ((xs.len() as f64 - 1.0) * p).round() as usize;
        xs[i]
    };
    println!(
        "evaluate cold: p50 {:.3} ms, p95 {:.3} ms",
        pct(cold.clone(), 0.50),
        pct(cold, 0.95)
    );
    println!(
        "evaluate memo hit: p50 {:.4} ms, p95 {:.4} ms",
        pct(warm.clone(), 0.50),
        pct(warm, 0.95)
    );
}
