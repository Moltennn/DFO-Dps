//! Slice 1 parity at the seam: the typed scenario module produces the same record shape the CLI's
//! `scenarioOf` does, so a GUI and the CLI price the same card.

use dfo_core::scenario::{
    scenario_of, scenario_value, target_value, CoreRules, EncounterId, GameBuild, Hands, RefFoe,
    ScenarioSpec, Swing, TargetSpec, Trait,
};
use dfo_core::value::Value::{self, Arr, Bool, Null, Num, Obj, Str};

fn character() -> Value {
    let mut stats = Obj(vec![]);
    for key in [
        "strength",
        "intelligence",
        "willpower",
        "agility",
        "endurance",
        "personality",
        "speed",
        "luck",
    ] {
        stats.set(key, Num(50.0));
    }
    let mut ch = Obj(vec![]);
    ch.set("level", Num(45.0));
    ch.set("stats", stats);
    ch.set("firmamentDamagePct", Num(7.0));
    ch
}

/// The scenario's keys are the CLI's, in the CLI's order (a card embeds this record).
#[test]
fn the_scenario_record_is_the_clis_shape_and_order() {
    let ch = character();
    let spec = ScenarioSpec::theory();
    let target = target_value(&spec.target, &ch).expect("a reference foe");
    let value = scenario_value(&spec, &target, &ch);
    let keys: Vec<String> = value.entries().iter().map(|(k, _)| k.clone()).collect();
    assert_eq!(
        keys,
        vec![
            "target",
            "core",
            "gameBuild",
            "rri",
            "traits",
            "health",
            "swing",
            "critDamage",
            "passiveOn",
            "stacks",
            "rhythm",
            "unaware",
            "firstBlow",
            "healthShare",
            "attackerHealthShare",
            "backstabUptime",
            "firmamentDamagePct",
            "pair",
            "dual",
            "bowSpam",
            "potencyPct",
            "pierce",
        ]
    );
    assert_eq!(value.get("core"), &Str("overhaul".into()));
    assert_eq!(value.get("gameBuild"), &Str("14631".into()));
    assert_eq!(value.get("traits"), &Null);
    assert_eq!(value.get("firmamentDamagePct"), &Num(7.0));
    assert_eq!(value.get("pair"), &Bool(false));
    assert_eq!(value.get("dual"), &Bool(false));
}

#[test]
fn each_target_kind_builds_its_body() {
    let ch = character();
    for spec in [
        TargetSpec::Reference {
            preset: RefFoe::Soft,
            level: None,
        },
        TargetSpec::Boss {
            level: 30.0,
            health: 5000.0,
            armor: 0.0,
            traits: vec![Trait::Curbing],
            mobile: None,
        },
        TargetSpec::Gate {
            level: None,
            players: 1.0,
            blow_x: 1.0,
            health: None,
            traits: vec![],
        },
        TargetSpec::Encounter {
            id: EncounterId::Breach,
            level: None,
            players: 1.0,
            traits: vec![],
        },
    ] {
        let target = target_value(&spec, &ch).expect("a typed target never faults");
        assert!(target.get("level").to_number() > 0.0);
    }
}

#[test]
fn a_scenario_of_builds_the_target_and_the_record() {
    let ch = character();
    let mut spec = ScenarioSpec::theory();
    spec.target = TargetSpec::Boss {
        level: 30.0,
        health: 1234.0,
        armor: 20.0,
        traits: vec![Trait::Warded],
        mobile: None,
    };
    spec.hands = Hands::Dual;
    spec.core = CoreRules::Classic;
    spec.game_build = GameBuild::B14512;
    spec.swing = Swing::StrikeDown;
    let value = scenario_of(&spec, &ch).expect("a boss scenario");
    assert_eq!(value.get("health").to_number(), 1234.0);
    assert_eq!(value.get("dual"), &Bool(true));
    assert_eq!(
        value.get("target").get("bossTraits"),
        &Arr(vec![Str("warded".into())])
    );
    assert_eq!(value.get("core"), &Str("classic".into()));
    assert_eq!(value.get("gameBuild"), &Str("14512".into()));
    assert_eq!(value.get("swing"), &Str("StrikeDown".into()));
}
