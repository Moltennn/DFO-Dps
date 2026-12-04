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
use dfo_core::evaluate::{compare, evaluate, Caveat, EvalOptions, Evaluator, Options, Report};
use dfo_core::firmament_law::Tree;
use dfo_core::forge::{preview_allocate, preview_equip_main_hand, Budget};
use dfo_core::scenario::{GameBuild, ScenarioSpec};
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
        sidebar: false,
        sampled: None,
    }
}

fn eval_options() -> EvalOptions {
    EvalOptions {
        sidebar: false,
        sampled: None,
    }
}

fn fresh_evaluator(book: &Spellbook) -> Evaluator {
    Evaluator::new(book.clone())
}

fn longsword() -> ItemSpec {
    ItemSpec {
        condition: Some((100.0, 100.0)),
        ..ItemSpec::minted(118, 9, Rarity::Common, vec![])
    }
}

fn claymore() -> ItemSpec {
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

fn tree_build() -> Build {
    let mut build = theory_build();
    build.firmament.budget = Some(Budget::new(98.0, 0.0));
    build.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec![],
    });
    build
}

#[test]
fn what_if_matches_evaluate_for_every_edit_arm() {
    let book = Spellbook::default();
    // One base per arm, plus the edit. Every arm appears exactly once.
    let mut with_line = theory_build();
    with_line.gear.slots.insert(
        Slot::right_hand(),
        ItemSpec::minted(118, 9, Rarity::Rare, vec![]),
    );
    let mut with_renown = tree_build();
    with_renown.character.renown = Some(20.0);
    with_renown.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec!["mg.bt".to_owned()],
    });

    let cases: Vec<(Build, Edit)> = vec![
        (theory_build(), Edit::Stat(0, 120.0)),
        (theory_build(), Edit::Skill(29, 220.0)),
        (theory_build(), Edit::Level(40.0)),
        (theory_build(), Edit::Race(dfo_core::build::RaceId(5))),
        (theory_build(), Edit::Path(Some("blademaster".to_owned()))),
        (theory_build(), Edit::Equip(Slot::right_hand(), longsword())),
        (theory_build(), Edit::Unequip(Slot::right_hand())),
        (
            with_line,
            Edit::Line(
                Slot::right_hand(),
                0,
                Some(Line {
                    kind: AffixKind::Damage,
                    param: None,
                    value: 8.0,
                }),
            ),
        ),
        (
            theory_build(),
            Edit::Socket(Slot::right_hand(), 0, Some("ruby".to_owned())),
        ),
        (tree_build(), Edit::Allocate("mg.bt".to_owned())),
        (with_renown, Edit::Refund("mg.bt".to_owned())),
        (
            theory_build(),
            Edit::Tree(Tree {
                start: Some("sp.start".to_owned()),
                keys: vec!["mg.bt".to_owned()],
            }),
        ),
        (theory_build(), Edit::Scenario(ScenarioEdit::Pierce(3.0))),
        (theory_build(), Edit::GameBuild(GameBuild::B14512)),
        (
            theory_build(),
            Edit::Batch(vec![Edit::Level(40.0), Edit::Stat(0, 110.0)]),
        ),
    ];
    assert_eq!(cases.len(), 15, "one case per Edit variant");

    let mut ev = fresh_evaluator(&book);
    for (base, edit) in &cases {
        let (report, delta) = what_if(&mut ev, base, edit, &eval_options())
            .unwrap_or_else(|fault| panic!("{edit:?}: {fault:?}"));
        let outcome = apply_edit(base, edit).expect("the edit applies");
        let direct = evaluate(&outcome.build, &options(&book)).expect("the edited build prices");
        assert_eq!(report.headline.dps, direct.headline.dps, "{edit:?}");
        assert_eq!(report.raw, direct.raw, "{edit:?}");
        assert!(delta.is_some(), "{edit:?}");
    }
}

#[test]
fn what_if_prices_the_edit_even_on_an_invalid_base() {
    let book = Spellbook::default();
    let mut invalid = theory_build();
    invalid.character.level = 0.0; // validate refuses the base
    let mut ev = fresh_evaluator(&book);
    let (report, delta) = what_if(&mut ev, &invalid, &Edit::Level(45.0), &eval_options())
        .expect("the edited build prices");
    assert!(report.headline.dps > 0.0);
    assert!(delta.is_none(), "an invalid base has no delta");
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
    let (_report, delta) = what_if(&mut ev, &base, &Edit::Stat(0, 130.0), &eval_options()).unwrap();
    for row in delta.as_ref().unwrap() {
        assert_eq!(row.abs, row.b - row.a);
        if row.a != 0.0 {
            assert_eq!(row.pct, Some((row.b - row.a) / row.a * 100.0));
        }
    }
}

/// Review parity: a main-hand `Equip`'s displaced pieces equal `preview_equip_main_hand`'s, in the wear's
/// order, and every hand matches.
#[test]
fn main_hand_displacement_matches_the_forge_preview() {
    let mut base = theory_build();
    base.gear.slots.insert(Slot::left_hand(), longsword());
    let ch = dfo_core::build::to_character(&base).unwrap();
    for candidate in [longsword(), claymore()] {
        let item_value = candidate.mint().unwrap();
        let preview = preview_equip_main_hand(&ch, &item_value).unwrap();
        let outcome =
            apply_edit(&base, &Edit::Equip(Slot::right_hand(), candidate.clone())).unwrap();
        // Same count, same order, same piece at each index.
        assert_eq!(preview.displaced.len(), outcome.displaced.len());
        for (i, (_, displaced)) in outcome.displaced.iter().enumerate() {
            let want = &preview.displaced[i];
            assert_eq!(
                want.get("templateIndex").to_number(),
                f64::from(displaced.template),
                "displaced #{i} template"
            );
            assert_eq!(
                want.get("material").to_number(),
                f64::from(displaced.material),
                "displaced #{i} material"
            );
        }
        // Every hand the preview leaves is the edited build's hand.
        let mut preview_hands: Vec<(i64, i64)> = preview
            .character
            .get("worn")
            .items()
            .iter()
            .filter_map(|worn| {
                let slot = worn.get("equipSlot").to_number();
                (slot == 19.0 || slot == 21.0)
                    .then_some((slot as i64, worn.get("templateIndex").to_number() as i64))
            })
            .collect();
        let mut edited_hands: Vec<(i64, i64)> = [Slot::right_hand(), Slot::left_hand()]
            .iter()
            .filter_map(|slot| {
                outcome
                    .build
                    .gear
                    .slots
                    .get(slot)
                    .map(|item| (i64::from(slot.0), i64::from(item.template)))
            })
            .collect();
        preview_hands.sort_unstable();
        edited_hands.sort_unstable();
        assert_eq!(preview_hands, edited_hands, "{candidate:?}");
        assert_eq!(
            outcome.build.gear.slots.get(&Slot::right_hand()),
            Some(&candidate)
        );
    }
}

#[test]
fn equip_a_two_hander_takes_the_off_hand() {
    let base = theory_build();
    let both = apply_edit(
        &base,
        &Edit::Batch(vec![
            Edit::Equip(Slot::right_hand(), longsword()),
            Edit::Equip(Slot::left_hand(), longsword()),
        ]),
    )
    .unwrap();
    assert!(both.build.gear.slots.contains_key(&Slot::left_hand()));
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
    let fault =
        apply_edit(&theory_build(), &Edit::Equip(Slot::right_hand(), shield())).unwrap_err();
    assert!(matches!(fault, EditFault::HandLaw(_)), "{fault:?}");
}

#[test]
fn a_minted_piece_failing_the_strict_spec_is_refused_by_the_edit() {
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
    let base = tree_build();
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

fn tree_value(build: &Build) -> dfo_core::value::Value {
    use dfo_core::value::Value;
    match &build.firmament.sky {
        dfo_core::build::Sky::Tree(tree) => {
            let mut out = Value::Obj(vec![]);
            out.set(
                "start",
                tree.start
                    .as_deref()
                    .map_or(Value::Null, |s| Value::Str(s.to_owned())),
            );
            out.set(
                "keys",
                Value::Arr(tree.keys.iter().map(|k| Value::Str(k.clone())).collect()),
            );
            out
        }
        _ => Value::Null,
    }
}

#[test]
fn refund_uses_the_forge_preview() {
    use dfo_core::forge::preview_refund;
    let mut base = tree_build();
    base.character.renown = Some(0.0);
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
fn refund_without_renown_is_refused() {
    let mut base = tree_build();
    base.character.renown = None;
    base.firmament.sky = dfo_core::build::Sky::Tree(Tree {
        start: Some("sp.start".to_owned()),
        keys: vec!["mg.bt".to_owned()],
    });
    let fault = apply_edit(&base, &Edit::Refund("mg.bt".to_owned())).unwrap_err();
    assert_eq!(fault, EditFault::RenownUnknown);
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
        &eval_options(),
    );
    assert_eq!(rows.len(), 2);
    for (row, candidate) in rows.iter().zip(&candidates) {
        let row = row.as_ref().unwrap();
        assert_eq!(&row.item, candidate);
        assert!(row.headline.dps > 0.0);
        assert!(row.delta.is_some());
    }
}

#[test]
fn star_deltas_covers_the_whole_sky() {
    let book = Spellbook::default();
    let base = tree_build();
    let mut ev = fresh_evaluator(&book);
    let deltas = star_deltas(&mut ev, &base, &eval_options()).expect("the base prices");
    let node_count = dfo_core::generated::firmament::FIRM_NODES.len();
    assert_eq!(deltas.len(), node_count);
    let start = deltas.iter().find(|(k, _)| k == "sp.start").unwrap();
    assert!(start.1.is_err());
    assert!(deltas.iter().any(|(_, r)| r.is_ok()));
}

#[test]
fn star_deltas_does_not_evict_the_caller_memo() {
    let book = Spellbook::default();
    let base = tree_build();
    let mut ev = fresh_evaluator(&book);
    ev.evaluate(&base, &eval_options()).unwrap();
    let cached_before = ev.cached_reports();
    let _ = star_deltas(&mut ev, &base, &eval_options()).unwrap();
    assert_eq!(
        ev.cached_reports(),
        cached_before,
        "the scratch evaluator holds the ~500 star builds"
    );
}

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
    let _ = apply_edit(&base, &Edit::Level(40.0));
    assert_eq!(format!("{base:?}"), before);
}

#[test]
fn the_caveats_still_ride_along() {
    let book = Spellbook::default();
    let report: Report = evaluate(&theory_build(), &options(&book)).unwrap();
    // A theory build carries its career; a build without one carries the `CareerUnknown` caveat.
    assert!(!report.caveats.contains(&Caveat::CareerUnknown));
    let mut no_career = theory_build();
    no_career.character.career = None;
    let report = evaluate(&no_career, &options(&book)).unwrap();
    assert!(report.caveats.contains(&Caveat::CareerUnknown));
}

#[test]
fn what_if_returns_a_shared_report() {
    let book = Spellbook::default();
    let mut ev = fresh_evaluator(&book);
    let (report, _delta) = what_if(
        &mut ev,
        &theory_build(),
        &Edit::Level(40.0),
        &eval_options(),
    )
    .unwrap();
    let _: Arc<Report> = report;
}

/// Timings, ignored by default: `cargo test -p dfo-core --test edit -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_bench_prints_star_deltas_and_compare_slot() {
    use std::time::Instant;
    let book = Spellbook::default();
    let base = tree_build();
    let mut ev = fresh_evaluator(&book);
    let _ = star_deltas(&mut ev, &base, &eval_options());
    let started = Instant::now();
    let deltas = star_deltas(&mut ev, &base, &eval_options()).unwrap();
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
        &eval_options(),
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
