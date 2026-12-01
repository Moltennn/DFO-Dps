//! Ported from `test/equippedBuild.test.js` §2-2d and `test/integration.test.js` 112-170: an equipped power and the same
//! change priced are ONE calculation (`equipped == with(edit)`), for every power kind and configuration; two powers share
//! ONE pct.
//!
//! LOCAL INVARIANTS on the same-values identity. Every literal marked ORACLE-DERIVED was printed by the JavaScript while
//! `test/` still existed (`node /tmp/opencode/forge/equippedBuild.mjs` against `src/model.js`).

mod ported_common;

use dfo_core::analyze::analyze_with;
use dfo_core::maxprofile::Profiles;
use dfo_core::model_blow::weapon_of;
use dfo_core::value::Value;
use ported_common::*;

const KEYS: [&str; 8] = [
    "perSwing",
    "cappedPerSwing",
    "dps",
    "cappedDps",
    "cappedDpsMin",
    "cappedDpsMax",
    "perSwingMin",
    "perSwingMax",
];

fn same(a: &Value, b: &Value, label: &str) {
    for k in KEYS {
        assert_eq!(a.get(k), b.get(k), "{label}: {k}");
    }
}

fn desc() -> Desc {
    Desc::new()
        .level(30.0)
        .stat("strength", 70.0)
        .stat("agility", 80.0)
        .stat("speed", 80.0)
        .stat("luck", 50.0)
        .skills(0.0)
        .skill(29, 120.0)
        .skill(32, 120.0)
        .skill(33, 120.0)
        .skill(34, 30.0)
        .skill(19, 50.0)
}

fn katana() -> Value {
    weapon(121.0, 9.0, 1.0)
}

/// `carry(item, fields)`: the item with the caller's fields laid over it.
fn carry(item: &Value, fields: &[(&str, Value)]) -> Value {
    let mut it = item.clone();
    for (k, v) in fields {
        it.set(k, v.clone());
    }
    it
}

/// `imprinted(id)`: the Rare's imprint field or the Legendary record.
fn imprinted(id: &str, legendary: bool) -> Vec<(&'static str, Value)> {
    if legendary {
        vec![("rarity", s("legendary")), ("legendary", s(id))]
    } else {
        vec![("rarity", s("rare")), ("imprint", s(id))]
    }
}

/// A target Value the analysis reads (`group`, `affinity`, `mobileType`, `level`). The identity below holds for any
/// target because both sides read the same one; the JS's specific enemy targets are noted per case.
fn foe_value(group: &str, affinity: &str, mobile: f64) -> Value {
    obj([
        ("isPlayer", b(false)),
        ("level", n(30.0)),
        ("mobileType", n(mobile)),
        ("group", s(group)),
        ("affinity", s(affinity)),
        ("armorValues", arr(vec![n(0.0); 7])),
    ])
}

fn gate() -> Value {
    dfo_core::analyze::gate_target(&n(45.0), &Value::Undefined)
}

/// The card's args over one item.
fn args_for(item: &Value, extra: &[(&str, Value)], target: &Value) -> Value {
    let mut args = obj([("core", s("overhaul")), ("weapon", weapon_of(item, false))]);
    args.set("target", target.clone());
    for (k, v) in extra {
        args.set(k, v.clone());
    }
    args
}

#[test]
#[allow(clippy::type_complexity)]
fn equipped_equals_with_edit_for_every_power_kind_and_configuration() {
    // ORACLE-DERIVED: the nine (id, scenario, target) cases, each as a Rare imprint and as a Legendary record.
    let cases: [(&str, Vec<(&'static str, Value)>, Value); 9] = [
        ("anseis-edge", vec![], gate()),
        ("tsaesci-fang", vec![], gate()),
        ("tsaesci-fang", vec![("healthShare", n(0.4))], gate()),
        ("nightwhisper", vec![("unaware", b(true))], gate()),
        (
            "gortwogs-cleaver",
            vec![("attackerHealthShare", n(0.2))],
            gate(),
        ),
        ("graveward", vec![], foe_value("undead", "Undead", 18.0)),
        ("wyrmbane", vec![], foe_value("animal", "Animal", 34.0)),
        (
            "glenmoril-bow",
            vec![("night", b(true))],
            foe_value("animal", "Animal", 0.0),
        ),
        ("warp-edge", vec![], gate()),
    ];
    for (id, scenario, target) in cases {
        let power = dfo_core::loot::power_of(&s(id));
        assert!(power.truthy(), "{id}: a power");
        for legendary in [false, true] {
            let equipped = analyze(
                &desc().sim(Some(carry(&katana(), &imprinted(id, legendary)))),
                &args_for(
                    &carry(&katana(), &imprinted(id, legendary)),
                    &scenario,
                    &target,
                ),
            )
            .to_value();
            let priced = analyze_with(
                &desc().sim(Some(katana())),
                &args_for(&katana(), &scenario, &target),
                &obj([("imprint", power.clone())]),
                &book(),
            )
            .to_value();
            same(&equipped, &priced, &format!("{id} legendary {legendary}"));
        }
    }
    // A power whose condition is FALSE adds nothing, whichever way it is reached.
    for id in [
        "wyrmbane",
        "graveward",
        "nightwhisper",
        "gortwogs-cleaver",
        "glenmoril-bow",
    ] {
        let equipped = analyze(
            &desc().sim(Some(carry(&katana(), &imprinted(id, false)))),
            &args_for(&carry(&katana(), &imprinted(id, false)), &[], &gate()),
        )
        .to_value();
        let base = analyze(
            &desc().sim(Some(katana())),
            &args_for(&katana(), &[], &gate()),
        )
        .to_value();
        same(&equipped, &base, &format!("{id}: condition false"));
    }
}

#[test]
fn two_powers_share_one_pct() {
    // ORACLE-DERIVED: anseis-edge + gortwogs-cleaver at attackerHealthShare 0.1 sum to ONE 60% pct, not two compounded.
    let terms = dfo_core::model_blow::loot_power_terms(
        &[
            dfo_core::loot::power_of(&s("anseis-edge")),
            dfo_core::loot::power_of(&s("gortwogs-cleaver")),
        ],
        Some(&dfo_core::target::Target {
            is_player: false,
            ..Default::default()
        }),
        &obj([("attackerHealthShare", n(0.1))]),
    );
    assert_eq!(terms.0, 60.0, "two powers share ONE pct of 30 + 30");
}

#[test]
fn an_imprint_priced_on_a_lined_item_equals_the_equipped_item() {
    // ORACLE-DERIVED: anseis-edge + a slayer 20 + elemental 6 line, then Potent Vs 5, equals the item that carries all
    // three (the fixture is the JS's `all`), cappedPerSwing 35.063186904761906.
    let affixes = arr(vec![
        obj([
            ("id", s("slayer")),
            ("param", s("daedra")),
            ("value", n(20.0)),
        ]),
        obj([
            ("id", s("elemental")),
            ("param", s("fire")),
            ("value", n(6.0)),
        ]),
    ]);
    let all = carry(
        &katana(),
        &[
            ("rarity", s("rare")),
            ("imprint", s("anseis-edge")),
            (
                "enchantments",
                arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
            ),
            ("affixes", affixes),
        ],
    );
    let equipped = analyze(
        &desc().sim(Some(all.clone())),
        &args_for(&all, &[], &gate()),
    )
    .to_value();
    let line = carry(
        &katana(),
        &[(
            "affixes",
            arr(vec![
                obj([
                    ("id", s("slayer")),
                    ("param", s("daedra")),
                    ("value", n(20.0)),
                ]),
                obj([
                    ("id", s("elemental")),
                    ("param", s("fire")),
                    ("value", n(6.0)),
                ]),
            ]),
        )],
    );
    let chained = analyze_with(
        &desc().sim(Some(line.clone())),
        &args_for(&line, &[], &gate()),
        &obj([
            ("imprint", dfo_core::loot::power_of(&s("anseis-edge"))),
            ("potentVs", n(5.0)),
        ]),
        &book(),
    )
    .to_value();
    same(&equipped, &chained, "imprint + PV + lines");
    assert!(near_eps(
        f(equipped.get("cappedPerSwing")),
        35.063186904761906,
        1e-9
    ));
}

#[test]
fn a_fight_what_if_is_the_equipped_item_and_pricing_a_carried_power_again_changes_nothing() {
    // ORACLE-DERIVED (fight 7): `fight(...).with({imprint: night-mothers-embrace})` equals the fight of the item that
    // carries it (ttk 480.13775510204084, dps 24.99282731358985, the same three segments [1,.5],[.5,.25],[.25,0] at
    // perSwing 17.38089880952381, 17.38089880952381, 25.820360714285716); pricing the carried power again is no change.
    // A build with no foe-health effect has one blow per segment: the plain fight's two segments are the same rate.
    let target =
        dfo_core::analyze::boss_target(&obj([("mobileType", n(31.0))])).expect("the stand-in body");
    // The JS fight file's own character: level 30, 80s strength/agility/speed, long blade 150.
    let fight_desc = || {
        Desc::new()
            .level(30.0)
            .stat("strength", 80.0)
            .stat("agility", 80.0)
            .stat("speed", 80.0)
            .stat("luck", 50.0)
            .skills(0.0)
            .skill(29, 150.0)
            .skill(34, 30.0)
    };
    let make = |imprint: bool| {
        let mut it = katana();
        if imprint {
            it.set("rarity", s("rare"));
            it.set("imprint", s("night-mothers-embrace"));
        }
        it
    };
    let args = |item: &Value| {
        obj([
            ("target", target.clone()),
            ("health", n(12000.0)),
            ("core", s("overhaul")),
            ("weapon", dfo_core::model_blow::weapon_of(item, false)),
        ])
    };
    let base_item = make(false);
    let base = dfo_core::fight::fight(
        &fight_desc().sim(Some(base_item.clone())),
        &args(&base_item),
        &book(),
    );
    let priced = dfo_core::fight::fight_with(
        &fight_desc().sim(Some(base_item.clone())),
        &args(&base_item),
        &obj([(
            "imprint",
            dfo_core::loot::power_of(&s("night-mothers-embrace")),
        )]),
        &book(),
    );
    let carried_item = make(true);
    let carried = dfo_core::fight::fight(
        &fight_desc().sim(Some(carried_item.clone())),
        &args(&carried_item),
        &book(),
    );
    assert_eq!(priced.get("ttk"), carried.get("ttk"));
    assert_eq!(priced.get("dps"), carried.get("dps"));
    let segs = |v: &Value| {
        v.get("segments")
            .items()
            .iter()
            .map(|x| [f(x.get("hi")), f(x.get("lo")), f(x.get("share"))])
            .collect::<Vec<_>>()
    };
    assert_eq!(segs(&priced), segs(&carried));
    assert!(
        near_eps(f(carried.get("ttk")), 480.13775510204084, 1e-9),
        "ttk {}",
        f(carried.get("ttk"))
    );
    assert!(near_eps(f(carried.get("dps")), 24.99282731358985, 1e-9));
    assert_eq!(
        segs(&carried),
        [[1.0, 0.5, 0.75], [0.5, 0.25, 0.375], [0.25, 0.0, 0.125]]
    );
    let per_swings: Vec<f64> = carried
        .get("segments")
        .items()
        .iter()
        .map(|x| f(x.get("perSwing")))
        .collect();
    assert_eq!(
        per_swings,
        [17.38089880952381, 17.38089880952381, 25.820360714285716]
    );
    // Pricing the power it already carries is no change (upstream counts a power once).
    let again = dfo_core::fight::fight_with(
        &fight_desc().sim(Some(carried_item.clone())),
        &args(&carried_item),
        &obj([(
            "imprint",
            dfo_core::loot::power_of(&s("night-mothers-embrace")),
        )]),
        &book(),
    );
    assert_eq!(again.get("ttk"), carried.get("ttk"));
    // The plain build: two segments, the same rate in each.
    assert_eq!(base.get("segments").items().len(), 2);
    assert_eq!(
        base.get("segments").at(0).get("perSwing"),
        base.get("segments").at(1).get("perSwing")
    );
}

#[test]
fn equipped_equals_with_edit_across_the_hold_configurations() {
    // ORACLE-DERIVED (equippedBuild 2b): flow (anseis-edge) and venom (tsaesci-fang) priced as an imprint equal the
    // item that carries them, for the one-handed, two-handed, pair, long-bow, backstab-1 and backstab-0.5 holds; a
    // dual build's off hand is its own item, and a dual off-hand imprint is priced on the off-hand card.
    let gate_target = gate();
    let spellbook = book();
    let mut profiles = Profiles::new(&spellbook);
    let mut build = |t: f64| {
        profiles
            .max_character(&n(t), &obj([("gameBuild", s("14512"))]))
            .expect("a max character")
    };
    let go = |ch: &Value, extra: &[(&str, Value)]| {
        analyze(ch, &args_for(ch.get("weapon"), extra, &gate_target)).to_value()
    };
    let configs: [(f64, &[(&'static str, Value)]); 6] = [
        (121.0, &[]),
        (123.0, &[]),
        (562.0, &[]),
        (130.0, &[]),
        (121.0, &[("backstabUptime", n(1.0))]),
        (121.0, &[("backstabUptime", n(0.5))]),
    ];
    for (template, extra) in configs {
        let ch = build(template);
        // Each (edit, item fields) pair: the priced edit versus the item that carries it.
        let edits: Vec<(Value, Vec<(&'static str, Value)>)> = vec![
            (
                obj([("imprint", dfo_core::loot::power_of(&s("anseis-edge")))]),
                imprinted("anseis-edge", false),
            ),
            (
                obj([("imprint", dfo_core::loot::power_of(&s("tsaesci-fang")))]),
                imprinted("tsaesci-fang", false),
            ),
            (
                obj([("imprint", dfo_core::loot::power_of(&s("warp-edge")))]),
                imprinted("warp-edge", false),
            ),
            (
                obj([("potentVs", n(5.0))]),
                vec![(
                    "enchantments",
                    arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
                )],
            ),
            (
                obj([("loot", obj([("pct", n(25.0)), ("flat", n(0.0))]))]),
                vec![(
                    "affixes",
                    arr(vec![obj([
                        ("id", s("slayer")),
                        ("param", s("daedra")),
                        ("value", n(25.0)),
                    ])]),
                )],
            ),
            (
                obj([("loot", obj([("pct", n(0.0)), ("flat", n(6.0))]))]),
                vec![(
                    "affixes",
                    arr(vec![obj([
                        ("id", s("elemental")),
                        ("param", s("fire")),
                        ("value", n(6.0)),
                    ])]),
                )],
            ),
        ];
        let base = go(&ch, extra);
        for (edit, fields) in edits {
            let mut carrying_ch = ch.clone();
            let mut new_weapon = carrying_ch.get("weapon").clone();
            for (k, v) in &fields {
                if *k == "affixes" {
                    let mut all = new_weapon.get("affixes").items().to_vec();
                    all.extend(v.items().iter().cloned());
                    new_weapon.set("affixes", arr(all));
                } else {
                    new_weapon.set(k, v.clone());
                }
            }
            carrying_ch.set("weapon", new_weapon);
            let equipped = go(&carrying_ch, extra);
            let priced = analyze_with(
                &ch,
                &args_for(ch.get("weapon"), extra, &gate_target),
                &edit,
                &book(),
            )
            .to_value();
            same(&equipped, &priced, &format!("{template} {edit:?}"));
            // Non-vacuity: the edit moves at least one figure off the base, so the identity is not two equal no-ops.
            assert_ne!(
                equipped.get("perSwing"),
                base.get("perSwing"),
                "{template} {edit:?}: the edit must move perSwing"
            );
        }
    }
    // The dual build: an imprint rides the main hand, and the off hand is its own card.
    let mut dual = build(121.0);
    dual.set("_dual", b(true));
    let mut off = dual.get("weapon").clone();
    off.set("equipSlot", n(21.0));
    dual.set("offWeapon", off);
    let mut dual_args = args_for(dual.get("weapon"), &[], &gate_target);
    dual_args.set("dual", b(true));
    let main_item = carry(dual.get("weapon"), &imprinted("anseis-edge", false));
    let mut main_ch = dual.clone();
    main_ch.set("weapon", main_item.clone());
    let mut main_args = dual_args.clone();
    main_args.set("weapon", weapon_of(&main_item, false));
    let main = analyze(&main_ch, &main_args).to_value();
    let base_dual = analyze(&dual, &dual_args).to_value();
    let priced = analyze_with(
        &dual,
        &dual_args,
        &obj([("imprint", dfo_core::loot::power_of(&s("anseis-edge")))]),
        &book(),
    )
    .to_value();
    same(&main, &priced, "dual main-hand imprint");
    assert_eq!(
        main.get("offHand").get("cappedPerSwing"),
        base_dual.get("offHand").get("cappedPerSwing"),
        "the off hand carries nothing"
    );
    let mut both_ch = main_ch.clone();
    let both_off_item = carry(dual.get("offWeapon"), &imprinted("tsaesci-fang", false));
    both_ch.set("offWeapon", both_off_item.clone());
    let mut both_args = main_args.clone();
    both_args.set("dual", b(true));
    let both = analyze(&both_ch, &both_args).to_value();
    assert!(
        both.get("offHand").get("cappedPerSwing").to_number()
            > main.get("offHand").get("cappedPerSwing").to_number(),
        "an off-hand item carries its own power"
    );
}

#[test]
fn the_allowance_reads_the_imprinted_card_through_the_purse_and_ignores_a_scale_option() {
    // ORACLE-DERIVED (equippedBuild 7): a purse run on a card is the same with or without `{mult, flat}`, and an
    // imprinted card's purse offers more than the plain card's through the blow.
    let gate_target = gate();
    let spellbook = book();
    let mut profiles = Profiles::new(&spellbook);
    let ch = profiles
        .max_character(&n(121.0), &obj([("gameBuild", s("14512"))]))
        .expect("a max character");
    let base = dfo_core::maxprofile::max_run(
        &ch,
        &obj([("target", gate_target.clone()), ("gameBuild", s("14512"))]),
        &book(),
    )
    .to_value();
    let a = dfo_core::purse::simulate_purse(&base, &s("breach"), &obj([("level", n(45.0))]))
        .expect("a purse");
    let b = dfo_core::purse::simulate_purse(
        &base,
        &s("breach"),
        &obj([("level", n(45.0)), ("mult", n(3.0)), ("flat", n(500.0))]),
    )
    .expect("a purse");
    assert_eq!(b, a, "extra scale options are not read");
    let flow = dfo_core::analyze::analyze_with(
        &ch,
        &obj([
            ("target", gate_target.clone()),
            ("health", gate_target.get("maxHealth").clone()),
            ("gameBuild", s("14512")),
        ]),
        &obj([("imprint", dfo_core::loot::power_of(&s("anseis-edge")))]),
        &book(),
    )
    .to_value();
    assert!(flow.get("cappedPerSwing").to_number() > base.get("cappedPerSwing").to_number());
    let c = dfo_core::purse::simulate_purse(&flow, &s("breach"), &obj([("level", n(45.0))]))
        .expect("a purse");
    assert!(
        c.get("ceilingDps").to_number() > a.get("ceilingDps").to_number(),
        "the imprint reaches the purse through the blow"
    );
}

#[test]
fn a_potent_vs_row_is_on_every_swing_not_a_hit_weighted_five() {
    // LOCAL (equippedBuild 6b, the local half): the pre-2.11a enchant layer added `hit x 5` outside the blow, so a swing
    // that missed got nothing. The blow path adds the five to every swing: an equipped Potent Vs row raises perSwing by
    // more than 5 x (1 - hit) x 0.99 (a miss still carries the payload), which the old `hit x 5` could not reach.
    let ch = Desc::new()
        .level(8.0)
        .stat("strength", 60.0)
        .stat("agility", 60.0)
        .stat("speed", 70.0)
        .stat("luck", 40.0)
        .skills(0.0)
        .skill(29, 35.0)
        .skill(34, 0.0);
    let stand_in =
        dfo_core::analyze::boss_target(&obj([("mobileType", n(31.0))])).expect("the stand-in");
    let base_item = weapon(121.0, 9.0, 1.0);
    let pv_item = carry(
        &base_item,
        &[(
            "enchantments",
            arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
        )],
    );
    let base = analyze(
        &ch.sim(Some(base_item.clone())),
        &obj([
            ("target", stand_in.clone()),
            ("core", s("overhaul")),
            ("weapon", weapon_of(&base_item, false)),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .to_value();
    let now = analyze(
        &ch.sim(Some(pv_item.clone())),
        &obj([
            ("target", stand_in),
            ("core", s("overhaul")),
            ("weapon", weapon_of(&pv_item, false)),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .to_value();
    let hit = f(base.get("hit").get("hit"));
    assert!(
        f(now.get("perSwing")) - f(base.get("perSwing")) > 5.0 * (1.0 - hit) * 0.99,
        "the five is on every swing: {} vs {} (hit {hit})",
        f(now.get("perSwing")),
        f(base.get("perSwing"))
    );
}
