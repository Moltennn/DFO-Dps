//! Ported from `test/enchants.test.js` and `test/realBuild.test.js`: the enchantment channels and the real-loadout
//! universe, as local invariants.
//!
//! LOCAL INVARIANTS. `tests/imprints.rs`, `tests/planner_mutants.rs` and `tests/real_build.rs` hold the parity vectors;
//! these keep the named assertions. The Cast When Strikes pricing cases need a spell record in the book, which the
//! synthetic spellbook supplies at run time — those are covered by the CWS vectors (`tests/cws.rs`) instead.

mod ported_common;

use dfo_core::enchants::{enchant_dps, strike_enchantments};
use dfo_core::save::rebuild_enchant_mods;
use ported_common::*;

#[test]
fn enhances_skill_is_fifteen_per_row_on_top_of_the_softcap() {
    let items = arr(vec![obj([(
        "enchantments",
        arr(vec![
            obj([("type", n(10.0)), ("param", n(29.0))]),
            obj([("type", n(10.0)), ("param", n(29.0))]),
        ]),
    )])]);
    let mods = rebuild_enchant_mods(&items);
    assert_eq!(f(mods.get("skillMods").get("29")), 30.0);
}

#[test]
fn potent_vs_is_a_flat_five_on_the_matching_affinity_only() {
    // `strikesNet` reads the body's affinity: mobile type 31 is a Daedra row, 32 an Undead one.
    let mut item = weapon(120.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let net = |mobile: f64| {
        dfo_core::model_blow::strikes_net(
            &item,
            Some(&dfo_core::target::Target {
                mobile_type: Some(mobile),
                ..Default::default()
            }),
        )
    };
    assert_eq!(net(31.0), 5.0, "a Daedra body");
    assert_eq!(net(32.0), 0.0, "an Undead body");
}

#[test]
fn cast_when_strikes_prices_the_spell_and_adds_its_dps_to_the_weapon() {
    // ORACLE-DERIVED (enchants "Cast When Strikes prices the spell"): the synthetic book's index 25 (a Siphon-shaped
    // record) at level 45 with potency 30 deals 94.87725 a proc; the card's enchantDps is 134.45186918604654, the
    // weapon's own dps 152.07150417412046, the total 286.523373360167, and the bill capacity 100.
    let item = synth_weapon(vec![25.0]);
    let ch = theory_with(&item);
    let target = boss(45.0);
    let book = synth_book();
    let strike = strike_enchantments(
        &item,
        &ch,
        &target,
        &obj([("level", n(45.0)), ("potencyPct", n(30.0))]),
        &book,
    );
    assert!(f(strike.get("procDamage")) > 0.0, "strike {strike:?}");
    assert_eq!(f(strike.get("procDamage")), 94.87725);
    assert_eq!(f(strike.get("procDot")), 0.0);
    let e = enchant_dps(
        &item,
        &ch,
        &target,
        &obj([
            ("hit", n(1.0)),
            ("aps", n(1.0)),
            ("level", n(45.0)),
            ("potencyPct", n(30.0)),
        ]),
        &book,
    );
    assert!(f(e.get("dps")) > 0.0);
    assert_eq!(f(e.get("dps")), 94.87725);
    let r = dfo_core::analyze::analyze(
        &ch,
        &obj([
            ("target", target),
            ("health", n(12000.0)),
            ("core", s("overhaul")),
            ("rri", b(true)),
            ("potencyPct", n(30.0)),
        ]),
        &book,
    );
    assert!(r.enchant_dps > 0.0);
    assert!(r.total_dps.expect("a total") > r.dps);
    assert!(near_eps(r.enchant_dps, 134.45186918604654, 1e-9));
    assert!(near_eps(r.dps, 152.07150417412046, 1e-9));
    assert!(near_eps(
        r.total_dps.expect("a total"),
        286.523373360167,
        1e-9
    ));
    assert_eq!(r.procs_before_break, Some(100.0));
}

#[test]
fn a_cast_when_strikes_dot_is_priced_per_tick_not_as_its_whole_duration_every_hit() {
    // ORACLE-DERIVED (enchants "a Cast When Strikes DoT is priced per tick"): the book's index 33 (Continuous Damage)
    // pays no instant damage, prices a 195.36 tick, and at 1.4 aps is 39.072 DPS - well under 100, not the whole
    // duration every hit.
    let item = synth_weapon(vec![33.0]);
    let ch = theory_with(&item);
    let target = boss(45.0);
    let book = synth_book();
    let strike = strike_enchantments(&item, &ch, &target, &obj([("level", n(45.0))]), &book);
    assert_eq!(f(strike.get("procDamage")), 0.0);
    assert!(f(strike.get("procDot")) > 0.0);
    assert_eq!(f(strike.get("procDot")), 195.36);
    let e = enchant_dps(
        &item,
        &ch,
        &target,
        &obj([("hit", n(1.0)), ("aps", n(1.4)), ("level", n(45.0))]),
        &book,
    );
    assert!(f(e.get("dotDps")) > 0.0);
    assert_eq!(f(e.get("dotDps")), 39.072);
    assert_eq!(f(e.get("dps")), 39.072);
    assert!(f(e.get("dps")) < 100.0, "DoT row DPS {}", f(e.get("dps")));
}

/// The synthetic book's record at `index` with the given effect type rows, as the JS generator writes them. Only the
/// fields the pricing reads are set; the rest match `tools/rust-synth-book.mjs` for indices 25 and 33.
fn synth_record(
    index: f64,
    effects: Vec<Value>,
    element: f64,
    range_type: f64,
    cost: f64,
) -> Value {
    obj([
        (
            "effects",
            arr({
                let mut rows = effects;
                while rows.len() < 3 {
                    rows.push(obj([
                        ("type", n(-1.0)),
                        ("subType", n(-1.0)),
                        ("durationBase", n(0.0)),
                        ("durationMod", n(0.0)),
                        ("durationPerLevel", n(0.0)),
                        ("chanceBase", n(0.0)),
                        ("chanceMod", n(0.0)),
                        ("chancePerLevel", n(0.0)),
                        ("magnitudeBaseLow", n(0.0)),
                        ("magnitudeBaseHigh", n(0.0)),
                        ("magnitudeLevelBase", n(0.0)),
                        ("magnitudeLevelHigh", n(0.0)),
                        ("magnitudePerLevel", n(0.0)),
                    ]));
                }
                rows
            }),
        ),
        ("element", n(element)),
        ("rangeType", n(range_type)),
        ("cost", n(cost)),
        ("name", s(&format!("Anvil Proof {index}"))),
        ("icon", n(index)),
        ("index", n(index)),
    ])
}

fn synth_book() -> dfo_core::spells::Spellbook {
    // 25: a Siphon row (11,8) with the generator's fields; 33: a Continuous Damage row (1,0).
    dfo_core::spells::spells_by_index_map([
        synth_record(
            25.0,
            vec![obj([
                ("type", n(11.0)),
                ("subType", n(8.0)),
                ("durationBase", n(3.0)),
                ("durationMod", n(1.0)),
                ("durationPerLevel", n(3.0)),
                ("chanceBase", n(28.0)),
                ("chanceMod", n(13.0)),
                ("chancePerLevel", n(2.0)),
                ("magnitudeBaseLow", n(7.0)),
                ("magnitudeBaseHigh", n(16.0)),
                ("magnitudeLevelBase", n(5.0)),
                ("magnitudeLevelHigh", n(11.0)),
                ("magnitudePerLevel", n(3.0)),
            ])],
            4.0,
            1.0,
            688.0,
        ),
        synth_record(
            33.0,
            vec![obj([
                ("type", n(1.0)),
                ("subType", n(0.0)),
                ("durationBase", n(2.0)),
                ("durationMod", n(8.0)),
                ("durationPerLevel", n(1.0)),
                ("chanceBase", n(5.0)),
                ("chanceMod", n(15.0)),
                ("chancePerLevel", n(4.0)),
                ("magnitudeBaseLow", n(7.0)),
                ("magnitudeBaseHigh", n(22.0)),
                ("magnitudeLevelBase", n(4.0)),
                ("magnitudeLevelHigh", n(11.0)),
                ("magnitudePerLevel", n(1.0)),
            ])],
            4.0,
            1.0,
            44.0,
        ),
    ])
}

/// `weapon()` from `enchants.test.js`: the theory character's weapon replaced by a template-120 sword with a +35
/// damage line and the given enchantment rows.
fn synth_weapon(rows: Vec<f64>) -> Value {
    obj([
        ("name", s("Test Sword")),
        ("group", s("Weapons")),
        ("templateIndex", n(120.0)),
        ("material", n(9.0)),
        ("maxCondition", n(1000.0)),
        ("currentCondition", n(1000.0)),
        ("equipSlot", n(19.0)),
        (
            "affixes",
            arr(vec![obj([("id", s("damage")), ("value", n(35.0))])]),
        ),
        (
            "enchantments",
            arr(rows
                .iter()
                .map(|p| obj([("type", n(2.0)), ("param", n(*p))]))
                .collect()),
        ),
    ])
}

fn theory_with(item: &Value) -> Value {
    let mut ch = dfo_core::theory::theory_character(&obj([])).expect("the theory character");
    ch.set("weapon", item.clone());
    ch.set("items", arr(vec![item.clone()]));
    ch
}

fn boss(level: f64) -> Value {
    let mut t = dfo_core::analyze::boss_target(&obj([
        ("level", n(level)),
        ("health", n(12000.0)),
        ("group", s("daedra")),
    ]))
    .expect("a boss");
    t.set("traits", arr(vec![]));
    t
}

#[test]
fn a_weapon_with_no_enchantments_adds_nothing() {
    let mut item = weapon(120.0, 9.0, 1.0);
    item.set("enchantments", arr(vec![]));
    let ch = Desc::new().level(45.0).skills(100.0).sim(Some(item));
    let mut boss =
        dfo_core::analyze::boss_target(&obj([("level", n(45.0)), ("health", n(12000.0))]))
            .expect("a boss");
    boss.set("traits", arr(vec![]));
    let card = analyze(
        &ch,
        &obj([
            ("target", boss),
            ("health", n(12000.0)),
            ("core", s("overhaul")),
            ("rri", b(true)),
        ]),
    );
    assert_eq!(card.enchant_dps, 0.0);
    assert_eq!(card.total_dps, Some(card.dps));
}

// ── realBuild.test.js ─────────────────────────────────────────────

#[test]
fn real_loadouts_cover_every_family_in_both_modes() {
    let rows = dfo_core::real_build::real_weapon_loadouts(
        &["uncapped".to_owned(), "cap".to_owned()],
        false,
        "breach",
        "14512",
        &book(),
    )
    .expect("the loadout universe");
    assert!(rows.len() >= 30, "only {} rows", rows.len());
    for mode in ["uncapped", "cap"] {
        let families: std::collections::BTreeSet<String> = rows
            .iter()
            .filter(|r| r.get("mode").is_str(mode))
            .map(|r| r.get("family").to_js_string())
            .collect();
        assert_eq!(families.len(), 6, "{mode}: {families:?}");
    }
}

#[test]
fn the_tree_is_real_the_chain_is_ordered_and_the_cap_never_beats_the_uncapped() {
    let rows = dfo_core::real_build::real_weapon_loadouts(
        &["uncapped".to_owned(), "cap".to_owned()],
        false,
        "breach",
        "14512",
        &book(),
    )
    .expect("the loadout universe");
    for r in &rows {
        let stars = f(r.get("treeStars"));
        assert!(
            stars > 0.0 && stars <= 98.0,
            "{}",
            r.get("family").to_js_string()
        );
        assert_eq!(f(r.get("freeStars")), 98.0 - stars);
        assert!(f(r.get("treeDps")) > 0.0);
        assert!(f(r.get("enchDps")) >= f(r.get("treeDps")));
        assert!(f(r.get("totalDps")) >= f(r.get("enchDps")) - 1e-9);
    }
    let families: std::collections::BTreeSet<String> = rows
        .iter()
        .map(|r| r.get("family").to_js_string())
        .collect();
    for family in families {
        let best = |mode: &str| {
            rows.iter()
                .filter(|r| r.get("family").is_str(&family) && r.get("mode").is_str(mode))
                .map(|r| f(r.get("totalDps")))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        assert!(best("cap") <= best("uncapped") + 1e-9, "{family}");
    }
}

#[test]
fn every_loadout_carries_an_imprint_and_no_monster_type_damage_power() {
    let rows = dfo_core::real_build::real_weapon_loadouts(
        &["cap".to_owned()],
        false,
        "breach",
        "14512",
        &book(),
    )
    .expect("the loadout universe");
    assert!(rows.len() >= 15, "only {} rows", rows.len());
    let forbidden = ["Dragonsbane", "Sanctified", "Hunter's Moon"];
    for r in &rows {
        let power = r.get("imprintPower").to_js_string();
        assert!(!power.is_empty(), "every loadout carries an imprint");
        assert!(!forbidden.contains(&power.as_str()), "{power}");
    }
    let long: Vec<&Value> = rows
        .iter()
        .filter(|r| r.get("family").is_str("LongBlade") || r.get("family").is_str("Long Blade"))
        .collect();
    if !long.is_empty() {
        let cats: std::collections::BTreeSet<String> = long
            .iter()
            .map(|r| r.get("category").to_js_string())
            .collect();
        for want in ["1H", "2H", "DW"] {
            assert!(cats.contains(want), "long blade {want}: {cats:?}");
        }
        assert!(long
            .iter()
            .any(|r| r.get("imprintPower").is_str("Many Endings")));
    }
}

#[test]
fn the_capped_loadout_carries_the_purse_metrics_per_content() {
    // ORACLE-DERIVED (realBuild "the capped loadout carries the purse metrics per content"): Breach rows are calibrated
    // with a positive ttk/burst5/sustainedDps; Sky-ketch is calibrated with a longer ttk than Breach; Abyss is not
    // calibrated.
    let breach = dfo_core::real_build::real_weapon_loadouts(
        &["cap".to_owned()],
        false,
        "breach",
        "14631",
        &book(),
    )
    .expect("breach");
    assert!(breach.iter().all(|r| r.get("calibrated").truthy()));
    assert!(breach.iter().all(|r| f(r.get("ttk")) > 0.0
        && f(r.get("burst5")) > 0.0
        && f(r.get("sustainedDps")) > 0.0));
    let ketch = dfo_core::real_build::real_weapon_loadouts(
        &["cap".to_owned()],
        false,
        "skyketch",
        "14631",
        &book(),
    )
    .expect("skyketch");
    assert!(ketch.iter().all(|r| r.get("calibrated").truthy()));
    assert!(
        f(ketch[0].get("ttk")) > f(breach[0].get("ttk")),
        "{} vs {}",
        f(ketch[0].get("ttk")),
        f(breach[0].get("ttk"))
    );
    let abyss = dfo_core::real_build::real_weapon_loadouts(
        &["cap".to_owned()],
        false,
        "abyss",
        "14631",
        &book(),
    )
    .expect("abyss");
    assert!(abyss.iter().all(|r| !r.get("calibrated").truthy()));
}
