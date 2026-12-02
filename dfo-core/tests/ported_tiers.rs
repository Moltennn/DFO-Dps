//! Ported from `test/relayEligibility.test.js` and `test/tierCache.test.js`: the pre-trait eligibility field and the
//! batch tier cache, as local invariants.
//!
//! LOCAL INVARIANTS. `tests/blow_outcomes.rs` and `tests/simulate_fight.rs` hold the vectors; these keep the merge key
//! and the cache contract alive.

mod ported_common;

use dfo_core::blow_outcomes::{blow_fight_tier, blow_outcomes, merge_to_fight_tier};
use dfo_core::simulate_fight::{
    create_tier_cache, paired_fight_seeds, simulate_fight, simulate_fight_cached, simulate_fights,
    FightRolls,
};
use dfo_core::spells::{spells_by_index_map, Spellbook};
use ported_common::*;

fn basic() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 60.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 70.0)
        .skill(34, 40.0)
        .skill(19, 50.0)
}

#[test]
fn formula_positive_is_set_independently_of_echo_eligibility() {
    let item = weapon(121.0, 9.0, 1.0);
    let ch = basic().sim(Some(item.clone()));
    let gate = dfo_core::analyze::gate_target(&n(45.0), &obj([("health", n(2000.0))]));
    let full = blow_outcomes(
        &ch,
        &obj([
            ("target", gate),
            ("health", n(2000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
    )
    .expect("a blow tier");
    let positive: Vec<_> = full
        .outcomes
        .iter()
        .filter(|o| o.formula_positive)
        .collect();
    assert!(!positive.is_empty());
    assert!(
        positive.iter().all(|o| !o.echo_eligible),
        "no echo power: eligibility is not echo eligibility"
    );
    let tier = merge_to_fight_tier(&full);
    assert!(
        tier.outcomes
            .iter()
            .all(|o| o.formula_positive || o.blow == 0.0),
        "the fight tier keeps the gate"
    );
}

#[test]
fn a_potent_vs_miss_is_positive_pre_trait_and_not_a_hit() {
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let ch = basic().sim(Some(item.clone()));
    let gate = dfo_core::analyze::gate_target(&n(45.0), &obj([("health", n(2000.0))]));
    let full = blow_outcomes(
        &ch,
        &obj([
            ("target", gate),
            ("health", n(2000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
    )
    .expect("a blow tier");
    let misses: Vec<_> = full
        .outcomes
        .iter()
        .filter(|o| !o.hit && o.blow == 5.0)
        .collect();
    assert!(!misses.is_empty(), "the Potent Vs miss branch exists");
    assert!(
        misses.iter().all(|o| o.formula_positive),
        "the listener gate is the pre-trait formula damage"
    );
}

#[test]
fn the_fight_merge_key_cannot_collapse_different_eligibility() {
    // The JS builds the pair by hand: two outcomes identical except `formulaPositive`. So does this.
    use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
    let base = Atom {
        p: 0.5,
        direction_index: 3,
        hit: false,
        whole: true,
        ..Default::default()
    };
    let mut positive = base.clone();
    positive.formula_positive = true;
    let full = Tier {
        kind: TierKind::Full,
        hand: Hand::Main,
        cap: 0.0,
        directions: vec![s("StrikeLeft")],
        outcomes: vec![positive, base],
        total: 1.0,
        meta: obj([]),
        merged_from: None,
        carry_resolve: None,
    };
    let tier = merge_to_fight_tier(&full);
    assert_eq!(
        tier.outcomes.len(),
        2,
        "different eligibility is a different key"
    );
    assert_eq!(
        tier.outcomes.iter().filter(|o| o.formula_positive).count(),
        1
    );
    assert_eq!(tier.total, 1.0);
}

// ── tierCache.test.js ─────────────────────────────────────────────

// ORACLE-DERIVED: every literal below was printed by the JavaScript while `test/` still existed
// (`node /tmp/opencode/forge/tiers2.mjs` against `src/simulateFight.js`). The batch/standalone equality is the JS
// test's own invariant; the seed lists and the per-seed damage digests pin the port's stream to the JS's.

/// `pairedFightSeeds(n, seed)` (`src/simulateFight.js`).
fn seeds_for(count: f64, seed: f64) -> Vec<Value> {
    paired_fight_seeds(&n(count), &n(seed))
}

fn single_character() -> (Value, Value) {
    let it = weapon(121.0, 9.0, 1.0);
    (basic().sim(Some(it.clone())), it)
}

/// A CWS row per param, at an exact condition (`tierCache.test.js` `cws`).
fn cws_item(cond: f64, params: &[f64]) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    it.set(
        "enchantments",
        arr(params
            .iter()
            .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
            .collect()),
    );
    it
}

/// A plain item at an exact condition, no enchantment.
fn cond_item(cond: f64) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("maxCondition", n(1000.0));
    it.set("currentCondition", n(cond));
    it
}

fn spell_of(index: f64) -> Value {
    obj([
        ("name", s(&format!("Spell {index}"))),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        (
            "effects",
            arr(vec![obj([
                ("type", n(4.0)),
                ("subType", n(0.0)),
                ("magnitudeBaseLow", n(10.0)),
                ("magnitudeBaseHigh", n(10.0)),
                ("magnitudeLevelBase", n(0.0)),
                ("magnitudeLevelHigh", n(0.0)),
                ("magnitudePerLevel", n(1.0)),
                ("durationBase", n(0.0)),
                ("durationMod", n(0.0)),
                ("durationPerLevel", n(1.0)),
                ("chanceBase", n(0.0)),
                ("chanceMod", n(0.0)),
                ("chancePerLevel", n(1.0)),
            ])]),
        ),
    ])
}

fn two_spells() -> Spellbook {
    spells_by_index_map([spell_of(1.0), spell_of(2.0)])
}

/// `assertSameRows`: every batch row, whole, equals the standalone fight's own row. Row equality covers
/// `damageDealt`, `remainingHealth`, `blows`, `wear`, `breaks`, the segment list and the target copy - the JS test
/// compared `{ ...row }` minus the `with` closure, and a Rust row has no closure to strip.
fn assert_same_rows(batch: &Value, ch: &Value, args: &Value, seeds: &[Value], bk: &Spellbook) {
    let rows = batch.get("rows").items();
    assert_eq!(rows.len(), seeds.len(), "one row per seed");
    assert!(!rows.is_empty(), "the batch must not be empty");
    for (i, row) in rows.iter().enumerate() {
        let mut one = args.clone();
        one.set("seed", seeds[i].clone());
        let standalone = simulate_fight(ch, &one, bk).expect("a standalone fight");
        assert_eq!(
            row,
            &standalone,
            "seed {}: the cached row is the same row",
            seeds[i].to_js_string()
        );
    }
}

fn with_seeds(args: &Value, seeds: &[Value]) -> Value {
    let mut out = args.clone();
    out.set("seeds", arr(seeds.to_vec()));
    out
}

#[test]
fn a_single_weapon_batch_is_bit_identical_to_standalone_fights() {
    let (ch, it) = single_character();
    let seeds = seeds_for(8.0, 20261117.0);
    assert_eq!(
        seeds.iter().map(f).collect::<Vec<_>>(),
        [
            683840438.0,
            52623609.0,
            3509296304.0,
            1885737732.0,
            2890057000.0,
            1097261216.0,
            20225473.0,
            1343511188.0
        ],
        "the seed stream"
    );
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("trace", b(true)),
    ]);
    let batch = simulate_fights(&ch, &with_seeds(&args, &seeds), &book()).expect("a batch");
    assert_eq!(f(batch.get("health")), 40000.0);
    assert_same_rows(&batch, &ch, &args, &seeds, &book());
    // The digest covers the fields the report is built from, not just the damage total.
    assert_eq!(f(batch.get("damageDealt").get("n")), seeds.len() as f64);
    assert_eq!(f(batch.get("blows").get("n")), seeds.len() as f64);
    // A fresh cache gives the same batch: the cache is not inherited across calls.
    let again = simulate_fights(&ch, &with_seeds(&args, &seeds), &book()).expect("a batch");
    assert_eq!(batch.get("rows"), again.get("rows"));
}

#[test]
fn a_dual_schedule_with_an_unknown_off_hand_template_prices_the_main_hand_only() {
    // The sampled-fight path (`create_attack_schedule` -> `analyze`): an unknown off-hand template is no weapon, so a
    // `--dual` scenario prices the MAIN hand alone (the same documented divergence as `analyze`'s dual arm); it never
    // builds a dual schedule whose off leg would be a null weapon. The JS `paired_card` crashes on `offWeapon.weight`.
    let (ch, it) = single_character();
    let mut broken = ch.clone();
    broken.set(
        "offWeapon",
        obj([
            ("group", s("Weapons")),
            ("templateIndex", n(9999.0)),
            ("equipSlot", n(21.0)),
            ("material", n(9.0)),
        ]),
    );
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(20000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("dual", b(true)),
    ]);
    let schedule = dfo_core::simulate_fight::create_attack_schedule(&broken, &args, &book())
        .expect("a single schedule, not a refusal")
        .expect("a schedule");
    assert!(
        !schedule.assumptions.get("schedule").is_str("dual"),
        "the unknown off hand is not a dual leg: {}",
        schedule.assumptions.get("schedule").to_js_string()
    );
}

#[test]
fn a_dual_batch_and_a_durability_batch_stay_identical() {
    // T1-2: ORACLE-DERIVED seed list and per-seed damage (JS `pairedFightSeeds(8, 424242)` + `simulateFights`).
    let (ch, it) = single_character();
    let mut dual = ch.clone();
    let mut off = it.clone();
    off.set("equipSlot", n(21.0));
    dual.set("offWeapon", off.clone());
    dual.set("_dual", b(true));
    assert_eq!(f(off.get("equipSlot")), 21.0);
    let seeds = seeds_for(8.0, 424242.0);
    assert_eq!(
        seeds.iter().map(f).collect::<Vec<_>>(),
        [
            2467341412.0,
            3172520686.0,
            3993933319.0,
            3676847902.0,
            2079080307.0,
            2229919922.0,
            377001059.0,
            2047753209.0
        ],
        "the dual seed stream"
    );
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("dual", b(true)),
        ("trace", b(true)),
    ]);
    let batch = simulate_fights(&dual, &with_seeds(&args, &seeds), &book()).expect("a dual batch");
    assert_same_rows(&batch, &dual, &args, &seeds, &book());
    assert_eq!(
        batch
            .get("rows")
            .items()
            .iter()
            .map(|r| f(r.get("damageDealt")))
            .collect::<Vec<_>>(),
        [40015.0, 40006.0, 40009.0, 40006.0, 40007.0, 40018.0, 40001.0, 40002.0],
        "the JS batch's damage"
    );

    // T1-3: durability with CWS bills, and a break in every run.
    let main = cws_item(30.0, &[1.0, 2.0]);
    let ch = basic().sim(Some(main.clone()));
    let before = main.clone();
    let seeds = seeds_for(12.0, 777.0);
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ("durability", b(true)),
        ("maxBlows", n(60.0)),
        ("trace", b(true)),
    ]);
    let bk = two_spells();
    let batch = simulate_fights(&ch, &with_seeds(&args, &seeds), &bk).expect("a wear batch");
    assert_same_rows(&batch, &ch, &args, &seeds, &bk);
    let rows = batch.get("rows").items();
    assert!(
        rows.iter().any(|r| !r.get("breaks").items().is_empty()),
        "the fixture must exercise a break"
    );
    assert_eq!(
        rows.iter()
            .map(|r| r.get("breaks").items().len() as f64)
            .collect::<Vec<_>>(),
        [2.0; 12],
        "two breaks a run: the CWS bills on each row"
    );
    assert_eq!(
        rows.iter()
            .map(|r| f(r.get("damageDealt")))
            .collect::<Vec<_>>(),
        [29.0, 26.0, 32.0, 27.0, 37.0, 36.0, 21.0, 29.0, 22.0, 52.0, 8.0, 23.0],
        "the JS damage per seed"
    );
    assert_eq!(main, before, "the caller-owned item is untouched");
    assert_eq!(
        f(ch.get("weapon").get("currentCondition")),
        30.0,
        "the caller character is untouched"
    );

    // T1-4: a durability dual batch with a break (only the main wears out).
    let main = cws_item(30.0, &[1.0]);
    let off = cond_item(30.0);
    let mut ch = basic().sim(Some(main.clone()));
    let mut off_item = off.clone();
    off_item.set("equipSlot", n(21.0));
    ch.set("offWeapon", off_item);
    ch.set("_dual", b(true));
    let seeds = seeds_for(10.0, 31415.0);
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ("durability", b(true)),
        ("dual", b(true)),
        ("maxBlows", n(60.0)),
        ("trace", b(true)),
    ]);
    let bk = spells_by_index_map([spell_of(1.0)]);
    let batch = simulate_fights(&ch, &with_seeds(&args, &seeds), &bk).expect("a dual wear batch");
    assert_same_rows(&batch, &ch, &args, &seeds, &bk);
    let rows = batch.get("rows").items();
    assert!(
        rows.iter().any(|r| !r.get("breaks").items().is_empty()),
        "the fixture must exercise a break"
    );
    assert_eq!(
        rows.iter()
            .map(|r| r.get("breaks").items().len() as f64)
            .collect::<Vec<_>>(),
        [1.0; 10],
        "one main-hand break a run, the off hand outlasting"
    );
    assert_eq!(
        rows.iter()
            .map(|r| f(r.get("damageDealt")))
            .collect::<Vec<_>>(),
        [218.0, 208.0, 204.0, 205.0, 225.0, 225.0, 198.0, 228.0, 226.0, 176.0],
        "the JS damage per seed"
    );
}

#[test]
fn a_batch_cache_is_reused_across_seeds() {
    // T1-5: the cache is reusable across seeds inside one call. ORACLE-DERIVED: the JS's `cache.tiers.size` is 1
    // after the first seed and still 1 after the second, whose row is pinned below.
    let (ch, it) = single_character();
    let mut cache = create_tier_cache();
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("maxBlows", n(1.0)),
    ]);
    let mut first = args.clone();
    first.set("seed", n(1.0));
    simulate_fight_cached(&ch, &first, &book(), &mut cache, FightRolls::default())
        .expect("the first seed");
    let built = cache.cached_tiers();
    assert_eq!(built, 1, "one health segment, one hand: one table");
    let mut second = args.clone();
    second.set("seed", n(2.0));
    let second_row =
        simulate_fight_cached(&ch, &second, &book(), &mut cache, FightRolls::default())
            .expect("the second seed");
    assert_eq!(
        cache.cached_tiers(),
        built,
        "the second seed reused the table"
    );
    assert_eq!(
        [
            f(second_row.get("damageDealt")),
            f(second_row.get("blows")),
            f(second_row.get("remainingHealth")),
        ],
        [22.0, 1.0, 39978.0],
        "the JS row for seed 2"
    );
    // And `.with()` is a fresh standalone call: the edit can change the target and health a tier reads. Rust has no
    // row closure, so the equivalent is the scenario edit itself, which must also be cache-free.
    let alt = reference_foe(10.0, "weak");
    let edited = obj([
        ("target", alt),
        ("health", n(5000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("maxBlows", n(1.0)),
        ("seed", n(1.0)),
    ]);
    let direct = simulate_fight(&ch, &edited, &book()).expect("the edited fight");
    assert_ne!(direct.get("health"), second_row.get("health"));
    assert_eq!(
        [
            f(direct.get("damageDealt")),
            f(direct.get("blows")),
            f(direct.get("remainingHealth")),
        ],
        [24.0, 1.0, 4976.0],
        "the JS `.with({{target, health}})` row"
    );
    // A second batch with a changed target rebuilds its tiers and matches the standalone fights.
    let seeds6 = seeds_for(4.0, 9.0);
    let base = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
    ]);
    let first_batch = simulate_fights(&ch, &with_seeds(&base, &seeds6), &book()).expect("a batch");
    let alt = reference_foe(10.0, "weak");
    let mut alt_args = base.clone();
    alt_args.set("target", alt);
    alt_args.set("health", n(5000.0));
    let second_batch =
        simulate_fights(&ch, &with_seeds(&alt_args, &seeds6), &book()).expect("a batch");
    assert_same_rows(&second_batch, &ch, &alt_args, &seeds6, &book());
    assert_eq!(
        first_batch
            .get("rows")
            .items()
            .iter()
            .map(|r| f(r.get("damageDealt")))
            .collect::<Vec<_>>(),
        [40028.0, 40001.0, 40013.0, 40020.0]
    );
    assert_eq!(
        second_batch
            .get("rows")
            .items()
            .iter()
            .map(|r| f(r.get("damageDealt")))
            .collect::<Vec<_>>(),
        [5013.0, 5012.0, 5019.0, 5000.0],
        "the changed target rebuilds every tier"
    );
}

#[test]
fn a_batch_takes_no_caller_cache_and_every_row_is_a_plain_value() {
    // T1-7's retention is NOT observable from the Rust API: the JS test captures the private `Map` through
    // `Map.prototype.set`, while this port's cache is a private field of `simulate_fights` with no accessor after the
    // call. What the port can show is the related contract: `simulate_fights` takes no cache argument at all, a fresh
    // cache starts empty, and no row carries a cache handle. Retention itself is asserted by nothing here.
    let (ch, it) = single_character();
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(40000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
        ("maxBlows", n(1.0)),
        ("seeds", nums([1.0, 2.0])),
    ]);
    let batch = simulate_fights(&ch, &args, &book()).expect("a batch");
    assert_eq!(batch.get("rows").items().len(), 2);
    let fresh = create_tier_cache();
    assert_eq!(fresh.cached_tiers(), 0, "a new batch starts empty");
    // The rows carry no cache handle: the row is a plain object of values.
    assert!(matches!(batch.get("rows"), Arr(_)), "rows are values");
    assert!(
        matches!(batch.get("rows").at(0).get("__tierCache"), Value::Undefined),
        "no cache leaks onto a row"
    );
}

#[test]
fn a_fight_tier_is_a_pure_function_of_its_inputs() {
    // The cache's premise: two calls with the same build and scenario answer the same table.
    let (ch, it) = single_character();
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(12000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
    ]);
    let a = blow_fight_tier(&ch, &args).expect("a tier");
    let b = blow_fight_tier(&ch, &args).expect("a tier");
    assert_eq!(a.outcomes.len(), b.outcomes.len());
    assert_eq!(a.total, b.total);
    for (x, y) in a.outcomes.iter().zip(&b.outcomes) {
        assert_eq!(x.blow, y.blow);
        assert_eq!(x.p, y.p);
    }
}

#[test]
fn the_sampler_is_a_documented_cdf_with_safe_boundaries() {
    // ORACLE-DERIVED (blowOutcomes 5 "the sampler: a documented CDF mapping with safe boundaries"): the CDF is the
    // compensated prefix of the positive-probability atoms; a roll selects the first prefix STRICTLY greater than
    // roll x total, a roll of 0 selects the first atom, and a roll >= 1 is refused rather than clamped.
    use dfo_core::blow_outcomes::{create_blow_sampler, BlowError};
    let (ch, it) = single_character();
    let args = obj([
        ("target", reference_foe(30.0, "tough")),
        ("health", n(12000.0)),
        ("weapon", dfo_core::model_blow::weapon_of(&it, false)),
    ]);
    let tier = blow_fight_tier(&ch, &args).expect("a tier");
    let s = create_blow_sampler(&tier).expect("a sampler");
    // The CDF is strictly increasing over the live atoms and ends at the total.
    let cdf = s.cumulative().to_vec();
    assert!(!cdf.is_empty());
    assert!(
        cdf.windows(2).all(|w| w[1] > w[0]),
        "a strictly increasing CDF"
    );
    assert!(
        (cdf[cdf.len() - 1] - s.total).abs() < 1e-9,
        "the CDF ends at its total"
    );
    // A roll of 0 selects the first live atom; the atom is the same one `outcome_at` returns.
    let (i0, o0) = s.outcome_at(0.0).expect("roll 0");
    assert_eq!(
        i0,
        tier.outcomes
            .iter()
            .position(|a| std::ptr::eq(a, o0))
            .expect("the atom")
    );
    assert_eq!(i0, 0, "roll 0 is the first atom");
    // Each boundary sits between atoms: just below a prefix picks the lower atom, just above picks the next.
    for (k, prefix) in cdf.iter().enumerate().take(cdf.len() - 1) {
        let boundary = prefix / s.total;
        let below = s.sample((boundary - 1e-12).max(0.0)).0;
        let above = s.sample((boundary + 1e-12).min(1.0 - f64::EPSILON)).0;
        if boundary > 1e-9 && boundary < 1.0 - 1e-9 {
            assert!(below <= k, "below prefix {k}: picked {below}");
            assert!(above > k, "above prefix {k}: picked {above}");
        }
    }
    // The stream contract refuses a roll outside [0, 1).
    assert_eq!(s.outcome_at(1.0).unwrap_err(), BlowError::InvalidRoll);
    assert_eq!(s.outcome_at(-0.01).unwrap_err(), BlowError::InvalidRoll);
    assert_eq!(s.outcome_at(f64::NAN).unwrap_err(), BlowError::InvalidRoll);
}
