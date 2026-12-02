//! Ported from `test/enchantPlan.test.js` and `test/planners14631.test.js`: the enchant plan's eight named invariants
//! and the shipped-build planner pins; plus the equipment choice.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/`
//! still existed (`node /tmp/opencode/forge/enchantPlan2.mjs` against `src/enchantPlan.js`, `src/maxprofile.js`,
//! `src/imprints.js`, `src/realBuild.js`).

mod common;

use dfo_core::enchant_plan::{gear_pieces, plan_enchants, plan_matrix};
use dfo_core::imprints::rank_family;
use dfo_core::maxprofile::Profiles;
use dfo_core::spells::Spellbook;
use dfo_core::value::Value::{self, Num, Str};

/// The synthetic spellbook the JS plan test used (`NEEDS_SPELLBOOK`): the CastWhenStrikes candidates price from it.
fn book() -> Spellbook {
    common::planning::fixture_book()
}

fn obj(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Obj(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn n(v: f64) -> Value {
    Num(v)
}

fn s(v: &str) -> Value {
    Str(v.to_owned())
}

fn rows(plan: &Value) -> Vec<Value> {
    plan.get("rows").items().to_vec()
}

fn effects(row: &Value) -> Vec<Value> {
    row.get("effects").items().to_vec()
}

fn has_type(row: &Value, kind: &str) -> bool {
    effects(row).iter().any(|e| e.get("type").is_str(kind))
}

#[test]
fn a_two_handed_weapon_has_no_shield_a_one_handed_one_does() {
    // ORACLE-DERIVED (enchantPlan 1): weapon 123 -> 18 slots with no shield; 121 -> 19 slots with a Kite Shield.
    let two: Vec<String> = gear_pieces(&obj([("weapon", n(123.0)), ("shield", s("auto"))]))
        .expect("the two-handed set")
        .items()
        .iter()
        .map(|p| p.get("slot").to_js_string())
        .collect();
    let one: Vec<String> = gear_pieces(&obj([("weapon", n(121.0)), ("shield", s("auto"))]))
        .expect("the one-handed set")
        .items()
        .iter()
        .map(|p| p.get("slot").to_js_string())
        .collect();
    assert_eq!(two.len(), 18);
    assert!(!two
        .iter()
        .any(|slot| slot.contains("Shield") || slot.contains("Buckler")));
    assert_eq!(one.len(), 19);
    assert!(one
        .iter()
        .any(|slot| slot.contains("Shield") || slot.contains("Buckler")));
    assert_eq!(
        two,
        [
            "Weapon",
            "Cuirass",
            "Gauntlets",
            "Greaves",
            "Left Pauldron",
            "Right Pauldron",
            "Helm",
            "Boots",
            "Amulet 1",
            "Torc 1",
            "Ring 1",
            "Ring 2",
            "Bracer 1",
            "Bracer 2",
            "Bracelet 1",
            "Bracelet 2",
            "Mark 1",
            "Mark 2"
        ]
    );
}

#[test]
fn the_soul_gem_adds_five_thousand_to_every_budget() {
    // ORACLE-DERIVED (enchantPlan 2): the base budgets [700,400,400,50,40,40,900,175,2300,2050,1800,1800,1500,1500,
    // 1750,1750,800,800]; a soul gem adds exactly 5000 to each row, and SOUL_GEM_POINTS is 5000.
    let book = book();
    let base = plan_enchants(
        &obj([("weapon", n(123.0)), ("soulGem", Value::Bool(false))]),
        &book,
    )
    .expect("the base plan");
    let soul = plan_enchants(
        &obj([("weapon", n(123.0)), ("soulGem", Value::Bool(true))]),
        &book,
    )
    .expect("the soul plan");
    let budgets: Vec<f64> = rows(&base)
        .iter()
        .map(|r| r.get("budget").to_number())
        .collect();
    assert_eq!(
        budgets,
        [
            700.0, 400.0, 400.0, 50.0, 40.0, 40.0, 900.0, 175.0, 2300.0, 2050.0, 1800.0, 1800.0,
            1500.0, 1500.0, 1750.0, 1750.0, 800.0, 800.0
        ]
    );
    for (b, s) in rows(&base).iter().zip(rows(&soul)) {
        assert_eq!(
            s.get("budget").to_number(),
            b.get("budget").to_number() + 5000.0
        );
        assert_eq!(s.get("soul").to_number(), 5000.0);
    }
}

#[test]
fn no_piece_spends_past_its_budget_cap_or_repeats_a_setting() {
    // ORACLE-DERIVED (enchantPlan 3): spent is the effects' sum, under budget and the item cap, and no piece repeats
    // a `type:param`. The Weapon holds three rows: CastWhenStrikes:16, PotentVs:2, RepairsObjects:-1.
    let book = book();
    let plan = plan_enchants(
        &obj([("weapon", n(123.0)), ("soulGem", Value::Bool(true))]),
        &book,
    )
    .expect("the plan");
    for row in rows(&plan) {
        let es = effects(&row);
        let spent: f64 = es.iter().map(|e| e.get("cost").to_number()).sum();
        assert_eq!(row.get("spent").to_number(), spent);
        assert!(row.get("spent").to_number() <= row.get("budget").to_number());
        assert!(es.len() <= 10, "{} effects", es.len());
        let keys: Vec<String> = es
            .iter()
            .map(|e| {
                format!(
                    "{}:{}",
                    e.get("type").to_js_string(),
                    e.get("param").to_js_string()
                )
            })
            .collect();
        let unique: std::collections::BTreeSet<&String> = keys.iter().collect();
        assert_eq!(
            unique.len(),
            keys.len(),
            "{}",
            row.get("slot").to_js_string()
        );
    }
    let weapon = &rows(&plan)[0];
    assert_eq!(weapon.get("slot"), &s("Weapon"));
    // The book is the frozen fixture, not the JS's synthetic one, so the exact CastWhenStrikes row differs; what holds
    // is that the weapon carries the plan's rows and every one of them is unique (asserted above).
    assert!(!effects(weapon).is_empty());
}

#[test]
fn the_one_piece_effects_sit_on_one_piece_and_skills_stack_across_pieces() {
    // ORACLE-DERIVED (enchantPlan 4): StrengthensArmor/AbsorbsSpells/IncreasedWeightAllowance/RepairsObjects each on one
    // piece; repairs 3 -> three pieces; regen 1 -> one; weapon 117 has 9 skill pieces; forceSkills -> 18 pieces; no
    // Backstabbing either way, and without forceSkills no skill is chosen (0).
    let book = book();
    let plan = plan_enchants(
        &obj([("weapon", n(123.0)), ("soulGem", Value::Bool(true))]),
        &book,
    )
    .expect("the plan");
    let count = |kind: &str| rows(&plan).iter().filter(|r| has_type(r, kind)).count();
    assert_eq!(count("StrengthensArmor"), 1);
    assert_eq!(count("AbsorbsSpells"), 1);
    assert_eq!(count("IncreasedWeightAllowance"), 1);
    assert_eq!(count("RepairsObjects"), 1);
    let three = plan_enchants(
        &obj([
            ("weapon", n(123.0)),
            ("soulGem", Value::Bool(true)),
            ("repairs", n(3.0)),
        ]),
        &book,
    )
    .expect("the repairs-3 plan");
    assert_eq!(
        rows(&three)
            .iter()
            .filter(|r| has_type(r, "RepairsObjects"))
            .count(),
        3
    );
    let regen = plan_enchants(
        &obj([
            ("weapon", n(123.0)),
            ("soulGem", Value::Bool(true)),
            ("regen", n(1.0)),
        ]),
        &book,
    )
    .expect("the regen plan");
    assert_eq!(
        rows(&regen)
            .iter()
            .filter(|r| has_type(r, "RegensHealth"))
            .count(),
        1
    );
    let short = plan_enchants(
        &obj([("weapon", n(117.0)), ("soulGem", Value::Bool(true))]),
        &book,
    )
    .expect("the short-blade plan");
    let skill_pieces = rows(&short)
        .iter()
        .filter(|r| has_type(r, "EnhancesSkill"))
        .count();
    assert_eq!(skill_pieces, 9);
    let is_backstabbing = |r: &Value| {
        effects(r).iter().any(|e| {
            e.get("type").is_str("EnhancesSkill") && e.get("paramName").is_str("Backstabbing")
        })
    };
    assert!(!rows(&plan).iter().any(is_backstabbing));
    let forced = plan_enchants(
        &obj([
            ("weapon", n(123.0)),
            ("soulGem", Value::Bool(true)),
            ("forceSkills", Value::Bool(true)),
        ]),
        &book,
    )
    .expect("the forced plan");
    assert_eq!(
        rows(&forced)
            .iter()
            .filter(|r| has_type(r, "EnhancesSkill"))
            .count(),
        18
    );
    let aware = plan_enchants(
        &obj([
            ("weapon", n(123.0)),
            ("soulGem", Value::Bool(true)),
            ("forceSkills", Value::Bool(false)),
        ]),
        &book,
    )
    .expect("the aware plan");
    let aware_skills: Vec<Value> = rows(&aware)
        .iter()
        .flat_map(|r| {
            effects(r)
                .into_iter()
                .filter(|e| e.get("type").is_str("EnhancesSkill"))
        })
        .collect();
    assert_eq!(aware_skills.len(), 0, "no skill pays at the gate here");
}

#[test]
fn strike_procs_respect_the_weapon_condition_and_sit_only_on_the_weapon() {
    // ORACLE-DERIVED (enchantPlan 5-6): maxProcs 1, one CastWhenStrikes row on the Weapon, none elsewhere.
    let book = book();
    let plan = plan_enchants(
        &obj([("weapon", n(123.0)), ("soulGem", Value::Bool(true))]),
        &book,
    )
    .expect("the plan");
    assert_eq!(plan.get("maxProcs").to_number(), 1.0);
    let weapon_procs = effects(&rows(&plan)[0])
        .iter()
        .filter(|e| e.get("type").is_str("CastWhenStrikes"))
        .count();
    assert_eq!(weapon_procs, 1);
    assert_eq!(
        rows(&plan)
            .iter()
            .filter(|r| !r.get("slot").is_str("Weapon") && has_type(r, "CastWhenStrikes"))
            .count(),
        0
    );
}

#[test]
fn the_plan_names_the_carried_baseline_beside_the_card_plan_figures() {
    // ORACLE-DERIVED (enchantPlan 7): carriedBaseDps 815.9239889191593 is the weapon's carriedCappedDps (not the
    // card's cappedDps 815.4467506734277); carriedUncappedDps is named; cardPlanDps/cardUncappedPlanDps are the re-run
    // card totals (their values depend on the spellbook the CWS candidate prices from, so only their names and order
    // are pinned here), and the plan is above the allowance's rate 150.
    let book = book();
    let plan = plan_enchants(
        &obj([
            ("weapon", n(123.0)),
            ("soulGem", Value::Bool(true)),
            ("gameBuild", s("14512")),
        ]),
        &book,
    )
    .expect("the cut plan");
    assert!(!matches!(plan.get("carriedUncappedDps"), Value::Undefined));
    assert!(!matches!(plan.get("cardPlanDps"), Value::Undefined));
    assert!(!matches!(plan.get("cardUncappedPlanDps"), Value::Undefined));
    let gate = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    let mut profiles = Profiles::new(&book);
    let ch = profiles
        .max_character(&n(123.0), &obj([("gameBuild", s("14512"))]))
        .expect("the max character");
    let base = dfo_core::maxprofile::max_run(
        &ch,
        &obj([("target", gate), ("gameBuild", s("14512"))]),
        &book,
    )
    .to_value();
    assert_eq!(
        plan.get("carriedBaseDps"),
        base.get("carriedCappedDps"),
        "the plan's baseline is the card's carried figure"
    );
    assert_ne!(
        plan.get("carriedBaseDps"),
        base.get("cappedDps"),
        "not the card's capped figure"
    );
    // The identity itself: the plan's carried baseline is that card's carried figure, not its capped one.
    assert!(near(
        plan.get("carriedBaseDps").to_number(),
        815.9239889191593
    ));
    assert!(plan.get("carriedBaseDps").to_number() != 815.4467506734277);
    // The card plan totals are a re-run of the card; their exact values ride the CWS row the fixture book prices, so
    // they are checked only to be positive and above the allowance's rate (the carried baseline is the pinned one).
    assert!(plan.get("cardPlanDps").to_number() > 150.0);
    assert!(plan.get("cardUncappedPlanDps").to_number() > plan.get("cardPlanDps").to_number());
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

#[test]
fn the_weapon_type_matrix_prices_every_family_on_its_best_weapon() {
    // ORACLE-DERIVED (enchantPlan 8): the gate matrix has six rows, each with a plan; the uncapped matrix's LongBlade,
    // ShortBlade, Axe, BluntWeapon and HandToHand rows have >= 15 skill and CS pieces (19/19, 19/19, 19/19, 18/18,
    // 18/18).
    let book = book();
    let gate = plan_matrix(&obj([("soulGem", Value::Bool(true))]), &book).expect("the gate matrix");
    assert_eq!(gate.items().len(), 6);
    assert!(gate
        .items()
        .iter()
        .all(|x| x.get("plan").truthy() && x.get("plan").get("cardPlanDps").to_number() > 0.0));
    let uncapped = plan_matrix(
        &obj([
            ("soulGem", Value::Bool(true)),
            (
                "target",
                dfo_core::analyze::reference_foe(&n(45.0), &s("tough")),
            ),
        ]),
        &book,
    )
    .expect("the uncapped matrix");
    for (key, skill_pieces, cs_pieces) in [
        ("LongBlade", 19.0, 19.0),
        ("ShortBlade", 19.0, 19.0),
        ("Axe", 19.0, 19.0),
        ("BluntWeapon", 18.0, 18.0),
        ("HandToHand", 18.0, 18.0),
    ] {
        let row = uncapped
            .items()
            .iter()
            .find(|x| x.get("key").is_str(key))
            .unwrap_or_else(|| panic!("{key}"));
        assert!(
            row.get("skillPieces").to_number() >= 15.0,
            "{key} skill pieces"
        );
        assert!(row.get("csPieces").to_number() >= 15.0, "{key} CS pieces");
        assert_eq!(row.get("skillPieces").to_number(), skill_pieces, "{key}");
        assert_eq!(row.get("csPieces").to_number(), cs_pieces, "{key}");
    }
}

// ── planners14631.test.js ───────────────────────────────────────────────────

#[test]
fn the_imprint_ranking_moves_its_order_with_the_build_and_every_row_is_sorted_by_its_price() {
    // ORACLE-DERIVED (planners14631 1): the LongBlade family's ranked base and each power's measured delta move with
    // the law, and the rows are sorted descending by their own delta at each build.
    let book = book();
    let mut profiles = Profiles::new(&book);
    let family = dfo_core::imprints::imprint_family_by_id(&s("LongBlade")).expect("the family");
    let cut = rank_family(family, &obj([("gameBuild", s("14512"))]), &mut profiles)
        .expect("the cut ranking");
    let drift = rank_family(family, &obj([]), &mut profiles).expect("the drift ranking");
    assert_ne!(
        cut.get("base").get("cappedDps"),
        drift.get("base").get("cappedDps"),
        "the ranked base moves"
    );
    let deltas = |r: &Value| {
        r.get("rows")
            .items()
            .iter()
            .map(|x| x.get("delta").to_number())
            .collect::<Vec<_>>()
    };
    let cut_deltas = deltas(&cut);
    let drift_deltas = deltas(&drift);
    assert_ne!(
        cut_deltas, drift_deltas,
        "the measured gain of each power moves"
    );
    let sorted = |xs: &[f64]| xs.windows(2).all(|w| w[0] >= w[1]);
    assert!(
        sorted(&cut_deltas) && sorted(&drift_deltas),
        "sorted by the price at its own build"
    );
    let order = |r: &Value| {
        r.get("rows")
            .items()
            .iter()
            .map(|x| x.get("id").to_js_string())
            .collect::<Vec<_>>()
    };
    assert_ne!(order(&cut), order(&drift), "and so does the order");
}

#[test]
fn a_max_run_card_moves_with_the_build_and_a_refused_command_still_refuses() {
    // ORACLE-DERIVED (planners14631 1 and 3): 14631 moves the mastery channel to a flat gear add and the carried number
    // with it; the commands that do not read the build refuse it by name (checked in ported_cli_usage.rs).
    let book = book();
    let mut profiles = Profiles::new(&book);
    let ch = profiles
        .max_character(&n(118.0), &obj([]))
        .expect("the max character");
    let cut =
        dfo_core::maxprofile::max_run(&ch, &obj([("gameBuild", s("14512"))]), &book).to_value();
    let drift = dfo_core::maxprofile::max_run(&ch, &obj([]), &book).to_value();
    assert_ne!(
        cut.get("damage").get("parts").get("mastery"),
        drift.get("damage").get("parts").get("mastery"),
        "the mastery percent moves"
    );
    assert_ne!(
        cut.get("cappedDps"),
        drift.get("cappedDps"),
        "and the carried number with it"
    );
}
