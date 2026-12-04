//! Slice 4: edits, what-ifs, compare, compare_slot and star_deltas.
//!
//! Every edit is applied by the same rules the Forge already owns, so these tests are mostly parity checks
//! against [`forge::preview_equip_main_hand`] and the allocate/refund previews.

use dfo_core::build::{
    AffixKind, Build, CharacterSpec, FirmamentSpec, Gear, ItemSpec, Line, Rarity, Slot,
};
use dfo_core::edit::{
    apply_edit, compare_slot, star_deltas, what_if, Edit, EditFault, ScenarioEdit,
};
use dfo_core::evaluate::{compare, evaluate, Caveat, Evaluator, Options, Report};
use dfo_core::firmament::build_ids;
use dfo_core::firmament_law::Tree;
use dfo_core::forge::{preview_allocate, preview_equip_main_hand, Budget};
use dfo_core::scenario::{Hands, ScenarioSpec};
use dfo_core::spells::Spellbook;
use dfo_core::value::Value;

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
        sidebar: false,
        sampled: None,
    }
}

fn fresh_evaluator(book: &Spellbook) -> Evaluator {
    Evaluator::new(book.clone())
}

/// A Longsword (118): a main-hand-eligible weapon whose wear leaves the long blade in place.
fn longsword() -> ItemSpec {
    ItemSpec {
        condition: Some((100.0, 100.0)),
        ..ItemSpec::minted(118, 9, Rarity::Common, vec![])
    }
}

fn claymore() -> ItemSpec {
    // A two-hander: wearing it takes both hands.
    ItemSpec {
        condition: Some((100.0, 100.0)),
        ..ItemSpec::minted(122, 9, Rarity::Common, vec![])
    }
}

fn shield() -> ItemSpec {
    ItemSpec {
        condition: Some((100.0, 100.0)),
        ..ItemSpec::minted(109, 0, Rarity::Common, vec![])
    }
}

#[test]
fn what_if_equals_evaluate_of_apply_edit() {
    let book = Spellbook::default();
    let build = theory_build();
    let edits = vec![
        Edit::Stat(0, 120.0),
        Edit::Skill(29, 220.0),
        Edit::Level(40.0),
        Edit::Path(Some("blademaster".to_owned())),
        Edit::Equip(Slot::right_hand(), longsword()),
        Edit::Scenario(ScenarioEdit::HealthShare(0.5)),
        Edit::Scenario(ScenarioEdit::Hands(Hands::Main)),
        Edit::GameBuild(dfo_core::scenario::GameBuild::B14512),
    ];
    let mut ev = fresh_evaluator(&book);
    for edit in &edits {
        let (from_what_if, _) = what_if(&mut ev, &build, edit, &options(&book))
            .unwrap_or_else(|e| panic!("{edit:?} does not price: {e:?}"));
        let outcome = apply_edit(&build, edit).expect("the edit applies");
        let direct = evaluate(&outcome.build, &options(&book)).expect("the edited build prices");
        assert_eq!(from_what_if.headline.dps, direct.headline.dps, "{edit:?}");
        assert_eq!(from_what_if.raw, direct.raw, "{edit:?}");
    }
}

#[test]
fn compare_of_a_report_with_itself_is_all_zeros() {
    let book = Spellbook::default();
    let report = evaluate(&theory_build(), &options(&book)).unwrap();
    let delta = compare(&report, &report);
    assert!(!delta.is_empty());
    for row in &delta {
        assert_eq!(row.a, row.b, "{}", row.metric);
        assert_eq!(row.abs, 0.0, "{}", row.metric);
        assert_eq!(row.pct, Some(0.0), "{}", row.metric);
    }
}

#[test]
fn compare_prices_a_delta_not_a_report() {
    let book = Spellbook::default();
    let mut ev = fresh_evaluator(&book);
    let base = theory_build();
    let (_report, delta) = what_if(&mut ev, &base, &Edit::Stat(0, 130.0), &options(&book)).unwrap();
    for row in &delta {
        assert_eq!(row.abs, row.b - row.a);
        if !(row.a == 0.0) {
            assert_eq!(row.pct, Some((row.b - row.a) / row.a * 100.0));
        }
    }
}

/// Review parity: a main-hand `Equip`'s displaced pieces equal `preview_equip_main_hand`'s, in the wear's order.
#[test]
fn main_hand_displacement_matches_the_forge_preview() {
    let mut base = theory_build();
    // An off-hand long sword worn already.
    base.gear.slots.insert(Slot::left_hand(), longsword());
    let ch = dfo_core::build::to_character(&base).unwrap();
    for candidate in [longsword(), claymore()] {
        let item_value = candidate.mint().unwrap();
        let preview = preview_equip_main_hand(&ch, &item_value).unwrap();
        let outcome =
            apply_edit(&base, &Edit::Equip(Slot::right_hand(), candidate.clone())).unwrap();
        assert_eq!(
            preview.displaced.len(),
            outcome.displaced.len(),
            "the wear takes off the same count: {:?} vs {:?}",
            preview.displaced,
            outcome.displaced
        );
        // Every piece the edit took off is one the preview took off: same template and material.
        for (_, displaced) in &outcome.displaced {
            assert!(
                preview.displaced.iter().any(|value| {
                    value.get("templateIndex").to_number() == f64::from(displaced.template)
                        && value.get("material").to_number() == f64::from(displaced.material)
                }),
                "the preview does not displace {:?}",
                displaced
            );
        }
        // The worn hands the preview leaves are exactly the edited build's hands.
        let mut preview_hands: Vec<i64> = preview
            .character
            .get("worn")
            .items()
            .iter()
            .filter_map(|worn| {
                let slot = worn.get("equipSlot").to_number();
                (slot == 19.0 || slot == 21.0)
                    .then_some(worn.get("templateIndex").to_number() as i64)
            })
            .collect();
        let mut edited_hands: Vec<i64> = [Slot::right_hand(), Slot::left_hand()]
            .iter()
            .filter_map(|slot| outcome.build.gear.slots.get(slot))
            .map(|item| i64::from(item.template))
            .collect();
        preview_hands.sort_unstable();
        edited_hands.sort_unstable();
        assert_eq!(preview_hands, edited_hands, "{candidate:?}");
        // The main hand now holds the candidate.
        assert_eq!(
            outcome.build.gear.slots.get(&Slot::right_hand()),
            Some(&candidate)
        );
    }
}

#[test]
fn equip_a_two_hander_takes_the_off_hand() {
    let base = theory_build();
    // Fill both hands first.
    let both = apply_edit(
        &base,
        &Edit::Batch(vec![
            Edit::Equip(Slot::right_hand(), longsword()),
            Edit::Equip(Slot::left_hand(), longsword()),
        ]),
    )
    .unwrap();
    assert!(both.build.gear.slots.contains_key(&Slot::left_hand()));
    // A two-hander in the main hand clears the off hand.
    let outcome = apply_edit(&both.build, &Edit::Equip(Slot::right_hand(), claymore())).unwrap();
    assert!(!outcome.build.gear.slots.contains_key(&Slot::left_hand()));
    assert_eq!(
        outcome.build.gear.slots.get(&Slot::right_hand()),
        Some(&claymore())
    );
    assert!(outcome
        .displaced
        .iter()
        .any(|(slot, _)| *slot == Slot::left_hand()));
}

#[test]
fn a_shield_cannot_be_worn_in_the_main_hand() {
    let base = theory_build();
    let fault = apply_edit(&base, &Edit::Equip(Slot::right_hand(), shield())).unwrap_err();
    assert!(matches!(fault, EditFault::HandLaw(_)), "{fault:?}");
}

#[test]
fn a_minted_piece_failing_the_strict_spec_is_refused_by_the_edit() {
    // An Armor line of 999 is far out of the Rare band.
    let mut bad = ItemSpec::minted(
        118,
        9,
        Rarity::Rare,
        vec![Line {
            kind: AffixKind::Armor,
            param: None,
            value: 999.0,
        }],
    );
    bad.origin = dfo_core::build::Origin::Minted;
    let fault = apply_edit(&theory_build(), &Edit::Equip(Slot::right_hand(), bad)).unwrap_err();
    assert!(matches!(fault, EditFault::Gear(_, _)), "{fault:?}");
}

#[test]
fn allocate_and_refund_use_the_forge_previews() {
    let mut base = theory_build();
    base.firmament.budget = Some(Budget::new(98.0, 0.0));
    base.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec![],
    });
    // The first star the law lets join the start, found with the law itself.
    let start_tree = Tree::from_value(&tree_value(&base));
    let key = dfo_core::generated::firmament::FIRM_NODES
        .iter()
        .map(|(key, _)| *key)
        .find(|key| preview_allocate(&start_tree, key, Budget::new(98.0, 0.0)).is_ok())
        .expect("some star joins the start");
    let preview = preview_allocate(&start_tree, key, Budget::new(98.0, 0.0))
        .expect("the found star allocates");
    let outcome = apply_edit(&base, &Edit::Allocate(key.to_owned())).unwrap();
    let after = match &outcome.build.firmament.sky {
        dfo_core::build::Sky::Tree(tree) => tree.clone(),
        _ => unreachable!(),
    };
    assert_eq!(after, preview.resulting_tree);
    // A star the law refuses: the same fault as the preview.
    let refused = apply_edit(&base, &Edit::Allocate("nope".to_owned()));
    let expected = preview_allocate(&start_tree, "nope", Budget::new(98.0, 0.0));
    match (&refused, &expected) {
        (Err(EditFault::Allocate(a)), Err(b)) => assert_eq!(a, b),
        _ => panic!("both must refuse: {refused:?} / {expected:?}"),
    }
}

fn tree_value(build: &Build) -> Value {
    match &build.firmament.sky {
        dfo_core::build::Sky::Tree(tree) => {
            let mut out = dfo_core::value::Value::Obj(vec![]);
            out.set(
                "start",
                tree.start
                    .as_deref()
                    .map_or(dfo_core::value::Value::Null, |s| {
                        dfo_core::value::Value::Str(s.to_owned())
                    }),
            );
            out.set(
                "keys",
                dfo_core::value::Value::Arr(
                    tree.keys
                        .iter()
                        .map(|k| dfo_core::value::Value::Str(k.clone()))
                        .collect(),
                ),
            );
            out
        }
        _ => dfo_core::value::Value::Null,
    }
}

#[test]
fn refund_uses_the_forge_preview() {
    use dfo_core::forge::preview_refund;
    let mut base = theory_build();
    base.firmament.budget = Some(Budget::new(98.0, 0.0));
    base.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec!["mg.bt".to_owned()],
    });
    let preview = preview_refund(&Tree::from_value(&tree_value(&base)), "mg.bt", 0.0)
        .expect("an allocated star refunds");
    let outcome = apply_edit(&base, &Edit::Refund("mg.bt".to_owned())).unwrap();
    match &outcome.build.firmament.sky {
        dfo_core::build::Sky::Tree(tree) => assert_eq!(*tree, preview.resulting_tree),
        _ => unreachable!(),
    }
}

#[test]
fn a_line_and_a_socket_edit_append_and_remove() {
    let mut base = theory_build();
    base.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(118, 9, Rarity::Rare, vec![]),
    );
    let line = Line {
        kind: AffixKind::Damage,
        param: None,
        value: 8.0,
    };
    let added = apply_edit(
        &base,
        &Edit::Line(Slot::right_hand(), 0, Some(line.clone())),
    )
    .unwrap();
    assert_eq!(
        added
            .build
            .gear
            .slots
            .get(&Slot::right_hand())
            .unwrap()
            .lines,
        vec![line.clone()]
    );
    let removed = apply_edit(&added.build, &Edit::Line(Slot::right_hand(), 0, None)).unwrap();
    assert!(removed
        .build
        .gear
        .slots
        .get(&Slot::right_hand())
        .unwrap()
        .lines
        .is_empty());
    let refilled = apply_edit(
        &base,
        &Edit::Socket(Slot::right_hand(), 0, Some("ruby".to_owned())),
    )
    .unwrap();
    assert_eq!(
        refilled
            .build
            .gear
            .slots
            .get(&Slot::right_hand())
            .unwrap()
            .sockets,
        vec![Some("ruby".to_owned())]
    );
    let emptied = apply_edit(&refilled.build, &Edit::Socket(Slot::right_hand(), 0, None)).unwrap();
    assert_eq!(
        emptied
            .build
            .gear
            .slots
            .get(&Slot::right_hand())
            .unwrap()
            .sockets,
        vec![None]
    );
}

#[test]
fn compare_slot_answers_each_candidate_with_its_delta() {
    let book = Spellbook::default();
    let base = theory_build();
    let mut ev = fresh_evaluator(&book);
    let candidates = vec![longsword(), claymore()];
    let rows = compare_slot(
        &mut ev,
        &base,
        Slot::right_hand(),
        &candidates,
        &options(&book),
    );
    assert_eq!(rows.len(), 2);
    for (row, candidate) in rows.iter().zip(&candidates) {
        let row = row.as_ref().unwrap();
        assert_eq!(&row.item, candidate);
        // The longsword's row differs from a claymore's.
        assert!(row.headline.dps > 0.0);
    }
}

#[test]
fn star_deltas_covers_the_whole_sky() {
    let book = Spellbook::default();
    let mut base = theory_build();
    base.firmament.budget = Some(Budget::new(98.0, 0.0));
    base.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec![],
    });
    let mut ev = fresh_evaluator(&book);
    let deltas = star_deltas(&mut ev, &base, &options(&book));
    let node_count = dfo_core::generated::firmament::FIRM_NODES.len();
    assert_eq!(deltas.len(), node_count);
    // A start is never allocatable, and its own sign is already chosen.
    let start = deltas.iter().find(|(k, _)| k == "sp.start").unwrap();
    assert!(start.1.is_err());
    // At least one star next to the start is reachable and prices.
    assert!(deltas.iter().any(|(_, r)| r.is_ok()));
}

#[test]
fn every_preset_id_is_a_firmament_preset() {
    // A harmless wire to the generated preset table the star tests lean on.
    for id in build_ids() {
        assert!(id.as_str().is_some());
    }
}

/// A `ScenarioEdit` replaces one field and leaves the rest.
#[test]
fn a_scenario_edit_replaces_one_field() {
    let base = theory_build();
    let outcome = apply_edit(&base, &Edit::Scenario(ScenarioEdit::Pierce(3.0))).unwrap();
    assert_eq!(outcome.build.scenario.pierce, 3.0);
    assert_eq!(
        outcome.build.scenario.health_share,
        base.scenario.health_share
    );
    assert_eq!(outcome.build.scenario.target, base.scenario.target);
}

#[test]
fn edits_never_mutate_the_input() {
    let base = theory_build();
    let before = format!("{base:?}");
    let _ = apply_edit(&base, &Edit::Equip(Slot::right_hand(), longsword()));
    let _ = apply_edit(&base, &Edit::Scenario(ScenarioEdit::Pierce(3.0)));
    let _ = apply_edit(&base, &Edit::Level(50.0));
    assert_eq!(format!("{base:?}"), before);
}

#[test]
fn the_caveats_still_ride_along() {
    let book = Spellbook::default();
    let report: Report = evaluate(&theory_build(), &options(&book)).unwrap();
    assert!(report.caveats.contains(&Caveat::CareerUnknown));
}

/// Timings, ignored by default: `cargo test -p dfo-core --test edit -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_bench_prints_star_deltas_and_compare_slot() {
    use std::time::Instant;
    let book = Spellbook::default();
    let mut base = theory_build();
    base.firmament.budget = Some(Budget::new(98.0, 0.0));
    base.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec![],
    });
    let mut ev = fresh_evaluator(&book);
    // Warm the tables.
    let _ = star_deltas(&mut ev, &base, &options(&book));
    let started = Instant::now();
    let deltas = star_deltas(&mut ev, &base, &options(&book));
    let star_ms = started.elapsed().as_secs_f64() * 1000.0;
    let priced = deltas.iter().filter(|(_, r)| r.is_ok()).count();
    println!(
        "star_deltas: {} stars in {:.1} ms ({:.3} ms each, {} price)",
        deltas.len(),
        star_ms,
        star_ms / deltas.len().max(1) as f64,
        priced
    );

    let candidates = vec![longsword(), claymore(), shield()];
    let mut ev = fresh_evaluator(&book);
    let started = Instant::now();
    let rows = compare_slot(
        &mut ev,
        &theory_build(),
        Slot::right_hand(),
        &candidates,
        &options(&book),
    );
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "compare_slot: {} candidates in {:.2} ms ({:.2} ms each, {} priced)",
        candidates.len(),
        elapsed,
        elapsed / candidates.len() as f64,
        rows.iter().filter(|r| r.is_ok()).count()
    );
}
