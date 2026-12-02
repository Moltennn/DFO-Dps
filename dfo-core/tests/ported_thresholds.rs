//! Ported from `test/statCap.test.js` §60-123: the combat stat equals the upstream `liveStat` order (the path's bonus is
//! summed BEFORE the 100 ceiling), for every base x path x ceiling; a path's stat moves only its own stat; `passiveOn:
//! false` adds nothing; a gear affix clamps
//!
//! LOCAL INVARIANTS on known values. The upstream `liveStat` values (the JS ran the vendored fold) are reproduced here as
//! literals (`node /tmp/opencode/forge/statCap.mjs`).

mod ported_common;

use dfo_core::model_blow::combat_stat;
use ported_common::*;

const BASES: [f64; 8] = [40.0, 85.0, 89.0, 90.0, 91.0, 95.0, 99.0, 100.0];

/// `localHolder(path, stats, statMax)`: the save import path, with the caller's `_mods.stats`/`_mods.statMax`.
fn holder(
    path: Option<&str>,
    stats: &[(&'static str, f64)],
    stat_max: &[(&'static str, f64)],
) -> Value {
    let d = Desc::new().level(30.0).skills(0.0);
    let mut ch = d.sim(None);
    let mut stat_obj = obj([]);
    for (k, v) in stats {
        stat_obj.set(k, n(*v));
    }
    ch.set("stats", stat_obj);
    if let Some(p) = path {
        ch.set("martialPath", s(p));
        ch.set("masterSkills", b(true));
        // A held path needs the path's skills mastered; the port reads `masteredSkills`.
        let skills: Vec<f64> = match p {
            "shadowdancer" => vec![15.0, 16.0],
            "windrunner" => vec![17.0, 18.0],
            _ => vec![],
        };
        ch.set("masteredSkills", nums(skills));
    }
    let mut max_obj = obj([]);
    for (k, v) in stat_max {
        max_obj.set(k, n(*v));
    }
    let mut mods = ch.get("_mods").clone();
    mods.set("statMax", max_obj);
    ch.set("_mods", mods);
    ch
}

fn stat(ch: &Value, name: &str, opts: &Value) -> f64 {
    combat_stat(ch, name, opts)
}

#[test]
fn the_combat_stat_is_the_live_stat_order_across_every_base_path_and_ceiling() {
    // ORACLE-DERIVED: the upstream liveStat values for the bases [40,85,89,90,91,95,99,100], the three paths, the two
    // ceilings, for agility/speed/strength/luck.
    let mut compared = 0;
    for path in [None, Some("shadowdancer"), Some("windrunner")] {
        for base in BASES {
            for stat_max in [vec![], vec![("agility", 5.0), ("speed", 5.0)]] {
                let stats = [
                    ("agility", base),
                    ("speed", base),
                    ("strength", base),
                    ("luck", base),
                ];
                let ch = holder(path, &stats, &stat_max);
                for name in ["agility", "speed", "strength", "luck"] {
                    let got = stat(&ch, name, &obj([]));
                    assert_eq!(
                        got,
                        want_live(path, base, name, &stat_max),
                        "{path:?}, base {base}, statMax {stat_max:?}, {name}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert_eq!(compared, 3 * 8 * 2 * 4);
    // The cases that distinguish the orders: a base near the ceiling.
    assert_eq!(
        stat(
            &holder(Some("shadowdancer"), &[("agility", 95.0)], &[]),
            "agility",
            &obj([])
        ),
        100.0
    );
    assert_eq!(
        stat(
            &holder(
                Some("shadowdancer"),
                &[("agility", 95.0)],
                &[("agility", 5.0)]
            ),
            "agility",
            &obj([])
        ),
        105.0,
        "a raised ceiling keeps the bonus up to it"
    );
    // A path's stat only moves its own stat.
    assert_eq!(
        stat(
            &holder(Some("shadowdancer"), &[("speed", 90.0)], &[]),
            "speed",
            &obj([])
        ),
        90.0
    );
    assert_eq!(
        stat(
            &holder(Some("windrunner"), &[("agility", 90.0)], &[]),
            "agility",
            &obj([])
        ),
        90.0
    );
    // passiveOn:false (the path asleep) adds nothing.
    assert_eq!(
        stat(
            &holder(Some("shadowdancer"), &[("agility", 70.0)], &[]),
            "agility",
            &obj([("passiveOn", b(false))])
        ),
        70.0
    );
}

#[test]
fn a_gear_affix_is_summed_inside_the_ceiling() {
    // ORACLE-DERIVED: 98 + a 10-point gear affix clamps at 100.
    let ch = holder(None, &[("agility", 98.0)], &[]);
    let mut mods = ch.get("_mods").clone();
    let mut stats = mods.get("stats").clone();
    stats.set("agility", n(10.0));
    mods.set("stats", stats);
    let mut ch = ch.clone();
    ch.set("_mods", mods);
    assert_eq!(stat(&ch, "agility", &obj([])), 100.0);
}

/// The upstream `liveStat` value: a held path's fold (+10 of its own stat) summed with the base, then clamped to
/// `100 + statMax`.
fn want_live(path: Option<&str>, base: f64, name: &str, stat_max: &[(&str, f64)]) -> f64 {
    let fold = match path {
        Some("shadowdancer") => ("agility", 10.0),
        Some("windrunner") => ("speed", 10.0),
        _ => ("", 0.0),
    };
    let bonus = if fold.0 == name { fold.1 } else { 0.0 };
    let ceiling = 100.0
        + stat_max
            .iter()
            .find(|(k, _)| *k == name)
            .map_or(0.0, |(_, v)| *v);
    (base + bonus).min(ceiling)
}
