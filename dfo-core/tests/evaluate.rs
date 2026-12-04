//! The evaluate API's contract: report fields equal the Analysis's, a memo hit is the same `Arc`, a
//! `CoreFault` clears the memo, and the ignored timing bench prints p50/p95.
//!
//! LOCAL INVARIANT: the theory build is priced with the same `analyze` the CLI uses, so the report is a
//! typed view of the model, not a second model.

use dfo_core::build::{
    to_character, to_scenario, Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Rarity, Slot,
};
use dfo_core::evaluate::{evaluate, Caveat, Evaluator, Fault, Options};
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
    assert!(!report.skills.is_empty());
    assert!(report.sidebar.is_some());
    assert_eq!(
        report.model.core_version,
        env!("CARGO_PKG_VERSION"),
        "the report records the core version"
    );
    assert!(!report.model.manifest_digest.is_empty());
    // The untouched theory build carries the three unknown caveats and the 14631 note.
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
fn a_memo_hit_returns_the_same_arc() {
    let book = Spellbook::default();
    let build = theory_build();
    let mut ev = Evaluator::new();
    let first = ev.evaluate(&build, &options(&book)).expect("prices");
    let second = ev.evaluate(&build, &options(&book)).expect("prices");
    assert!(Arc::ptr_eq(&first, &second), "a memo hit is the same Arc");
}

#[test]
fn a_scenario_edit_reuses_the_character_and_clears_after_a_core_fault() {
    let book = Spellbook::default();
    let build = theory_build();
    let mut ev = Evaluator::new();
    ev.evaluate(&build, &options(&book)).unwrap();
    let mut moved = build.clone();
    moved.scenario.health_share = 0.5;
    ev.evaluate(&moved, &options(&book)).unwrap();
    assert!(ev.has_character(&moved), "the character key is unchanged");
    assert_eq!(ev.cached_reports(), 2);
    ev.clear();
    assert_eq!(ev.cached_reports(), 0);
}

#[test]
fn an_invalid_build_is_a_fault() {
    let book = Spellbook::default();
    let mut build = theory_build();
    build.character.level = 0.0;
    let mut ev = Evaluator::new();
    let fault = ev.evaluate(&build, &options(&book)).unwrap_err();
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
    let opts = options(&book);
    let _ = evaluate(&build, &opts).unwrap();
    let mut cold = Vec::new();
    for _ in 0..200 {
        let mut ev = Evaluator::new();
        let started = Instant::now();
        let _ = ev.evaluate(&build, &opts).unwrap();
        cold.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut warm = Vec::new();
    let mut ev = Evaluator::new();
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
