//! Ported from `test/weaponWear14631.test.js` and `test/build14631.test.js`'s Retribution case: the 0.1.14631
//! weapon-wear ratio (drift finding WEAR-14631) and the `retributions-call` power record (BRAND-14631).
//!
//! LOCAL INVARIANTS, cited from the shipped `dist:` build 0.1.14631 (weak evidence: a `dist:` citation never closes an assumption): the game
//! hands `damageEquipment` `trunc(T * s)` with `s = a > 0 ? max(0,raw)/max(1,raw+a) : 1` (`Sy`), `T` the blow after the
//! target's defence and the off-hand share, and the 20% floor's gate is `T > 0` alone. The offsets are in
//! `CHANGELOG-MECHANICS.md` WEAR-14631 and pinned in `dist-pins/0.1.14631.json`. These pin the port's own laws;
//! cross-language parity is proven by the vectors: the split tiers and the `merge_wear*` rows in
//! `tests/blow_outcomes.rs`, and the wear fight cases in `tests/simulate_fight.rs`.
#![allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > 0)` also rejects NaN, as the JS does.

mod ported_common;

use dfo_core::blow_outcomes::{blow_fight_tier_split, blow_outcomes, merge_to_fight_tier};
use dfo_core::durability::{blow_wear, blow_wear_scaled, wear_amount};
use dfo_core::loot::power_of;
use dfo_core::model_blow::{
    damage_model, gear_blow_add, gear_ratio, gear_wear_ratios, loot_power_terms, weapon_of, Carry,
};
use dfo_core::simulate_fight::{create_tier_cache, simulate_fight_cached, FightRolls};
use dfo_core::target::Target;
use dfo_core::value::Value;
use dfo_core::value::Value::{Arr, Bool, Null, Num, Obj, Str};
use ported_common::*;

/// A player-shaped attacker with `gear` points on Long Blade (`skillModOf`), online, no Swing line.
fn geared(gear: f64) -> Value {
    let mut ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .skills(0.0)
        .skill(29, 100.0)
        .skill(34, 0.0)
        .online(true)
        .sim(Some(weapon(121.0, 1.0, 1.0)));
    ch.set("_mods", obj([("skills", obj([("29", Num(gear))]))]));
    ch
}

fn one_roll(n: f64) -> Value {
    let mut w = weapon_of(&weapon(121.0, 1.0, 1.0), false);
    w.set("min", Num(n));
    w.set("max", Num(n));
    w
}

fn struck() -> Target {
    Target {
        is_player: false,
        warded: false,
        level: Some(5.0),
        ..Default::default()
    }
}

/// `blow_outcomes(ch, { target, weapon, swing: 'StrikeLeft' })`.
fn strike(ch: &Value, w: &Value, t: &Value, carry: bool) -> dfo_core::blow_outcomes::Tier {
    blow_outcomes(
        ch,
        &obj([
            ("target", t.clone()),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
            ("carry", Bool(carry)),
        ]),
    )
    .expect("a tier")
}

/// A no-draw roll stream: a whole amount must not draw, so any call is a test failure.
fn no_draw() -> impl FnMut() -> f64 {
    || panic!("a whole wear amount must not draw")
}

fn counted(c: &mut u32, roll: f64) -> impl FnMut() -> f64 + '_ {
    move || {
        *c += 1;
        roll
    }
}

#[test]
fn the_ratio_and_the_four_spec_cases() {
    // Local invariant, cited from the shipped dist: build 0.1.14631 (weak evidence).
    assert_eq!(gear_ratio(10.0, 37.0), 10.0 / 47.0);
    assert_eq!(gear_ratio(1.0, 250.0), 1.0 / 251.0);
    assert_eq!(gear_ratio(-5.0, 20.0), 0.0, "max(0, raw)");
    assert_eq!(gear_ratio(10.0, 0.0), 1.0, "no add is 1");
    assert_eq!(gear_ratio(10.0, -3.0), 1.0, "a negative add is 1");

    // T=120, r=10, a=37 -> wd=25, wear 3 (the old unscaled arm wore 12).
    assert_eq!((120.0_f64 * (10.0 / 47.0)).trunc(), 25.0);
    assert_eq!(blow_wear_scaled(120.0, 25.0, &mut no_draw()), 3.0);
    assert_eq!(wear_amount(120.0), 12.0);

    // T=24, same ratio -> wd=5, wear 1, no draw.
    assert_eq!((24.0_f64 * (10.0 / 47.0)).trunc(), 5.0);
    assert_eq!(blow_wear_scaled(24.0, 5.0, &mut no_draw()), 1.0);

    // T=23 -> wd=4, the 20% floor in and out.
    assert_eq!((23.0_f64 * (10.0 / 47.0)).trunc(), 4.0);
    assert_eq!(blow_wear_scaled(23.0, 4.0, &mut || 0.199), 1.0);
    assert_eq!(blow_wear_scaled(23.0, 4.0, &mut || 0.2), 0.0);

    // T=120, r=1, a=250 -> wd=0: the floor's gate is T > 0, not the amount.
    assert_eq!((120.0_f64 * (1.0 / 251.0)).trunc(), 0.0);
    assert_eq!(blow_wear_scaled(120.0, 0.0, &mut || 0.199), 1.0);
    assert_eq!(blow_wear_scaled(120.0, 0.0, &mut || 0.2), 0.0);
    assert_eq!(
        blow_wear(120.0, &mut no_draw()),
        12.0,
        "the unscaled arm is unchanged"
    );

    // T=0: nothing and no draw on the unscaled arm; a handed amount still wears.
    let mut draws = 0;
    assert_eq!(
        blow_wear_scaled(0.0, 0.0, &mut counted(&mut draws, 0.0)),
        0.0
    );
    assert_eq!(draws, 0, "T=0 draws nothing");
    assert_eq!(
        blow_wear_scaled(0.0, 25.0, &mut counted(&mut draws, 0.0)),
        3.0
    );
    assert_eq!(blow_wear(0.0, &mut counted(&mut draws, 0.0)), 0.0);
    assert_eq!(draws, 0);
}

#[test]
fn the_card_carries_one_ratio_per_blow_and_none_off_14631() {
    // Gear 20 -> adds 2..4; a 10 roll: {10/12, 10/13, 10/14}, adds outer, the roll inner.
    let ch = geared(20.0);
    let w = one_roll(10.0);
    let t = struck();
    let opts = obj([]);
    let gear = gear_blow_add(&ch, &w, Some(&t), &opts);
    assert_eq!(gear, Some((2.0, 4.0)));
    assert_eq!(
        gear_wear_ratios(&w, gear),
        Some(vec![10.0 / 12.0, 10.0 / 13.0, 10.0 / 14.0])
    );
    assert_eq!(gear_wear_ratios(&w, None), None, "no add, no ratio");

    let raw_t = reference_foe(5.0, "tough");
    let live = strike(&ch, &w, &raw_t, false);
    let hits: Vec<_> = live.outcomes.iter().filter(|o| o.hit).collect();
    assert!(!hits.is_empty());
    for o in &hits {
        let r = o.wear_ratio.expect("a hit carries a ratio");
        assert!(
            [10.0 / 12.0, 10.0 / 13.0, 10.0 / 14.0].contains(&r),
            "ratio {r}"
        );
    }
    for o in live.outcomes.iter().filter(|o| !o.hit) {
        assert_eq!(o.wear_ratio, None, "a miss carries no ratio");
    }

    // 14512: no add, no ratio.
    let cut = blow_outcomes(
        &ch,
        &obj([
            ("target", raw_t.clone()),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
            ("gameBuild", s("14512")),
        ]),
    )
    .expect("a tier");
    assert!(cut.outcomes.iter().all(|o| o.wear_ratio.is_none()));

    // Fists and a warded target get no add either.
    let fists = blow_outcomes(
        &ch,
        &obj([
            ("target", raw_t.clone()),
            ("weapon", Null),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .expect("a tier");
    assert!(fists.outcomes.iter().all(|o| o.wear_ratio.is_none()));
    let warded = blow_outcomes(
        &ch,
        &obj([
            ("target", {
                let mut t = raw_t.clone();
                t.set("warded", Bool(true));
                t
            }),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .expect("a tier");
    assert!(warded.outcomes.iter().all(|o| o.wear_ratio.is_none()));
}

// ── Retribution's Call ─────────────────────────────────────────────

#[test]
fn retributions_call_is_the_fire_brand_and_prices_only_on_the_live_build() {
    // Local invariant, cited from the shipped dist: build 0.1.14631 (weak evidence).
    let p = power_of(&Str("retributions-call".into()));
    assert_eq!(p.get("name").clone(), Str("Retribution".into()));
    assert_eq!(p.get("kind").clone(), Str("brand".into()));
    assert_eq!(p.get("element").clone(), Str("fire".into()));
    assert_eq!(p.get("flat").clone(), Num(8.0));
    // The rest of the registry is unchanged: a known id, an unknown one and a non-string.
    assert_eq!(power_of(&Str("nope".into())), Null);
    assert_eq!(power_of(&Num(5.0)), Null);
    assert_eq!(
        power_of(&Str("constructor".into())),
        Obj(vec![]),
        "an inherited name is still an empty record"
    );

    // A gilded piece whose power is Retribution: floor(8 x elementShare(fire)).
    let foe = struck();
    let record = Arr(vec![p]);
    assert_eq!(
        loot_power_terms(
            record.items(),
            Some(&foe),
            &obj([("gameBuild", s("14631"))])
        ),
        (0.0, 8.0)
    );
    let mut resistant = struck();
    resistant.career.resistance_flags = Some(8.0);
    assert_eq!(
        loot_power_terms(
            record.items(),
            Some(&resistant),
            &obj([("gameBuild", s("14631"))])
        ),
        (0.0, 4.0)
    );
    // 14512: the brand arm is live-only.
    assert_eq!(
        loot_power_terms(
            record.items(),
            Some(&foe),
            &obj([("gameBuild", s("14512"))])
        ),
        (0.0, 0.0)
    );
}

// ── the split merge ────────────────────────────────────────────────

fn wear_expectation(o: &dfo_core::blow_outcomes::Atom) -> f64 {
    let Some(ratio) = o.wear_ratio else {
        return wear_amount(o.strikes_damage);
    };
    let wd = (o.strikes_damage * ratio).trunc();
    let amount = wear_amount(wd);
    if amount > 0.0 {
        amount
    } else if o.strikes_damage > 0.0 {
        0.2
    } else {
        0.0
    }
}

#[test]
fn the_split_merge_keeps_the_wear_expectation_and_only_refines() {
    let ch = geared(20.0);
    let raw_t = reference_foe(5.0, "tough");
    let w = one_roll(10.0);
    for carry in [false, true] {
        let full = strike(&ch, &w, &raw_t, carry);
        let args = obj([
            ("target", raw_t.clone()),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
            ("carry", Bool(carry)),
        ]);
        let split = blow_fight_tier_split(&ch, &args, true).expect("a split tier");
        // The split is a refinement of the ordinary merge: no row is lost, and every atom it holds is reachable. A row
        // with two distinct wear inputs MUST become two rows (a mutant that skipped the split at exactly two would bias
        // the wear), so the count is pinned against the unsplit tier.
        let unsplit = blow_fight_tier_split(&ch, &args, false).expect("an unsplit tier");
        assert!(
            split.outcomes.len() >= unsplit.outcomes.len(),
            "carry={carry}: a split cannot lose a row"
        );
        let want: f64 = full
            .outcomes
            .iter()
            .map(|o| o.p * wear_expectation(o))
            .sum();
        let got: f64 = split
            .outcomes
            .iter()
            .map(|o| o.p * wear_expectation(o))
            .sum();
        assert!(
            (want - got).abs() <= 1e-12,
            "carry={carry}: full {want} vs split {got}"
        );
        assert!(
            (split.total - full.total).abs() <= 1e-12,
            "the split conserves probability"
        );
        // Every split row's wear matches the atoms it merged: the row's own wear input is `(T, trunc(T*ratio))`, so a
        // row whose ratio differs from its neighbours must be its own row. Two adjacent rows with is-identical wear
        // would mean the split failed.
        for pair in split.outcomes.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            // The same row key the merge groups on (plus the wear inputs): if these agree the two rows should be one.
            let same = a.strikes_damage == b.strikes_damage
                && a.wear_ratio == b.wear_ratio
                && a.blow == b.blow
                && a.part == b.part
                && a.blow_base == b.blow_base
                && a.branch == b.branch
                && a.whole == b.whole
                && a.hit == b.hit
                && a.crit == b.crit;
            assert!(
                !same,
                "carry={carry}: two split rows that the merge should have folded"
            );
        }
    }
    // Without the flag the tier is exactly the old one: the merge drops no row and carries no ratio field a caller reads.
    let old = merge_to_fight_tier(&strike(&ch, &w, &raw_t, false));
    assert!(old.outcomes.iter().all(|o| o.wear_ratio.is_none()));
}

#[test]
fn a_hand_built_row_with_two_wear_inputs_becomes_two_split_rows() {
    // The shape `merge_raw` builds (rust-outcome-vectors.mjs): a tier of hand-built atoms that merge on one key. Three
    // atoms, one key, `T` 10 with the ratios of a 0.5 and a 0.9 draw: the ratios 0.5 and 0.9 both truncate to 5, so the
    // row has two runs of two. A merge that skipped the split at exactly two runs would keep the first row's wear.
    use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
    let atom = |p: f64, ratio: f64| Atom {
        p,
        direction_index: 0,
        hit: true,
        whole: true,
        blow: 17.0,
        echo_damage: 0.0,
        damage: 17.0,
        claim: 17.0,
        capped_damage: 17.0,
        strikes_damage: 10.0,
        strikes_positive: true,
        wear_ratio: Some(ratio),
        ..Default::default()
    };
    let full = Tier {
        kind: TierKind::Full,
        hand: Hand::Main,
        cap: 0.0,
        directions: vec![s("StrikeLeft")],
        // 0.5 -> 5, 0.9 -> 9: two distinct truncated amounts, so two runs.
        outcomes: vec![atom(0.25, 0.5), atom(0.25, 0.5), atom(0.5, 0.9)],
        total: 1.0,
        meta: obj([]),
        merged_from: None,
        carry_resolve: None,
    };
    let split = dfo_core::blow_outcomes::merge_to_fight_tier_split(&full);
    assert_eq!(split.outcomes.len(), 2, "two wear inputs are two rows");
    assert_eq!(split.outcomes[0].p, 0.5, "the 0.5 draw's two atoms fold");
    assert_eq!(split.outcomes[1].p, 0.5, "the 0.9 draw is its own row");
    assert_eq!(
        split.outcomes[1].wear_ratio,
        Some(0.9),
        "the later row keeps its own ratio"
    );
    // The ordinary merge still folds them all into one row (this is the bias the split removes).
    let plain = merge_to_fight_tier(&full);
    assert_eq!(plain.outcomes.len(), 1);
    assert_eq!(plain.outcomes[0].p, 1.0);
}

#[test]
fn the_split_groups_by_wear_key_across_the_whole_row() {
    // A, B, A in one merged row: consecutive grouping makes three runs, keying across the row makes two and folds the
    // two A atoms (the enemy-type fold puts equal wear inputs apart). This is the JS case of the same name.
    use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
    let atom = |p: f64, ratio: f64| Atom {
        p,
        direction_index: 0,
        hit: true,
        whole: true,
        blow: 17.0,
        damage: 17.0,
        claim: 17.0,
        capped_damage: 17.0,
        strikes_damage: 10.0,
        strikes_positive: true,
        wear_ratio: Some(ratio),
        ..Default::default()
    };
    let full = Tier {
        kind: TierKind::Full,
        hand: Hand::Main,
        cap: 0.0,
        directions: vec![s("StrikeLeft")],
        outcomes: vec![atom(0.2, 0.5), atom(0.3, 0.9), atom(0.5, 0.5)],
        total: 1.0,
        meta: obj([]),
        merged_from: None,
        carry_resolve: None,
    };
    let split = dfo_core::blow_outcomes::merge_to_fight_tier_split(&full);
    assert_eq!(split.outcomes.len(), 2, "A, B, A is two wear inputs");
    let a: Vec<_> = split
        .outcomes
        .iter()
        .filter(|o| o.wear_ratio == Some(0.5))
        .collect();
    assert_eq!(a.len(), 1, "the two A atoms fold into one sub-row");
    assert!((a[0].p - 0.7).abs() <= 1e-12, "A carries 0.2 + 0.5");
    let b: Vec<_> = split
        .outcomes
        .iter()
        .filter(|o| o.wear_ratio == Some(0.9))
        .collect();
    assert_eq!(b.len(), 1);
    assert!((b[0].p - 0.3).abs() <= 1e-12);
    assert_eq!(merge_to_fight_tier(&full).outcomes.len(), 1);
}

#[test]
fn a_split_sub_row_has_the_fight_row_shape() {
    // The JS `fightRow` strips `part`, `blow_base` and `branch` off a non-carry tier and never carries roll detail.
    use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
    let atom = |p: f64, ratio: f64, part: usize| Atom {
        p,
        direction_index: 0,
        hit: true,
        whole: true,
        part: Some(part),
        blow_base: Some(12.0),
        branch: Some(1),
        detail: Some(dfo_core::blow_outcomes::FullDetail {
            roll: 3,
            pre_finish: 9.0,
            card: 9.0,
        }),
        blow: 17.0,
        damage: 17.0,
        claim: 17.0,
        capped_damage: 17.0,
        strikes_damage: 10.0,
        strikes_positive: true,
        wear_ratio: Some(ratio),
        ..Default::default()
    };
    let full = Tier {
        kind: TierKind::Full,
        hand: Hand::Main,
        cap: 0.0,
        directions: vec![s("StrikeLeft")],
        // Two parts with the same ratio, so the row splits only if `part` is not its key: one row, two wear-identical
        // atoms. The split (keyed on wear) leaves it one row, and that row must not carry part/base/branch/detail.
        outcomes: vec![atom(0.5, 0.5, 0), atom(0.5, 0.5, 1)],
        total: 1.0,
        meta: obj([]),
        merged_from: None,
        carry_resolve: None,
    };
    let split = dfo_core::blow_outcomes::merge_to_fight_tier_split(&full);
    for o in &split.outcomes {
        assert!(o.part.is_none(), "a fight sub-row has no part");
        assert!(o.blow_base.is_none(), "a fight sub-row has no blow_base");
        assert!(o.branch.is_none(), "a fight sub-row has no branch");
        assert!(o.detail.is_none(), "a fight sub-row has no roll detail");
    }
    // With two wear inputs it splits, and each sub-row still has the fight shape.
    let mut two = full.clone();
    let mut b = atom(0.5, 0.9, 2);
    b.blow = 17.0;
    two.outcomes.push(b);
    let split2 = dfo_core::blow_outcomes::merge_to_fight_tier_split(&two);
    assert!(split2.outcomes.len() >= 2);
    for o in &split2.outcomes {
        assert!(
            o.part.is_none() && o.blow_base.is_none() && o.branch.is_none() && o.detail.is_none()
        );
    }
    // The carry tier keeps part/base/branch (its key) and still has no roll detail: from a real carried card.
    let ch = geared(20.0);
    let raw_t = reference_foe(5.0, "tough");
    let w = one_roll(10.0);
    let carried = strike(&ch, &w, &raw_t, true);
    let carry = dfo_core::blow_outcomes::merge_to_carry_tier_split(&carried).expect("a carry tier");
    assert!(!carry.outcomes.is_empty());
    for o in &carry.outcomes {
        assert!(
            o.part.is_some() || o.blow_base.is_some() || o.branch.is_some(),
            "a carry sub-row keeps its key fields"
        );
        assert!(o.detail.is_none(), "a carry sub-row has no roll detail");
    }
}

#[test]
fn an_enemy_type_bonus_wider_than_one_gives_each_blow_its_pair_ratio() {
    // Local invariant: `damage_model` lays the card out with the bonus INNERMOST (`shared.index.flatMap`). A blow's
    // index `r` reads its (add, roll) pair at `r / N`, N = card blows / pair count. A raw `r` runs off the list (a
    // panic) and a modulo `r % pairs` reads a DIFFERENT (wrong) pair, which this test rejects by pinning the value.
    let mut ch = Desc::new()
        .level(30.0)
        .stat("strength", 50.0)
        .stat("willpower", 100.0)
        .skills(0.0)
        .skill(29, 100.0)
        .skill(34, 0.0)
        .online(true)
        .sim(Some(weapon(121.0, 1.0, 1.0)));
    ch.set("_mods", obj([("skills", obj([("29", Num(250.0))]))]));
    ch.set(
        "career",
        obj([
            ("weaponArmorShieldsBitfield", Num(0.0)),
            ("abilityFlagsAndSpellPointsBitfield", Num(0.0)),
            ("attackModifierFlags", Num(2.0)),
        ]),
    );
    let t = dfo_core::mint::enemy_target(
        31.0,
        &dfo_core::mint::EnemyOpts {
            player_level: Some(20.0),
            exact_level: true,
            ..Default::default()
        },
        &dfo_core::boot::Boot::from_code(0),
        Some(&mut || 0.5),
    )
    .expect("a foe");
    let w = weapon_of(&weapon(121.0, 1.0, 1.0), false);
    let gear = gear_blow_add(&ch, &w, Some(&t), &obj([])).expect("a gear add");
    let ratios = gear_wear_ratios(&w, Some(gear)).expect("a ratio list");
    let pairs =
        (gear.1 - gear.0 + 1.0) * (w.get("max").to_number() - w.get("min").to_number() + 1.0);
    assert_eq!(ratios.len() as f64, pairs, "one ratio per (add, roll) pair");

    let full = blow_outcomes(
        &ch,
        &obj([
            (
                "target",
                obj([
                    ("group", Str(t.group.clone().unwrap_or_default())),
                    ("careerIndex", Num(t.career_index.unwrap_or(0.0))),
                    ("isClass", Bool(t.is_class == Some(true))),
                    ("level", Num(t.level.unwrap_or(1.0))),
                    ("mobileType", Num(t.mobile_type.unwrap_or(0.0))),
                    ("health", Num(100.0)),
                    ("maxHealth", Num(100.0)),
                    (
                        "stats",
                        obj([("strength", Num(50.0)), ("willpower", Num(50.0))]),
                    ),
                    ("affinity", t.affinity.clone().map_or(Null, Str)),
                ]),
            ),
            ("weapon", w.clone()),
            ("swing", s("StrikeLeft")),
        ]),
    )
    .expect("a tier");
    // The card's own blow count per (direction, part, crit): `damage_model`'s plain roll list times the bonus width.
    let d = damage_model(
        &ch,
        &w,
        Some(&t),
        "StrikeLeft",
        "overhaul",
        &obj([]),
        &mut Carry::default(),
    );
    let n_rolls = d.get("plainRolls").items().len() as f64;
    let n = n_rolls / pairs;
    assert_eq!(
        n, 10.0,
        "the bonus is 10 wide (Willpower 100, a level-20 foe)"
    );
    assert!(n > 1.0, "the bonus is wider than one");

    let mut checked = 0;
    let mut differs_from_modulo = 0;
    let mut max_roll = 0.0_f64;
    for o in full.outcomes.iter().filter(|o| o.hit) {
        let Some(d) = o.detail else { continue };
        let roll = d.roll as f64;
        let got = o.wear_ratio.expect("every hit has a ratio");
        let want = ratios[(roll / n).floor() as usize];
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "roll {roll}: floor({roll}/{n}) = {}",
            (roll / n).floor()
        );
        if got.to_bits() != ratios[(roll as usize) % ratios.len()].to_bits() {
            differs_from_modulo += 1;
        }
        max_roll = max_roll.max(roll);
        checked += 1;
    }
    assert!(checked > 0, "some landed blow was checked");
    assert!(
        differs_from_modulo > 0,
        "the modulo mapping differs on at least one roll"
    );
    assert!(
        max_roll >= pairs,
        "a blow lies beyond the pair list (max roll {max_roll})"
    );
}

// ── the fight ──────────────────────────────────────────────────────
fn damaged(condition: f64) -> Value {
    let mut it = weapon(121.0, 9.0, 1.0);
    it.set("minDamage", Num(1.0));
    it.set("maxDamage", Num(1.0));
    it.set("maxCondition", Num(100_000.0));
    it.set("currentCondition", Num(condition));
    it
}

#[test]
fn the_live_fight_hands_the_wear_leaf_the_truncated_amount() {
    // A big pool with min=max=1 and gear 1250's adds: T stays under 630, so roll 0.99 wears nothing and roll 0.0 wears
    // one point on each T>0 blow and never breaks.
    let ch = geared(1250.0);
    let it = damaged(100_000.0);
    let base = |seed: f64| {
        obj([
            ("target", reference_foe(30.0, "tough")),
            ("health", Num(200_000.0)),
            ("weapon", weapon_of(&it, false)),
            ("durability", Bool(true)),
            ("trace", Bool(true)),
            ("maxBlows", Num(12.0)),
            ("seed", Num(seed)),
        ])
    };
    let args = base(3.0);
    let run = |roll: f64| {
        let mut script = move || roll;
        let mut cache = create_tier_cache();
        simulate_fight_cached(
            &ch,
            &args,
            &book(),
            &mut cache,
            FightRolls {
                cws: None,
                condition: Some(&mut script),
            },
        )
        .expect("a fight")
    };
    let quiet = run(0.99);
    let trace = quiet.get("trace").items();
    let landed: Vec<_> = trace
        .iter()
        .filter(|e| e.get("strikesDamage").to_number() > 0.0)
        .collect();
    assert!(!landed.is_empty());
    assert!(
        landed
            .iter()
            .all(|e| e.get("strikesDamage").to_number() < 630.0),
        "T < 630"
    );
    assert_eq!(
        quiet.get("wear").to_number(),
        0.0,
        "roll 0.99 wears nothing"
    );

    let floored = run(0.0);
    let trace = floored.get("trace").items();
    let landed: Vec<_> = trace
        .iter()
        .filter(|e| e.get("strikesDamage").to_number() > 0.0)
        .collect();
    assert!(!landed.is_empty());
    assert!(
        landed.iter().all(|e| e.get("wear").to_number() == 1.0),
        "one per T>0 blow"
    );
    assert!(
        trace
            .iter()
            .filter(|e| !(e.get("strikesDamage").to_number() > 0.0))
            .all(|e| e.get("wear").to_number() == 0.0),
        "a miss or T=0 wears nothing"
    );
    assert_eq!(
        floored.get("breaks").items().len(),
        0,
        "the pool does not break"
    );
    assert!(landed.iter().all(|e| {
        let r = e.get("wearRatio").to_number();
        r > 0.0 && r < 1.0
    }));
}
