//! Ported from `test/procBudget.test.js` §66-200 and §243-439 (the LOCAL assertions): one DoT round is one claim (the
//! tick 555, the summed cap 600, `dotDpsMax` 120), a dual pair claims the round once, the DoT round is 5 s, the enchant
//! and ceiling bands, the Pistolet pair, the no-proc pin, the ordinary-foe totals, and the M44 alias/label split.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/procBudget.mjs` against `src/enchants.js`, `src/allowance.js`, `src/model.js`).

mod ported_common;

use dfo_core::allowance::{claim_streams, ClaimInput, Kind, Proc, DOT_ROUND_S};
use dfo_core::enchants::{enchant_dps, strike_enchantments};
use dfo_core::spells::{spells_by_index_map, Spellbook, MAGIC_ROUND_SECONDS};
use ported_common::*;

fn dot_spell(index: f64, mag: f64) -> Value {
    obj([
        ("name", s(&format!("DoT {index}"))),
        ("index", n(index)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(vec![dot_effect(1.0, mag, 10.0)])),
    ])
}

fn dot_effect(type_: f64, mag: f64, rounds: f64) -> Value {
    obj([
        ("type", n(type_)),
        ("subType", n(0.0)),
        ("magnitudeBaseLow", n(mag)),
        ("magnitudeBaseHigh", n(mag)),
        ("magnitudeLevelBase", n(0.0)),
        ("magnitudeLevelHigh", n(0.0)),
        ("magnitudePerLevel", n(1.0)),
        ("durationBase", n(rounds)),
        ("durationMod", n(0.0)),
        ("durationPerLevel", n(1.0)),
        ("chanceBase", n(0.0)),
        ("chanceMod", n(0.0)),
        ("chancePerLevel", n(1.0)),
    ])
}

fn two_dot_item() -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set(
        "enchantments",
        arr(vec![
            obj([("type", n(2.0)), ("param", n(1.0))]),
            obj([("type", n(2.0)), ("param", n(2.0))]),
        ]),
    );
    it
}

fn dot_pair() -> (Value, Value, Spellbook) {
    let mut main = weapon(121.0, 9.0, 1.0);
    main.set(
        "enchantments",
        arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
    );
    let mut off = main.clone();
    off.set("equipSlot", n(21.0));
    let mut ch = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(main.clone()));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let book = spells_by_index_map([dot_spell(1.0, 200.0)]);
    (ch, main, book)
}

/// `analyze` with an explicit spellbook (the `ported_common::analyze` reads the empty book).
fn ana(ch: &Value, args: &Value, book: &Spellbook) -> dfo_core::analyze::Analysis {
    dfo_core::analyze::analyze(ch, args, book)
}

fn dot_part(c: &dfo_core::analyze::Analysis) -> f64 {
    c.enchant_dps - c.enchant_per_swing * c.cadence.get("aps").to_number()
}

#[test]
fn one_dot_round_is_one_claim_the_summed_cap_and_the_tick() {
    // ORACLE-DERIVED: two magnitude-1000 DoT rows; one row's tick is 555 (the average 55.5% save); the summed round is
    // capped ONCE at 600, and the maximum round is 600/5 = 120.
    let item = two_dot_item();
    let ch = Desc::new()
        .level(45.0)
        .skills(40.0)
        .online(false)
        .sim(Some(item.clone()));
    let target = reference_foe(45.0, "tough");
    let book = spells_by_index_map([dot_spell(1.0, 1000.0), dot_spell(2.0, 1000.0)]);
    let cap = 12.0 * dfo_core::allowance::ref_of(45.0);
    let s = strike_enchantments(&item, &ch, &target, &obj([("level", n(45.0))]), &book);
    let tick = f(s.get("procs").at(0).get("dotTick"));
    assert_eq!(f(s.get("procs").at(0).get("index")), 1.0);
    assert_eq!(f(s.get("procs").at(1).get("index")), 2.0);
    assert_eq!(
        tick, 555.0,
        "the round of one magnitude-1000 DoT at an average 55.5% save"
    );
    assert!(
        2.0 * tick > cap,
        "the summed round is over the cap, each tick under it"
    );
    let e = enchant_dps(
        &item,
        &ch,
        &target,
        &obj([
            ("hit", n(1.0)),
            ("aps", n(1.0)),
            ("level", n(45.0)),
            ("cap", n(cap)),
        ]),
        &book,
    );
    assert_eq!(f(e.get("procDot")), 600.0, "sum-then-cap: min(1110, 600)");
    assert_eq!(f(e.get("dotDpsMax")), 120.0, "600 / 5");
    // The allowance claims the same summed round, capped once.
    let procs = [
        Proc {
            name: Some("DoT 1".into()),
            damage: 0.0,
            dot_tick: tick,
        },
        Proc {
            name: Some("DoT 2".into()),
            damage: 0.0,
            dot_tick: tick,
        },
    ];
    let streams = claim_streams(&ClaimInput {
        capped_per_swing: 100.0,
        hit: 1.0,
        aps: 1.0,
        procs: &procs,
        cap,
        with_procs: true,
    });
    let dot = streams
        .iter()
        .find(|s| s.kind == Kind::Dot)
        .expect("a dot stream");
    assert_eq!(dot.per_claim, 600.0, "sum-then-cap: min(1110, 600)");
    assert_eq!(
        f(e.get("procDot")),
        dot.per_claim,
        "the card and the allowance claim the same round"
    );
}

#[test]
fn the_dot_round_is_five_seconds_in_both_homes() {
    // ORACLE-DERIVED: DOT_ROUND_S and MAGIC_ROUND_SECONDS are both 5.
    assert_eq!(DOT_ROUND_S, MAGIC_ROUND_SECONDS);
    assert_eq!(DOT_ROUND_S, 5.0);
}

#[test]
fn a_dual_pair_claims_one_dot_round_from_one_merged_entry() {
    // ORACLE-DERIVED: the one-hand tick is 27.75; the pair's DoT part and the one hand's are the same (5.55), and the
    // allowance offers exactly one dot stream at the tick.
    let (ch, main, book) = dot_pair();
    let gate = dfo_core::analyze::gate_target(&n(30.0), &Value::Undefined);
    let single = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(main.clone()));
    let one = ana(
        &single,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ]),
        &book,
    );
    let dual = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
            ("dual", b(true)),
        ]),
        &book,
    );
    let one_tick = f(
        strike_enchantments(&main, &single, &gate, &obj([("level", n(30.0))]), &book)
            .get("procDot"),
    );
    assert!(
        near_eps(one_tick, 27.75, 1e-9),
        "the one-hand tick: {one_tick}"
    );
    assert!(
        near_eps(dot_part(&one), one_tick / DOT_ROUND_S, 1e-9),
        "one hand: the round once per 5 s; got {}",
        dot_part(&one)
    );
    assert!(
        near_eps(dot_part(&dual), dot_part(&one), 1e-9),
        "the pair claims the round once, not the two hands' rounds added"
    );
    assert!(
        near_eps(dual.enchant_dps, one.enchant_dps, 1e-9),
        "the pair's enchant DPS is the one-hand build's"
    );
    let streams = dual
        .allowance
        .as_ref()
        .expect("an allowance")
        .get("streams");
    let dots: Vec<_> = streams
        .items()
        .iter()
        .filter(|s| s.get("kind").is_str("dot"))
        .collect();
    assert_eq!(dots.len(), 1, "one dot stream, not one a hand");
    assert!(near_eps(f(dots[0].get("perClaim")), one_tick, 1e-9));

    // A DoT on the OFF hand alone: the off hand hosts the merged entry, and the round is not scaled by its 0.8 share.
    // The main hand is the item with its rows stripped, built through `weapon_of` exactly as `analyze` reads it. The host
    // hand is not numerically observable (either hand prices the same merged round), so the assertion pins that the
    // stripped main hand leaves the off hand as the sole host: its enchant dot channel is 0 and the card still prices the
    // one round. This is red if the off hand's row is lost (both hands empty -> no round).
    let mut off_only = dot_pair();
    let stripped_main = {
        let mut w = off_only.1.clone();
        w.set("enchantments", arr(vec![]));
        w
    };
    off_only.0.set("weapon", stripped_main.clone());
    let off_card = ana(
        &off_only.0,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            (
                "weapon",
                dfo_core::model_blow::weapon_of(&stripped_main, false),
            ),
            ("dual", b(true)),
        ]),
        &book,
    );
    assert!(
        near_eps(dot_part(&off_card), one_tick / DOT_ROUND_S, 1e-9),
        "the off hand hosts the one entry, unweighted: {}",
        dot_part(&off_card)
    );
    // The host is the OFF hand: the main hand's own dot channel is empty and the off hand's carries the round. This is
    // the observable the old fixture missed (it passed the row-carrying item as the main weapon while the character's
    // main had no rows, so neither hand was pinned).
    assert_eq!(off_card.enchant_dot_dps, 0.0, "the main hand hosts nothing");

    // Differing magnitudes: the card's incumbent is the main hand's, so swapping the hands changes the answer.
    let two = spells_by_index_map([dot_spell(1.0, 200.0), dot_spell(2.0, 300.0)]);
    let row_item = |param: f64| {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(param))])]),
        );
        it
    };
    let tick_of = |param: f64| {
        f(strike_enchantments(
            &row_item(param),
            &single,
            &gate,
            &obj([("level", n(30.0))]),
            &two,
        )
        .get("procDot"))
    };
    let small = tick_of(1.0);
    let big = tick_of(2.0);
    assert!(near_eps(small, 27.75, 1e-9));
    assert!(near_eps(big, 41.625, 1e-9));
    let swap = |main_param: f64, off_param: f64| {
        let m = row_item(main_param);
        let mut c = Desc::new()
            .level(30.0)
            .skills(40.0)
            .online(false)
            .sim(Some(m.clone()));
        let mut off = row_item(off_param);
        off.set("equipSlot", n(21.0));
        c.set("offWeapon", off);
        c.set("_dual", b(true));
        (c, m)
    };
    let (ch_main_big, main_big_item) = swap(2.0, 1.0);
    let main_big = ana(
        &ch_main_big,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            (
                "weapon",
                dfo_core::model_blow::weapon_of(&main_big_item, false),
            ),
            ("dual", b(true)),
        ]),
        &two,
    );
    assert!(
        near_eps(dot_part(&main_big), big / DOT_ROUND_S, 1e-9),
        "the main hand's magnitude is the entry: {}",
        dot_part(&main_big)
    );
    let (ch_off_big, off_big_item) = swap(1.0, 2.0);
    let off_big = ana(
        &ch_off_big,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            (
                "weapon",
                dfo_core::model_blow::weapon_of(&off_big_item, false),
            ),
            ("dual", b(true)),
        ]),
        &two,
    );
    assert!(
        near_eps(dot_part(&off_big), small / DOT_ROUND_S, 1e-9),
        "swapped: the other hand hosts, and its magnitude is the entry"
    );
}

#[test]
fn the_dual_band_and_the_pistolet_pair() {
    // ORACLE-DERIVED: the dual DoT pair brackets enchant and ceiling totals with no sustained band; the Pistolet pair
    // claims the merged round once (5.55) and its totalDps/totalTtk are the claim figures.
    let (ch, main, book) = dot_pair();
    let gate = dfo_core::analyze::gate_target(&n(30.0), &Value::Undefined);
    let dual = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
            ("dual", b(true)),
        ]),
        &book,
    );
    assert!(dual.enchant_dps_min <= dual.enchant_dps && dual.enchant_dps <= dual.enchant_dps_max);
    assert!(
        f(dual.to_value().get("ceilingTotalDpsMin")) <= f(dual.to_value().get("ceilingTotalDps"))
            && f(dual.to_value().get("ceilingTotalDps"))
                <= f(dual.to_value().get("ceilingTotalDpsMax"))
    );
    assert!(dual.total_dps_min.is_none());
    assert!(dual.total_dps_max.is_none());

    let gun = {
        let mut g = weapon(562.0, 4.0, 1.0);
        g.set(
            "enchantments",
            arr(vec![obj([("type", n(2.0)), ("param", n(1.0))])]),
        );
        g
    };
    let gun_ch = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(gun.clone()));
    let pair = ana(
        &gun_ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&gun, false)),
            ("pair", b(true)),
        ]),
        &book,
    );
    let gun_tick = f(
        strike_enchantments(&gun, &gun_ch, &gate, &obj([("level", n(30.0))]), &book).get("procDot"),
    );
    assert!(gun_tick > 0.0, "the fixture has a DoT round");
    assert!(near_eps(pair.enchant_dps, gun_tick / DOT_ROUND_S, 1e-9));
    assert!(
        pair.enchant_dps_min <= pair.enchant_dps && pair.enchant_dps <= pair.enchant_dps_max,
        "the pair's enchant DPS is inside its band"
    );
    assert!(
        f(pair.to_value().get("ceilingTotalDpsMin")) <= f(pair.to_value().get("ceilingTotalDps"))
            && f(pair.to_value().get("ceilingTotalDps"))
                <= f(pair.to_value().get("ceilingTotalDpsMax")),
        "the pair's ceiling total DPS is inside its band"
    );
    assert!(pair.total_dps_min.is_none() && pair.total_dps_max.is_none());
    let v = pair.to_value();
    assert_eq!(v.get("totalDps"), v.get("claimSustainedDps"));
    assert_eq!(v.get("totalTtk"), v.get("claimTotalTtk"));
}

#[test]
fn the_no_proc_pin_and_the_ordinary_foe_totals() {
    // ORACLE-DERIVED: a single-hand DoT card with no proc damage is its own DoT round; an empty book has no enchant
    // damage. An ordinary foe's totals are capped + enchant, its TTK the per-hit one.
    let (ch, main, book) = dot_pair();
    let gate = dfo_core::analyze::gate_target(&n(30.0), &Value::Undefined);
    let single = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(main.clone()));
    let one = ana(
        &single,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ]),
        &book,
    );
    assert!(
        near_eps(one.enchant_dps, dot_part(&one), 1e-9),
        "this fixture has no proc damage"
    );
    let bare = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
            ("dual", b(true)),
        ]),
        &Spellbook::default(),
    );
    assert_eq!(bare.enchant_dps, 0.0, "no enchantment, no enchant damage");

    // A pair with a (4,0) INSTANT spell and no DoT: there is no dot term, so the enchant figure is its per-blow run.
    let instant = spells_by_index_map([obj([
        ("name", s("DoT 1")),
        ("index", n(1.0)),
        ("element", n(4.0)),
        ("rangeType", n(1.0)),
        ("effects", arr(vec![dot_effect(4.0, 1000.0, 0.0)])),
    ])]);
    let instant_dual = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
            ("dual", b(true)),
        ]),
        &instant,
    );
    assert!(near_eps(dot_part(&instant_dual), 0.0, 1e-9));
    assert!(near_eps(
        instant_dual.enchant_dps,
        instant_dual.enchant_per_swing * instant_dual.cadence.get("aps").to_number(),
        1e-9
    ));

    // Ordinary foe totals: three big instant procs.
    let item = {
        let mut it = weapon(121.0, 9.0, 1.0);
        it.set(
            "enchantments",
            arr(vec![
                obj([("type", n(2.0)), ("param", n(1.0))]),
                obj([("type", n(2.0)), ("param", n(2.0))]),
                obj([("type", n(2.0)), ("param", n(3.0))]),
            ]),
        );
        it
    };
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 100.0)
        .stat("luck", 50.0)
        .skills(100.0)
        .online(false)
        .sim(Some(item.clone()));
    let instant = |index: f64| {
        obj([
            ("name", s(&format!("i{index}"))),
            ("index", n(index)),
            ("element", n(4.0)),
            ("rangeType", n(1.0)),
            ("effects", arr(vec![dot_effect(4.0, 1000.0, 0.0)])),
        ])
    };
    let book = spells_by_index_map([instant(1.0), instant(2.0), instant(3.0)]);
    let card = ana(
        &ch,
        &obj([
            ("target", reference_foe(45.0, "tough")),
            ("health", n(12000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
        &book,
    );
    assert!(card.enchant_dps > 0.0);
    assert_eq!(card.total_dps, Some(card.capped_dps + card.enchant_dps));
    let v = card.to_value();
    assert!(near_eps(
        f(v.get("totalTtk")),
        (card.health.unwrap() + card.ward) / card.total_dps.unwrap() + card.shields,
        1e-12
    ));
    assert_eq!(v.get("totalTtk"), v.get("totalTtkCapOnly"));
    assert!(near_eps(
        f(v.get("totalDpsMin")),
        card.capped_dps_min + card.enchant_dps_min,
        1e-9
    ));
    assert!(near_eps(
        f(v.get("totalDpsMax")),
        card.capped_dps_max + card.enchant_dps_max,
        1e-9
    ));
}

#[test]
fn the_ceiling_and_claim_aliases_are_the_fields_they_name() {
    // ORACLE-DERIVED (M44): ceilingTotalDps = cappedDps + enchantDps; ceilingTotalTtk = totalTtkCapOnly; claimTotalTtk =
    // allowance.ttk; claimSustainedDps = allowance.sustainedDps; the default totalDps/totalTtk are the claim figures.
    // With no allowance they are null instead of borrowing the ceiling.
    let (_ch, main, book) = dot_pair();
    let gate = dfo_core::analyze::gate_target(&n(30.0), &Value::Undefined);
    let single = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(main.clone()));
    let one = ana(
        &single,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ]),
        &book,
    );
    let v = one.to_value();
    let ceiling = f(v.get("cappedDps")) + f(v.get("enchantDps"));
    assert!(
        near_eps(f(v.get("ceilingTotalDps")), ceiling, 1e-9),
        "ceiling sums weapon and procs"
    );
    assert_eq!(v.get("ceilingTotalTtk"), v.get("totalTtkCapOnly"));
    assert_eq!(v.get("claimTotalTtk"), v.get("allowance").get("ttk"));
    assert_eq!(
        v.get("claimSustainedDps"),
        v.get("allowance").get("sustainedDps")
    );
    assert_eq!(v.get("totalDps"), v.get("claimSustainedDps"));
    assert_eq!(v.get("totalTtk"), v.get("claimTotalTtk"));

    // No allowance: the claim aliases are null.
    let plain = ana(
        &single,
        &obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", n(5000.0)),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ]),
        &book,
    )
    .to_value();
    assert!(plain.get("allowance").is_nullish());
    assert!(plain.get("claimTotalTtk").is_nullish());
    assert!(plain.get("claimSustainedDps").is_nullish());
    assert_eq!(plain.get("ceilingTotalTtk"), plain.get("totalTtkCapOnly"));
}

/// The waiver-pin build: three big instant procs at the level-45 gate.
fn heavy_procs() -> (Value, Value, Spellbook) {
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![
            obj([("type", n(2.0)), ("param", n(1.0))]),
            obj([("type", n(2.0)), ("param", n(2.0))]),
            obj([("type", n(2.0)), ("param", n(3.0))]),
        ]),
    );
    let ch = Desc::new()
        .level(45.0)
        .stat("strength", 70.0)
        .stat("agility", 60.0)
        .stat("speed", 100.0)
        .stat("luck", 50.0)
        .skills(100.0)
        .online(false)
        .sim(Some(item.clone()));
    let instant = |index: f64| {
        obj([
            ("name", s(&format!("i{index}"))),
            ("index", n(index)),
            ("element", n(4.0)),
            ("rangeType", n(1.0)),
            ("effects", arr(vec![dot_effect(4.0, 1000.0, 0.0)])),
        ])
    };
    let book = spells_by_index_map([instant(1.0), instant(2.0), instant(3.0)]);
    (ch, item, book)
}

#[test]
fn a_declared_allowance_without_a_run_has_no_total_kill_time() {
    // ORACLE-DERIVED (procBudget "declared allowance without a run"): a gate whose maxHealth is 0 still carries the
    // allowance, but no run happened, so `allowance`/`totalTtk` are null and the totals fall back to the ceiling.
    let (ch, item, book) = heavy_procs();
    let gate = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    let mut target = gate.clone();
    target.set("maxHealth", n(0.0));
    let card = ana(
        &ch,
        &obj([
            ("target", target),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
        &book,
    );
    assert!(
        card.target.get("allowance").truthy(),
        "the target carries the allowance"
    );
    assert!(card.allowance.is_none(), "no run, no allowance block");
    let v = card.to_value();
    assert!(v.get("totalTtk").is_nullish());
    assert_eq!(v.get("totalDps"), v.get("ceilingTotalDps"));
    assert_eq!(v.get("totalDpsMin"), v.get("ceilingTotalDpsMin"));
    assert_eq!(v.get("totalDpsMax"), v.get("ceilingTotalDpsMax"));
}

#[test]
fn the_ceiling_can_promise_a_kill_the_allowance_refuses() {
    // ORACLE-DERIVED (procBudget M44): the three-proc gate build's ceiling is 22.90 s, the allowance-sustained claim is
    // 75.69 s: the ceiling is shorter and more than twice as short.
    let (ch, item, book) = heavy_procs();
    let gate = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    let card = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
        &book,
    )
    .to_value();
    let ceiling = f(card.get("ceilingTotalTtk"));
    let claim = f(card.get("claimTotalTtk"));
    assert!(
        near_eps(ceiling, 22.899338161413798, 1e-6),
        "ceiling {ceiling}"
    );
    assert!(near_eps(claim, 75.69429833789175, 1e-6), "claim {claim}");
    assert!(ceiling < claim, "the ceiling promises the shorter kill");
    assert!(
        claim > ceiling * 2.0,
        "more than twice as long: not a rounding difference"
    );
}

#[test]
fn a_censored_kill_stays_null_in_the_raw_card() {
    // ORACLE-DERIVED (procBudget "a censored kill stays null"): a 1e8 HP gate never kills in the horizon, so claimTotalTtk
    // is null (no ceiling fallback), the ceiling is still finite, and the shared figures still exist.
    let (ch, item, _book) = heavy_procs();
    let gate = dfo_core::analyze::gate_target(&n(45.0), &obj([("health", n(100_000_000.0))]));
    let card = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&item, false)),
        ]),
        &dfo_core::spells::Spellbook::default(),
    )
    .to_value();
    assert!(
        card.get("allowance").truthy(),
        "the run exists, it just never kills"
    );
    assert!(
        card.get("claimTotalTtk").is_nullish(),
        "the run killed nothing"
    );
    assert!(
        f(card.get("ceilingTotalTtk")).is_finite() && f(card.get("ceilingTotalTtk")) > 0.0,
        "the ceiling still has a finite kill time"
    );
    assert!(
        card.get("totalTtk").is_nullish(),
        "no ceiling fallback for a censored kill"
    );
    assert_eq!(
        card.get("claimSustainedDps"),
        card.get("allowance").get("sustainedDps"),
        "the sustained figure exists even when the kill does not"
    );
    assert_eq!(card.get("totalDps"), card.get("claimSustainedDps"));
}

#[test]
fn the_ceiling_and_claim_aliases_hold_for_the_single_dual_pistolet_and_pin_cards() {
    // ORACLE-DERIVED (procBudget M44 "the ceiling aliases are the same numbers"): for the single-hand DoT card, the dual
    // pair, and the three-proc pin, ceilingTotalDps = cappedDps + enchantDps, ceilingTotalTtk = totalTtkCapOnly,
    // claimTotalTtk = allowance.ttk, claimSustainedDps = allowance.sustainedDps, and totalDps/totalTtk are the claim ones.
    let check = |v: &Value, name: &str| {
        let ceiling = f(v.get("cappedDps")) + f(v.get("enchantDps"));
        assert!(
            near_eps(f(v.get("ceilingTotalDps")), ceiling, 1e-9),
            "{name}: ceilingTotalDps"
        );
        assert_eq!(
            v.get("ceilingTotalTtk"),
            v.get("totalTtkCapOnly"),
            "{name}: ceilingTotalTtk"
        );
        assert_eq!(
            v.get("claimTotalTtk"),
            v.get("allowance").get("ttk"),
            "{name}: claimTotalTtk"
        );
        assert_eq!(
            v.get("claimSustainedDps"),
            v.get("allowance").get("sustainedDps"),
            "{name}: claimSustainedDps"
        );
        assert_eq!(
            v.get("totalDps"),
            v.get("claimSustainedDps"),
            "{name}: totalDps"
        );
        assert_eq!(
            v.get("totalTtk"),
            v.get("claimTotalTtk"),
            "{name}: totalTtk"
        );
    };
    let (ch, main, book) = dot_pair();
    let gate = dfo_core::analyze::gate_target(&n(30.0), &Value::Undefined);
    let single = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(false)
        .sim(Some(main.clone()));
    let one = ana(
        &single,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
        ]),
        &book,
    )
    .to_value();
    check(&one, "single-hand DoT");
    let dual = ana(
        &ch,
        &obj([
            ("target", gate.clone()),
            ("health", gate.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&main, false)),
            ("dual", b(true)),
        ]),
        &book,
    )
    .to_value();
    check(&dual, "dual DoT pair");
    let (pin_ch, pin_item, pin_book) = heavy_procs();
    let g45 = dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined);
    let pin = ana(
        &pin_ch,
        &obj([
            ("target", g45.clone()),
            ("health", g45.get("maxHealth").clone()),
            ("weapon", dfo_core::model_blow::weapon_of(&pin_item, false)),
        ]),
        &pin_book,
    )
    .to_value();
    check(&pin, "waiver pin");
    assert_eq!(
        pin.get("claimTotalTtk"),
        pin.get("totalTtk"),
        "when the allowance kills, totalTtk is the claim figure"
    );
}

#[test]
fn a_weak_fixture_can_make_the_allowance_the_shorter_figure() {
    // ORACLE-DERIVED (procBudget M44 "the gap note names its direction"): a level-45 gate at 1,000 HP on a weak theory
    // build (rawBlade 100, rawCrit 50, rawBackstab 100, no mastered skills) puts the allowance-sustained claim at
    // 20.308226383336848 s and the ceiling at 21.3770111274142 s - the CLAIM is the shorter one, so a fixed "the ceiling
    // can promise a kill" sentence would be wrong. totalTtk is the claim figure.
    let weak = dfo_core::theory::theory_character(&obj([
        ("level", n(45.0)),
        ("rawBlade", n(100.0)),
        ("rawCrit", n(50.0)),
        ("rawBackstab", n(100.0)),
        ("blade", n(121.0)),
    ]))
    .expect("the weak theory character");
    let gate = dfo_core::analyze::gate_target(&n(45.0), &obj([("health", n(1000.0))]));
    let card = ana(
        &weak,
        &obj([("target", gate), ("health", n(1000.0))]),
        &book(),
    )
    .to_value();
    let claim = f(card.get("claimTotalTtk"));
    let ceiling = f(card.get("ceilingTotalTtk"));
    assert!(near_eps(claim, 20.308226383336848, 1e-9), "claim {claim}");
    assert!(
        near_eps(ceiling, 21.3770111274142, 1e-9),
        "ceiling {ceiling}"
    );
    assert!(claim < ceiling, "the claim is the shorter figure here");
    assert_eq!(card.get("totalTtk"), card.get("claimTotalTtk"));
}

#[test]
fn without_an_allowance_the_kill_time_is_the_capped_ceiling_and_the_claim_is_null() {
    // ORACLE-DERIVED (procBudget M44 "without an allowance"): a tough reference foe (no allowance block) at 5,000 HP
    // gives totalTtk = ceilingTotalTtk = 72.94153683869717, totalDps = ceilingTotalDps, claimSustainedDps null.
    let weak = dfo_core::theory::theory_character(&obj([
        ("level", n(45.0)),
        ("rawBlade", n(100.0)),
        ("rawCrit", n(50.0)),
        ("rawBackstab", n(100.0)),
        ("blade", n(121.0)),
    ]))
    .expect("the weak theory character");
    let card = ana(
        &weak,
        &obj([
            ("target", reference_foe(45.0, "tough")),
            ("health", n(5000.0)),
        ]),
        &book(),
    )
    .to_value();
    assert!(card.get("allowance").is_nullish());
    assert!(near_eps(f(card.get("totalTtk")), 72.94153683869717, 1e-9));
    assert_eq!(card.get("totalTtk"), card.get("ceilingTotalTtk"));
    assert_eq!(card.get("totalDps"), card.get("ceilingTotalDps"));
    assert!(card.get("claimSustainedDps").is_nullish());
}
