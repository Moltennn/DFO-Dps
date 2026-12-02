//! Ported from `test/firmamentBlow.test.js` and `test/postBreakSchedule.test.js` §247-258: the Firmament blow carry (a
//! warded blow skips it), and a surviving off hand's Night Mother's Embrace .25 threshold in `bounds`.
//!
//! LOCAL INVARIANTS on known values. Every literal marked ORACLE-DERIVED was printed by the JavaScript while `test/` still
//! existed (`node /tmp/opencode/forge/firmamentBlow.mjs` and the production fight path).

mod ported_common;

use dfo_core::firmament::{build_by_id, plan_build};
use dfo_core::model_blow::{create_carry_state, weapon_blow, weapon_of, Carry};
use dfo_core::real_build::apply_firmament;
use dfo_core::rolls::Rolls;
use dfo_core::simulate_fight::simulate_fight_cached;
use ported_common::*;

fn desc() -> Desc {
    Desc::new().level(30.0).skills(40.0)
}

fn foe(warded: bool) -> dfo_core::target::Target {
    dfo_core::target::Target {
        is_player: false,
        warded,
        level: Some(30.0),
        ..Default::default()
    }
}

#[test]
fn a_firmament_blow_carries_and_a_warded_blow_does_not_spend_the_carry() {
    // ORACLE-DERIVED: bases [102,101,101,101]; carry [132,101,131,132]; no carry state [132,101,131,131].
    let item = weapon(121.0, 9.0, 1.0);
    let plan = plan_build(
        build_by_id(&s("longblade")).expect("the longblade tree"),
        &obj([]),
    );
    let base = desc().sim(Some(item.clone()));
    let ch = apply_firmament(&base, &plan);
    let w = weapon_of(&item, false);
    let bases = [102.0, 101.0, 101.0, 101.0];
    let opts = obj([("firmamentDamagePct", ch.get("firmamentDamagePct").clone())]);
    let mut state = create_carry_state();
    let mut carry = Carry {
        state: Some(&mut state),
        ..Default::default()
    };
    let carried: Vec<f64> = bases
        .iter()
        .enumerate()
        .map(|(i, b)| weapon_blow(&ch, &w, *b, Some(&foe(i == 1)), &opts, &mut carry))
        .collect();
    assert_eq!(
        carried,
        [132.0, 101.0, 131.0, 132.0],
        "the sky pays, the ward skips, and only the last share uses the carry"
    );
    // No live carry state: estimates on a fresh item do not accumulate a remainder.
    let estimates: Vec<f64> = bases
        .iter()
        .enumerate()
        .map(|(i, b)| {
            weapon_blow(
                &ch,
                &w,
                *b,
                Some(&foe(i == 1)),
                &opts,
                &mut Carry::default(),
            )
        })
        .collect();
    assert_eq!(
        estimates,
        [132.0, 101.0, 131.0, 131.0],
        "estimates do not accumulate a remainder"
    );
}

#[test]
fn a_surviving_off_hand_with_night_mothers_embrace_puts_a_quarter_into_bounds() {
    // ORACLE-DERIVED (postBreakSchedule §247-258): a plain main at condition 1 breaks on its first blow; the surviving
    // off hand (113, Legendary Night Mother's Embrace) is the fight's threshold owner, so `bounds` includes 0.25.
    let mut main = weapon(124.0, 9.0, 1.0);
    main.set("currentCondition", n(1.0));
    let mut off = weapon(113.0, 9.0, 1.0);
    off.set("equipSlot", n(21.0));
    off.set("rarity", s("legendary"));
    off.set("legendary", s("night-mothers-embrace"));
    let mut ch = desc().sim(Some(main.clone()));
    ch.set("offWeapon", off);
    ch.set("_dual", b(true));
    let args = obj([
        ("target", reference_foe(30.0, "soft")),
        ("health", n(1e9)),
        ("weapon", weapon_of(&main, false)),
        ("seed", n(0.0)),
        ("durability", b(true)),
        ("trace", b(true)),
        ("maxBlows", n(8.0)),
        ("dual", b(true)),
    ]);
    let mut condition = Fixed(0.1);
    let run = simulate_fight_cached(
        &ch,
        &args,
        &book(),
        &mut dfo_core::simulate_fight::create_tier_cache(),
        dfo_core::simulate_fight::FightRolls {
            cws: None,
            condition: Some(&mut condition),
        },
    )
    .expect("a legal fight");
    assert!(
        run.get("trace").at(0).get("broke").truthy(),
        "the plain main breaks"
    );
    assert!(
        run.get("bounds").items().iter().any(|b| f(b) == 0.25),
        "the survivor's execute threshold is the fight's: {:?}",
        run.get("bounds").items()
    );
}

struct Fixed(f64);
impl Rolls for Fixed {
    fn roll(&mut self) -> f64 {
        self.0
    }
}
