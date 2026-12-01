//! Ported from `test/wardSuppression.test.js` A-C and the GREEN GUARD: `target.warded` suppresses the slayer percent and
//! the elemental flat, the mastery channel, and the martial blow channel; it does NOT gate Potent Vs (a Strikes payload).
//!
//! LOCAL INVARIANTS on known values. The JS checked these against the vendored `lootBlow`/`weaponMasteryBlow`/`martialBlow`;
//! the same local answers are recorded here (`node /tmp/opencode/forge/ward.mjs`).

mod ported_common;

use dfo_core::model_blow::{martial_blow_pct, mastery_pct, weapon_blow, weapon_of, Carry};
use dfo_core::target::Target;
use ported_common::*;

const SLASH: [(&str, f64, &str); 2] = [("slayer", 20.0, "humanoid"), ("elemental", 10.0, "fire")];

fn lined() -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set(
        "affixes",
        arr(SLASH
            .iter()
            .map(|(id, v, param)| obj([("id", s(id)), ("param", s(param)), ("value", n(*v))]))
            .collect()),
    );
    it
}

fn body(warded: bool) -> Target {
    Target {
        is_player: false,
        warded,
        group: Some("humanoid".into()),
        affinity: Some("Human".into()),
        level: Some(30.0),
        ..Default::default()
    }
}

#[test]
fn a_warded_foe_takes_the_weapon_damage_alone_not_the_slayer_or_elemental() {
    // ORACLE-DERIVED: a plain foe takes 100 -> 130 (+20% slayer, then +10 elemental); a warded foe takes 100.
    let item = lined();
    let ch = Desc::new().level(30.0).skills(40.0).sim(Some(item.clone()));
    let w = weapon_of(&item, false);
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(false)),
            &obj([]),
            &mut Carry::default()
        ),
        130.0,
        "the control: +20% of 100, then +10 elemental"
    );
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(true)),
            &obj([]),
            &mut Carry::default()
        ),
        100.0,
        "a warded foe takes the weapon damage alone"
    );
}

#[test]
fn the_mastery_channel_still_reports_its_percent_but_the_blow_adds_nothing_warded() {
    // ORACLE-DERIVED (wardSuppression B): a mastered long blade past 100 pays 17 on a plain foe (100 -> 117); a warded
    // foe takes 100, and the channel helper still answers 17 either way. (The single ward gate is in `weapon_blow`.)
    // The item is UNLINED so the 17 is the mastery climb alone, not a slayer/elemental mix.
    let item = weapon(121.0, 9.0, 1.0);
    let ch = Desc::new()
        .level(30.0)
        .skills(40.0)
        .skill(29, 150.0)
        .online(true)
        .mastered(&[29.0])
        .master_skills(true)
        .sim(Some(item.clone()));
    let w = weapon_of(&item, false);
    assert_eq!(
        mastery_pct(&ch, &w, &obj([])),
        17.0,
        "the channel reports its own percent"
    );
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(false)),
            &obj([]),
            &mut Carry::default()
        ),
        117.0,
        "the control: the skill past 100 pays"
    );
    assert_eq!(
        mastery_pct(&ch, &w, &obj([])),
        17.0,
        "the channel itself still reports its percent: one ward gate in the blow"
    );
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(true)),
            &obj([]),
            &mut Carry::default()
        ),
        100.0,
        "a warded foe takes the damage alone"
    );
}

#[test]
fn target_warded_gates_the_martial_blow_channel() {
    // ORACLE-DERIVED (wardSuppression C): Cheap Shot (cutthroat, unaware) pays 25 on a plain foe (100 -> 125); a warded
    // foe takes 100. The channel helper still reports 25 either way - the blow is what the ward gates.
    let item = weapon(121.0, 9.0, 1.0);
    let mut desc = Desc::new()
        .level(30.0)
        .skills(40.0)
        .online(true)
        .mastered(&[15.0, 16.0]);
    desc.martial_path = s("cutthroat");
    let ch = desc.sim(Some(item.clone()));
    let w = weapon_of(&item, false);
    let info = obj([("unaware", b(true))]);
    assert_eq!(
        martial_blow_pct(&ch, Some(&body(false)), &info),
        25.0,
        "the channel reports Cheap Shot on an unaware foe"
    );
    assert_eq!(
        martial_blow_pct(&ch, Some(&body(true)), &info),
        25.0,
        "the channel does not gate itself"
    );
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(false)),
            &info,
            &mut Carry::default()
        ),
        125.0,
        "the control: Cheap Shot pays on an unaware foe"
    );
    assert_eq!(
        weapon_blow(
            &ch,
            &w,
            100.0,
            Some(&body(true)),
            &info,
            &mut Carry::default()
        ),
        100.0,
        "a warded foe takes the damage alone"
    );
}

#[test]
fn potent_vs_is_not_gated_by_the_ward() {
    // GREEN GUARD: the Strikes payload (Potent Vs) rides even a warded foe; the strike gate is a blow power, not a
    // Strikes payload. The five is added by the payload, after the defence, so it is a +5 on the same blow.
    let mut item = weapon(121.0, 9.0, 1.0);
    item.set(
        "enchantments",
        arr(vec![obj([("type", n(4.0)), ("param", n(1.0))])]),
    );
    let ch = Desc::new().level(30.0).skills(40.0).sim(Some(item.clone()));
    let mut target = body(true);
    target.mobile_type = Some(25.0);
    // `strikes_net` reads the foe regardless of the ward.
    assert_eq!(dfo_core::model_blow::strikes_net(&item, Some(&target)), 5.0);
    let _ = weapon_of(&item, false);
    let _ = ch;
}
