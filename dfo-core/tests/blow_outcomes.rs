mod common;

use dfo_core::blow_outcomes::*;
use dfo_core::model_blow::{create_carry_state, Carry};
use dfo_core::value::{write, Value};
use std::collections::BTreeMap;
use Value::{Arr, Bool, Null, Num, Obj, Str, Undefined};

fn idx(n: usize) -> Value {
    Num(n as f64)
}

/// The distinct ratios a tier's atoms carry, in first-appearance order (the JS `ratiosOf`).
fn ratios_of(t: &Tier) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for o in &t.outcomes {
        if let Some(r) = o.wear_ratio {
            if !out.iter().any(|x| x.to_bits() == r.to_bits()) {
                out.push(r);
            }
        }
    }
    out
}

/// One atom, with its wear ratio encoded as a PAIR INDEX into `ratios` (`Null` when no ratio), or INLINE when `ratios`
/// is `None` (the split rows, whose ratio is the 26th field). Mirrors `atom(o, ratios)` / `splitAtom(o)` in the generator.
fn atom_with(t: &Tier, o: &Atom, ratios: Option<&[f64]>) -> Value {
    let mut fields = vec![
        Num(o.p),
        t.directions[o.direction_index].clone(),
        idx(o.direction_index),
        Bool(o.facing),
        Bool(o.backstab),
        Bool(o.crit),
        Bool(o.hit),
        Bool(o.whole),
        o.part.map_or(Undefined, idx),
        o.detail.map_or(Undefined, |d| Num(d.roll as f64)),
        o.detail.map_or(Undefined, |d| Num(d.pre_finish)),
        o.detail.map_or(Undefined, |d| Num(d.card)),
        o.blow_base.map_or(Undefined, Num),
        o.branch.map_or(Undefined, idx),
        Num(o.blow),
        Num(o.echo_damage),
        Num(o.damage),
        Num(o.claim),
        Num(o.capped_damage),
        Num(o.echo_mask.into()),
        Num(o.echo_hits.into()),
        Bool(o.echo_eligible),
        Bool(o.formula_positive),
        Num(o.strikes_damage),
        Bool(o.strikes_positive),
    ];
    match ratios {
        None => fields.push(o.wear_ratio.map_or(Null, Num)),
        Some(list) => fields.push(match o.wear_ratio {
            None => Null,
            Some(r) => {
                let i = list
                    .iter()
                    .position(|x| x.to_bits() == r.to_bits())
                    .expect("the atom's ratio is in the tier's list");
                Num(i as f64)
            }
        }),
    }
    Arr(fields)
}

fn atom(t: &Tier, o: &Atom) -> Value {
    // The head carries the ratio list (F6); an atom's 26th field is its pair index into it, or `null` when the tier has
    // no ratio at all (the JS always writes the 26th field).
    let list = ratios_of(t);
    atom_with(t, o, Some(&list))
}

fn atoms_with(t: &Tier, list: &[f64], split: bool) -> Value {
    Arr(t
        .outcomes
        .iter()
        .map(|o| {
            if split {
                atom_with(t, o, None)
            } else {
                atom_with(t, o, Some(list))
            }
        })
        .collect())
}

fn atoms(t: &Tier) -> Value {
    let list = ratios_of(t);
    atoms_with(t, &list, false)
}

/// A SPLIT tier's atoms, with the ratio INLINE as the 26th field (the generator's `splitAtom`).
fn split_atoms(t: &Tier) -> Value {
    let list = ratios_of(t);
    atoms_with(t, &list, true)
}

/// Atoms with NO 26th field at all (the `merge_raw` synthetic rows, which carry no ratio list).
fn bare_atoms(t: &Tier) -> Value {
    Arr(t
        .outcomes
        .iter()
        .map(|o| {
            let Arr(mut fields) = atom_with(t, o, Some(&[])) else {
                unreachable!()
            };
            fields.pop();
            Arr(fields)
        })
        .collect())
}

fn head(t: &Tier) -> Value {
    let m = tier_means(t);
    let mut meta = t.meta.clone();
    if t.carry_resolve.is_none() {
        meta.set("carryResolve", Null);
    }
    Arr(vec![
        Str(if t.kind == TierKind::Full {
            "full"
        } else {
            "fight"
        }
        .into()),
        Bool(true),
        if t.kind == TierKind::Carry {
            Bool(true)
        } else {
            Undefined
        },
        Str(if t.hand == Hand::Main { "main" } else { "off" }.into()),
        Num(t.cap),
        Arr(t.directions.clone()),
        Num(t.total),
        meta,
        t.merged_from.map_or(Undefined, idx),
        Bool(t.kind == TierKind::Carry && t.carry_resolve.is_some()),
        Arr([
            m.per_swing,
            m.capped_per_swing,
            m.claim,
            m.hit,
            m.crit,
            m.whole,
        ]
        .into_iter()
        .map(Num)
        .collect()),
        Arr(ratios_of(t).into_iter().map(Num).collect()),
    ])
}

fn error(e: BlowError) -> Value {
    Str(match e {
        BlowError::CarryRequired | BlowError::FightRequired => "TypeError",
        BlowError::InvalidRoll | BlowError::EmptyDistribution | BlowError::InvalidHand => {
            "RangeError"
        }
    }
    .into())
}

fn check(c: &mut common::Case, value: &Value) {
    // Full tier tokens are long: report the first differing atom/field rather than both tiers.
    let exp = c.word();
    let got = write(value);
    if exp != got {
        let i = exp
            .bytes()
            .zip(got.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(exp.len().min(got.len()));
        let view = |s: &str| s[i.saturating_sub(45)..(i + 150).min(s.len())].to_owned();
        c.fail(&format!(
            "byte {i}: JS `{}`, Rust `{}`",
            view(&exp),
            view(&got)
        ));
    }
}

fn sampler(t: &Tier, exp: &Value) -> Value {
    match create_blow_sampler(t) {
        Err(e) => error(e),
        Ok(s) => Arr(vec![
            Num(s.total),
            Arr(s.cumulative().iter().copied().map(Num).collect()),
            Arr(exp
                .at(2)
                .items()
                .iter()
                .map(|r| {
                    let roll = r.at(0).to_number();
                    let checked = s.outcome_at(roll).map_or_else(error, |(i, o)| {
                        assert!(std::ptr::eq(o, &t.outcomes[i]));
                        idx(i)
                    });
                    let (i, o) = s.sample(roll);
                    assert!(std::ptr::eq(o, &t.outcomes[i]));
                    Arr(vec![Num(roll), checked, idx(i)])
                })
                .collect()),
        ]),
    }
}

fn row(v: &Value) -> Atom {
    let f = |i| v.at(i).to_number();
    let b = |i| v.at(i).truthy();
    Atom {
        p: f(0),
        direction_index: f(2) as usize,
        facing: b(3),
        backstab: b(4),
        crit: b(5),
        hit: b(6),
        whole: b(7),
        part: opt(v, 8).map(|n| n as usize),
        detail: Some(FullDetail {
            roll: f(9) as isize,
            pre_finish: f(10),
            card: f(11),
        }),
        blow_base: opt(v, 12),
        branch: opt(v, 13).map(|n| n as usize),
        blow: f(14),
        echo_damage: f(15),
        damage: f(16),
        claim: f(17),
        capped_damage: f(18),
        echo_mask: f(19) as i32,
        echo_hits: f(20) as i32,
        echo_eligible: b(21),
        formula_positive: b(22),
        strikes_damage: f(23),
        strikes_positive: b(24),
        wear_ratio: opt(v, 25),
    }
}

fn opt(v: &Value, i: usize) -> Option<f64> {
    (!v.at(i).is_nullish()).then(|| v.at(i).to_number())
}

/// Every family the file may carry; a new one must be added here and to a test below, so it cannot pass unread.
const KINDS: &[&str] = &[
    "build",
    "full",
    "fight",
    "carry",
    "fight_split",
    "carry_split",
    "sample_fight",
    "sample_carry",
    "trace",
    "sample_raw",
    "merge_raw",
    "merge_wear",
    "merge_wear_same",
    "merge_wear_bare",
    "tolerance",
    "bad_hand",
    "bad_kind",
];

/// The synthetic `merge_wear*` families (`tools/rust-outcome-vectors.mjs`): hand-built atoms serialising the SPLIT and
/// unsplit merges, so the grouping and the shape are compared across languages.
fn merge_wear(c: &mut common::Case, defs: &common::Defs) {
    match c.kind.as_str() {
        "merge_wear" => {
            let ratios = c.value(defs);
            let split = c.value(defs);
            let plain = c.value(defs);
            use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
            let row = |p: f64, ratio: f64| Atom {
                p,
                direction_index: 0,
                hit: true,
                whole: true,
                part: Some(0),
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
                directions: vec![Str("StrikeLeft".into())],
                // A, B, A: the two A atoms are not adjacent.
                outcomes: vec![
                    row(0.2, ratios.at(0).to_number()),
                    row(0.3, ratios.at(1).to_number()),
                    row(0.5, ratios.at(0).to_number()),
                ],
                total: 1.0,
                meta: Obj(vec![]),
                merged_from: None,
                carry_resolve: None,
            };
            let got_split = merge_to_fight_tier_split(&full);
            let got_plain = merge_to_fight_tier(&full);
            assert_eq!(
                write(&split),
                write(&split_atoms(&got_split)),
                "{}:{} merge_wear split",
                c.file,
                c.line
            );
            assert_eq!(
                write(&plain),
                write(&atoms(&got_plain)),
                "{}:{} merge_wear plain",
                c.file,
                c.line
            );
        }
        "merge_wear_same" => {
            let split = c.value(defs);
            use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
            let row = |p: f64, ratio: f64| Atom {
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
                directions: vec![Str("StrikeLeft".into())],
                // 0.5 and 0.6 both truncate 10 * s to 5, so one split row.
                outcomes: vec![row(0.4, 0.5), row(0.6, 0.6)],
                total: 1.0,
                meta: Obj(vec![]),
                merged_from: None,
                carry_resolve: None,
            };
            assert_eq!(
                write(&split),
                write(&split_atoms(&merge_to_fight_tier_split(&full))),
                "{}:{} merge_wear_same",
                c.file,
                c.line
            );
        }
        _ => {
            let split = c.value(defs);
            let plain = c.value(defs);
            use dfo_core::blow_outcomes::{Atom, Hand, Tier, TierKind};
            let row = |p: f64, blow: f64| Atom {
                p,
                direction_index: 0,
                hit: true,
                whole: true,
                blow,
                damage: blow,
                claim: blow,
                capped_damage: blow,
                strikes_damage: blow,
                strikes_positive: false,
                wear_ratio: None,
                ..Default::default()
            };
            let full = Tier {
                kind: TierKind::Full,
                hand: Hand::Main,
                cap: 0.0,
                directions: vec![Str("StrikeLeft".into())],
                outcomes: vec![row(0.5, 0.0), row(0.5, 1.0)],
                total: 1.0,
                meta: Obj(vec![]),
                merged_from: None,
                carry_resolve: None,
            };
            assert_eq!(
                write(&split),
                write(&split_atoms(&merge_to_fight_tier_split(&full))),
                "{}:{} merge_wear_bare split",
                c.file,
                c.line
            );
            assert_eq!(
                write(&plain),
                write(&atoms(&merge_to_fight_tier(&full))),
                "{}:{} merge_wear_bare plain",
                c.file,
                c.line
            );
        }
    }
    c.done();
}

/// The per-build families. `write()` emits the raw and error rows at the end, read by
/// [`blow_outcomes_raw_and_errors_match_js`], so the two tests split one stream without redoing a build's work.
#[test]
fn blow_outcomes_match_js() {
    let defs = common::Defs::new();
    let mut seen = BTreeMap::new();
    let mut ch = Undefined;
    let mut args = Undefined;
    let mut full = None;
    let mut fight = None;
    let mut carry = None;
    // Every `build` record the sample keeps must carry its answers: a record whose `full` row is missing would leave the
    // `blow_outcomes` parity untested for that build, so the test fails on it here. `pending_build` is the line of a
    // build whose `full` row has not been seen yet; it is cleared when that row arrives.
    let mut pending_build: Option<(usize, bool)> = None;
    for mut c in common::stream("blow_outcomes") {
        let kind = c.kind.clone();
        assert!(KINDS.contains(&kind.as_str()), "unknown family {kind}");
        if !matches!(
            kind.as_str(),
            "build"
                | "full"
                | "fight"
                | "carry"
                | "fight_split"
                | "carry_split"
                | "sample_fight"
                | "sample_carry"
                | "trace"
        ) {
            continue;
        }
        if kind == "build" {
            if let Some((line, had_full)) = pending_build {
                assert!(
                    had_full,
                    "blow_outcomes:{}: build record has no `full` result row",
                    line
                );
            }
            pending_build = Some((c.line, false));
        }
        if kind == "full" {
            if let Some((line, _)) = pending_build {
                pending_build = Some((line, true));
            }
        }
        match kind.as_str() {
            "build" => {
                ch = c.value(&defs);
                args = c.value(&defs);
                full = Some(blow_outcomes(&ch, &args).unwrap());
                fight = None;
                carry = None;
            }
            "full" | "fight" | "carry" => {
                let t = match kind.as_str() {
                    "full" => full.as_ref().unwrap(),
                    "fight" => fight.insert(if args.get("carry").truthy() {
                        merge_to_fight_tier(full.as_ref().unwrap())
                    } else {
                        blow_fight_tier(&ch, &args).unwrap()
                    }),
                    _ => carry.insert(blow_fight_tier(&ch, &args).unwrap()),
                };
                check(&mut c, &head(t));
                check(&mut c, &atoms(t));
            }
            "fight_split" => {
                // The SPLIT fight tier beside the unsplit one: every sub-row's probability, damage and inline ratio.
                let t = merge_to_fight_tier_split(full.as_ref().unwrap());
                check(&mut c, &head(&t));
                check(&mut c, &split_atoms(&t));
            }
            "carry_split" => {
                let t = merge_to_carry_tier_split(full.as_ref().unwrap()).unwrap();
                check(&mut c, &head(&t));
                check(&mut c, &split_atoms(&t));
            }
            "sample_fight" | "sample_carry" => {
                let t = match kind.as_str() {
                    "sample_fight" => fight.as_ref().unwrap(),
                    _ => carry.as_ref().unwrap(),
                };
                let exp = c.value(&defs);
                assert_eq!(
                    write(&exp),
                    write(&sampler(t, &exp)),
                    "{}:{} {kind}",
                    c.file,
                    c.line
                );
            }
            "trace" => {
                let t = carry.as_ref().unwrap();
                let resolve = t.carry_resolve.as_ref().unwrap();
                let mut state = create_carry_state();
                let mut carry = Carry {
                    state: Some(&mut state),
                    weapon_key: 1,
                    loot_key: 2,
                };
                for step in c.value(&defs).items() {
                    let i = step.at(0).to_number() as usize;
                    let draw = resolve.resolve(&t.outcomes[i], &mut carry);
                    assert_eq!(
                        write(step.at(1)),
                        write(&atom(t, &draw)),
                        "{}:{} trace at atom {i}",
                        c.file,
                        c.line
                    );
                }
            }
            _ => unreachable!(),
        }
        c.done();
        *seen.entry(kind).or_insert(0) += 1;
    }
    if let Some((line, had_full)) = pending_build {
        assert!(
            had_full,
            "blow_outcomes:{line}: build record has no `full` result row"
        );
    }
    for k in [
        "full",
        "fight",
        "carry",
        "fight_split",
        "carry_split",
        "sample_fight",
        "sample_carry",
        "trace",
    ] {
        let min = common::floor("blow_outcomes", k);
        assert!(
            seen.get(k).copied().unwrap_or(0) >= min,
            "short {k} family (expected >= {min})"
        );
    }
}

/// `sample_raw`, `merge_raw` and the refusal rows: no per-build tier is checked here, so the build rows are only
/// parsed for `merge_raw`'s template (the last one, as the single test used to take it).
#[test]
fn blow_outcomes_raw_and_errors_match_js() {
    let defs = common::Defs::new();
    let mut seen = BTreeMap::new();
    let mut last_build: Option<(Value, Value)> = None;
    let mut template: Option<Tier> = None;
    for mut c in common::stream("blow_outcomes") {
        let kind = c.kind.clone();
        assert!(KINDS.contains(&kind.as_str()), "unknown family {kind}");
        match kind.as_str() {
            "build" => {
                // `merge_raw` names the LAST build, so a build may follow a `merge_wear` (which builds its own tier from
                // hand atoms and does not use `template`); only `merge_raw` itself is pinned to the last build.
                last_build = Some((c.value(&defs), c.value(&defs)));
                template = None;
                c.done();
            }
            "sample_raw" => {
                let raw = Tier {
                    kind: TierKind::Fight,
                    hand: Hand::Main,
                    cap: 0.0,
                    directions: vec![],
                    total: 6.0,
                    meta: Null,
                    merged_from: None,
                    carry_resolve: None,
                    outcomes: c
                        .value(&defs)
                        .items()
                        .iter()
                        .map(|p| Atom {
                            p: p.to_number(),
                            ..Default::default()
                        })
                        .collect(),
                };
                let exp = c.value(&defs);
                assert_eq!(
                    write(&exp),
                    write(&sampler(&raw, &exp)),
                    "{}:{} {kind}",
                    c.file,
                    c.line
                );
                c.done();
            }
            "merge_raw" => {
                let raw = c.value(&defs);
                let (ch, args) = last_build.as_ref().expect("merge_raw: build row");
                let mut t = template
                    .get_or_insert_with(|| blow_outcomes(ch, args).unwrap())
                    .clone();
                t.kind = TierKind::Full;
                t.directions = vec![Str("StrikeLeft".into())];
                t.outcomes = raw.items().iter().map(row).collect();
                check(&mut c, &bare_atoms(&merge_to_fight_tier(&t)));
                check(&mut c, &bare_atoms(&merge_to_carry_tier(&t).unwrap()));
                c.done();
            }
            "tolerance" => {
                check(&mut c, &Num(TOLERANCE));
                c.done();
            }
            "merge_wear" | "merge_wear_same" | "merge_wear_bare" => {
                merge_wear(&mut c, &defs);
            }
            "bad_hand" => {
                let hand = c.value(&defs);
                let mut args = Value::Obj(vec![]);
                args.set("hand", hand);
                check(
                    &mut c,
                    &error(blow_outcomes(&Undefined, &args).unwrap_err()),
                );
                c.done();
            }
            "bad_kind" => {
                let t = blow_outcomes(&Undefined, &Undefined).unwrap();
                check(&mut c, &error(create_blow_sampler(&t).unwrap_err()));
                check(&mut c, &error(merge_to_carry_tier(&t).unwrap_err()));
                c.done();
            }
            _ => continue,
        }
        *seen.entry(kind).or_insert(0) += 1;
    }
    for k in [
        "sample_raw",
        "merge_raw",
        "merge_wear",
        "merge_wear_same",
        "merge_wear_bare",
    ] {
        let min = common::floor("blow_outcomes", k);
        assert!(
            seen.get(k).copied().unwrap_or(0) >= min,
            "short {k} family (expected >= {min})"
        );
    }
    for k in ["bad_hand", "bad_kind", "tolerance"] {
        assert!(seen.contains_key(k), "missing {k}");
    }
}
