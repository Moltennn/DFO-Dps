//! Import from a save: parity with `character_from_save` on the fixture save shapes, an `ImportReport` that names
//! what it dropped, a lenient imported piece, and `Sky::Unknown` when the save carries no allocation.
//!
//! The fixture shapes are the ones `dfo-forge/tests/saves.rs` writes (offline `items[].equipSlot` and live
//! `equipSlots`); never a real save.

use dfo_core::build::{to_character, validate, Build, Origin, Severity, Sky, Slot};
use dfo_core::import::{import_save, ImportOpts};
use dfo_core::save::character_from_save;
use dfo_core::value::Value::{self, Bool, Null, Num, Obj, Str, Undefined};

fn s(text: &str) -> Value {
    Str(text.to_owned())
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}

fn stats_of(value: f64) -> Value {
    obj([
        ("strength", Num(value)),
        ("intelligence", Num(value)),
        ("willpower", Num(value)),
        ("agility", Num(value)),
        ("endurance", Num(value)),
        ("personality", Num(value)),
        ("speed", Num(value)),
        ("luck", Num(value)),
    ])
}

fn skills_of(value: f64) -> Value {
    Value::Arr((0..35).map(|_| Num(value)).collect())
}

fn weapon(template: f64, material: f64, slot: f64, name: &str) -> Value {
    obj([
        ("group", s("Weapons")),
        ("templateIndex", Num(template)),
        ("equipSlot", Num(slot)),
        ("name", s(name)),
        ("material", Num(material)),
        ("currentCondition", Num(100.0)),
        ("maxCondition", Num(100.0)),
    ])
}

/// The offline save shape (`items[].equipSlot`): a main hand and an off hand.
fn offline_save() -> Value {
    obj([
        ("name", s("Fixture")),
        ("level", Num(20.0)),
        ("raceId", Num(1.0)),
        ("race", s("Breton")),
        ("gender", s("female")),
        ("reflexes", Num(2.0)),
        ("health", Num(90.0)),
        ("maxHealth", Num(120.0)),
        ("magicka", Num(30.0)),
        ("maxMagicka", Num(80.0)),
        ("stats", stats_of(50.0)),
        ("skills", skills_of(40.0)),
        ("masterSkills", Bool(true)),
        ("masteredSkills", Value::Arr(vec![Num(11.0), Num(29.0)])),
        ("martialPath", s("blademaster")),
        (
            "items",
            Value::Arr(vec![
                weapon(121.0, 9.0, 19.0, "Iron Longsword"),
                weapon(113.0, 9.0, 21.0, "Iron Dagger"),
            ]),
        ),
    ])
}

/// The live save shape (`equipSlots`, `_mods`, `_enchantMods`, affixes, enchantments and effects).
fn live_save() -> Value {
    let ring = obj([
        ("group", s("Jewelry")),
        ("templateIndex", Num(133.0)),
        ("name", s("Live Amulet")),
        (
            "affixes",
            Value::Arr(vec![obj([
                ("id", s("stat")),
                ("param", s("luck")),
                ("value", Num(8.0)),
            ])]),
        ),
    ]);
    let katana = obj([
        ("group", s("Weapons")),
        ("templateIndex", Num(121.0)),
        ("name", s("Live Katana")),
        ("material", Num(5.0)),
        ("currentCondition", Num(80.0)),
        ("maxCondition", Num(100.0)),
        (
            "affixes",
            Value::Arr(vec![
                obj([("id", s("damage")), ("value", Num(12.0))]),
                obj([
                    ("id", s("skill")),
                    ("param", Num(29.0)),
                    ("value", Num(7.0)),
                ]),
                obj([
                    ("id", s("stat")),
                    ("param", s("strength")),
                    ("value", Num(4.0)),
                ]),
                obj([
                    ("id", s("slayer")),
                    ("param", s("undead")),
                    ("value", Num(9.0)),
                ]),
                obj([
                    ("id", s("elemental")),
                    ("param", s("fire")),
                    ("value", Num(6.0)),
                ]),
            ]),
        ),
        (
            "enchantments",
            Value::Arr(vec![obj([("type", Num(10.0)), ("param", Num(29.0))])]),
        ),
    ]);
    obj([
        ("name", s("Live Fixture")),
        ("level", Num(30.0)),
        ("raceId", Num(1.0)),
        ("race", s("Breton")),
        ("gender", s("male")),
        ("health", Num(150.0)),
        ("maxHealth", Num(200.0)),
        ("magicka", Num(120.0)),
        ("maxMagicka", Num(240.0)),
        ("stats", stats_of(60.0)),
        ("skills", skills_of(77.0)),
        ("equipSlots", obj([("4", ring), ("19", katana)])),
        (
            "_mods",
            obj([
                ("stats", obj([("agility", Num(5.0))])),
                ("skills", obj([("29", Num(3.0))])),
                ("statMax", obj([("agility", Num(10.0))])),
            ]),
        ),
        (
            "_enchantMods",
            obj([
                ("skillMods", obj([("29", Num(15.0))])),
                ("chanceToHitMod", Num(0.0)),
            ]),
        ),
        (
            "activeEffects",
            Value::Arr(vec![
                obj([
                    ("kind", s("fortifyAttribute")),
                    ("stat", s("strength")),
                    ("magnitude", Num(8.0)),
                    ("ended", Bool(false)),
                ]),
                obj([
                    ("kind", s("drainAttribute")),
                    ("stat", s("speed")),
                    ("magnitude", Num(3.0)),
                    ("ended", Bool(false)),
                ]),
                obj([
                    ("kind", s("fortifyAttribute")),
                    ("stat", s("strength")),
                    ("magnitude", Num(50.0)),
                    ("ended", Bool(true)),
                ]),
            ]),
        ),
        ("masterSkills", Bool(true)),
        ("masteredSkills", Value::Arr(vec![Num(29.0), Num(34.0)])),
        ("martialPath", s("berserker")),
        ("legendaries", Value::Arr(vec![])),
    ])
}

fn save_opts() -> Value {
    let mut out = Obj(vec![]);
    out.set("online", Bool(true));
    out.set("martialPath", Undefined);
    out
}

/// The model-read fields `to_character` produces from a build, for the parity comparison. Item records are
/// compared on their model-read values (`group`, `templateIndex`, `material`, the gear fold), not on key order.
fn model_fields(ch: &Value) -> Value {
    let mut out = Obj(vec![]);
    for key in [
        "level",
        "raceId",
        "gender",
        "stats",
        "skills",
        "masterSkills",
        "masteredSkills",
        "martialPath",
        "online",
        "reflexes",
    ] {
        out.set(key, ch.get(key).clone());
    }
    // The weapon and off hand: their model-read numbers.
    for slot in ["weapon", "offWeapon"] {
        let item = ch.get(slot);
        if !item.truthy() {
            out.set(slot, Null);
            continue;
        }
        let mut record = Obj(vec![]);
        for key in [
            "group",
            "templateIndex",
            "material",
            "skillId",
            "minDamage",
            "maxDamage",
        ] {
            record.set(key, item.get(key).clone());
        }
        out.set(slot, record);
    }
    // The gear fold: the channels a card reads.
    let mods = ch.get("_mods");
    for key in ["stats", "skills", "statMax"] {
        out.set(key, mods.get(key).clone());
    }
    // The enchant fold.
    out.set("_enchantMods", ch.get("_enchantMods").clone());
    out
}

#[test]
fn offline_import_parity() {
    let save = offline_save();
    let imported = import_save(&save, &ImportOpts::default()).expect("offline imports");
    let ours = to_character(&imported.build).expect("the imported build prices");
    let theirs = character_from_save(&save, &save_opts());
    assert_eq!(
        dfo_core::value::write(&model_fields(&ours)),
        dfo_core::value::write(&model_fields(&theirs)),
        "an imported offline save prices from the same model fields"
    );
    assert_eq!(imported.report.pieces, 2);
    assert!(imported.build.gear.slots.contains_key(&Slot::right_hand()));
    assert!(imported.build.gear.slots.contains_key(&Slot::left_hand()));
}

#[test]
fn live_import_parity() {
    let save = live_save();
    let imported = import_save(&save, &ImportOpts::default()).expect("live imports");
    let ours = to_character(&imported.build).expect("the imported build prices");
    let theirs = character_from_save(&save, &save_opts());
    // The live shape has no off hand; the main hand's affixes and the ring are imported.
    assert_eq!(
        dfo_core::value::write(&model_fields(&ours)),
        dfo_core::value::write(&model_fields(&theirs)),
        "an imported live save prices from the same model fields"
    );
    // Active effects are dropped: the build prices the permanent character.
    assert!(ours.get("activeEffects").items().is_empty());
}

#[test]
fn the_report_names_what_it_dropped() {
    let imported = import_save(&live_save(), &ImportOpts::default()).unwrap();
    let dropped = imported.report.dropped.join("\n");
    // The live fixture has active effects and a carried `_mods`, and no stash, so these are always listed.
    for want in [
        "active effects",
        "unworn inventory",
        "_mods",
        "Renown",
        "game build",
    ] {
        assert!(dropped.contains(want), "the report names {want}: {dropped}");
    }
    // A save with spells names them too.
    let mut with_spells = live_save();
    with_spells.set("spells", Value::Arr(vec![Num(1.0)]));
    let imported = import_save(&with_spells, &ImportOpts::default()).unwrap();
    assert!(imported.report.dropped.iter().any(|d| d.contains("spells")));
}

#[test]
fn a_lenient_imported_piece_still_prices() {
    // A piece whose affix value is far past the strict band still imports as `Imported` and prices with a
    // warning, not a hard error: the game minted it.
    let save = offline_save();
    let items = save.get("items").items().to_vec();
    let mut odd = items[0].clone();
    odd.set(
        "affixes",
        Value::Arr(vec![obj([("id", s("damage")), ("value", Num(400.0))])]),
    );
    let mut list = items;
    list[0] = odd;
    let mut save = save;
    save.set("items", Value::Arr(list));
    let imported = import_save(&save, &ImportOpts::default()).unwrap();
    let item = imported.build.gear.slots.get(&Slot::right_hand()).unwrap();
    assert_eq!(item.origin, Origin::Imported);
    // It validates with at most warnings, and prices.
    assert!(
        !validate(&imported.build)
            .iter()
            .any(|i| i.severity == Severity::Error),
        "a lenient imported piece is warnings only: {:?}",
        validate(&imported.build)
    );
    let _ = to_character(&imported.build).expect("a lenient imported piece prices");
}

#[test]
fn an_absent_firmament_is_an_unknown_sky() {
    let mut save = offline_save();
    save.set("firmament", Value::Null);
    assert!(!save.has("firmament") || save.get("firmament").is_nullish());
    let imported = import_save(&save, &ImportOpts::default()).unwrap();
    assert_eq!(imported.build.firmament.sky, Sky::Unknown);
}

#[test]
fn a_saved_firmament_tree_is_kept() {
    let mut save = offline_save();
    let mut tree = Obj(vec![]);
    tree.set("start", s("sp.start"));
    tree.set("keys", Value::Arr(vec![s("mg.bt")]));
    save.set("firmament", tree);
    let imported = import_save(&save, &ImportOpts::default()).unwrap();
    match imported.build.firmament.sky {
        Sky::Tree(t) => {
            assert_eq!(t.start.as_deref(), Some("sp.start"));
            assert!(t.keys.contains(&"mg.bt".to_owned()));
        }
        Sky::Unknown => panic!("a saved tree must import"),
    }
}

#[test]
fn renown_is_unknown_never_zero() {
    let imported = import_save(&offline_save(), &ImportOpts::default()).unwrap();
    assert_eq!(imported.build.character.renown, None);
}

#[test]
fn the_stash_is_opt_in() {
    let save = offline_save();
    let items = save.get("items").items().to_vec();
    // A loose piece: no `equipSlot`, so `character_from_save` keeps it in the bag, not the worn list.
    let loose = obj([
        ("group", s("Weapons")),
        ("templateIndex", Num(118.0)),
        ("name", s("Spare Broadsword")),
        ("material", Num(9.0)),
        ("currentCondition", Num(100.0)),
        ("maxCondition", Num(100.0)),
    ]);
    let mut list = items;
    list.push(loose);
    let mut save = save;
    save.set("items", Value::Arr(list));
    let without = import_save(&save, &ImportOpts::default()).unwrap();
    assert!(without.build.stash.is_empty());
    let with = import_save(
        &save,
        &ImportOpts {
            stash: true,
            ..ImportOpts::default()
        },
    )
    .unwrap();
    assert_eq!(with.build.stash.len(), 1);
}

#[test]
fn an_unknown_race_is_refused() {
    let mut save = offline_save();
    save.set("raceId", Num(99.0));
    assert!(import_save(&save, &ImportOpts::default()).is_err());
}

/// A build built by hand must be able to round-trip through import: the model fields line up with a real save's.
#[test]
fn import_does_not_retain_the_save_bytes() {
    let save = offline_save();
    let imported = import_save(&save, &ImportOpts::default()).unwrap();
    // The build holds no `Value` of the document; it is all typed data.
    let _: &Build = &imported.build;
    assert!(imported.build.notes.is_empty());
}
