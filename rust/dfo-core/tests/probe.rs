//! `dfo_core::probe` against the REAL `src/probe.js`, over synthetic fixtures.
//!
//! `tests/probe_oracle.mjs` built capture-shaped documents (never a real capture), called the JS module and printed one
//! line per case; its answer is committed to `rust/tests/frozen/oracle/probe.txt.gz` and each line is replayed here
//! through the port and compared token for token. A missing, corrupt or short answer fails the test, never skips it.
//! `DFO_CORE_ORACLE=live` would spawn the script again, but that tier died with the JavaScript (`last-js`): the script
//! and `node` are gone, so it fails loudly instead of answering.

mod common;

use dfo_core::{
    probe,
    value::{self, Value},
};
use std::collections::BTreeMap;

/// The oracle's lines: the committed answer, or the live script under `DFO_CORE_ORACLE=live`.
fn oracle_lines() -> Vec<String> {
    common::oracle::oracle_lines("probe", "tests/probe_oracle.mjs")
}

fn parse(token: &str) -> Value {
    value::parse(token).expect("an oracle token is a canonical value")
}

/// A readable first difference, since comparing every field by text hides which one moved.
fn difference(expected: &Value, got: &Value, path: &str) -> Option<String> {
    match (expected, got) {
        (Value::Obj(e), Value::Obj(g)) => {
            for ((ek, ev), (gk, gv)) in e.iter().zip(g) {
                if ek != gk {
                    return Some(format!("{path}: expected key {ek:?}, got {gk:?}"));
                }
                if let Some(d) = difference(ev, gv, &format!("{path}.{ek}")) {
                    return Some(d);
                }
            }
            (e.len() != g.len()).then(|| {
                format!(
                    "{path}: keys expected {:?}, got {:?}",
                    e.iter().map(|x| &x.0).collect::<Vec<_>>(),
                    g.iter().map(|x| &x.0).collect::<Vec<_>>()
                )
            })
        }
        (Value::Arr(e), Value::Arr(g)) => {
            if e.len() != g.len() {
                return Some(format!(
                    "{path}: expected length {}, got {}",
                    e.len(),
                    g.len()
                ));
            }
            e.iter()
                .zip(g)
                .enumerate()
                .find_map(|(i, (e, g))| difference(e, g, &format!("{path}[{i}]")))
        }
        (Value::Num(e), Value::Num(g)) if e.is_nan() && g.is_nan() => None,
        _ if expected == got => None,
        _ => Some(format!("{path}: expected {expected:?}, got {got:?}")),
    }
}

fn check(kind: &str, line: &str, expected: &Value, got: &Value) {
    let exp = value::write(expected);
    let act = value::write(got);
    if exp != act {
        let detail =
            difference(expected, got, kind).unwrap_or_else(|| "noncanonical fixture".to_owned());
        panic!("{line}\n  {detail}");
    }
}

#[test]
fn differential() {
    let lines = oracle_lines();
    assert!(
        lines.len() >= 250,
        "the oracle printed too few cases: {}",
        lines.len()
    );
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for line in &lines {
        let mut toks = line.split(' ');
        let kind = toks.next().expect("a kind");
        let input = parse(toks.next().expect("an input token"));
        let opts = parse(toks.next().expect("an opts token"));
        assert_eq!(toks.next(), Some("=>"), "{line}");
        let expected = toks.next().map(parse).expect("an expected token");
        assert_eq!(toks.next(), None, "{line} (trailing tokens)");
        *seen.entry(kind.to_owned()).or_insert(0) += 1;
        match kind {
            "summary" => {
                let got =
                    probe::summarize_probe(&input, &opts).unwrap_or_else(|e| panic!("{line}: {e}"));
                check(kind, line, &expected, &got);
            }
            "fight" => {
                check(
                    kind,
                    line,
                    &expected,
                    &probe::fight_summary(input.items(), &opts),
                );
            }
            "split" => {
                let [gap, min] = opts.items() else {
                    panic!("{line}: split opts are [gap, min]")
                };
                let got = probe::split_fights(input.items(), gap.to_number(), min.to_number());
                let got = Value::Arr(got.into_iter().map(Value::Arr).collect());
                check(kind, line, &expected, &got);
            }
            "charttop" => check(kind, line, &expected, &probe::chart_top(&input)),
            "charttotals" => check(kind, line, &expected, &probe::chart_totals(&input)),
            "constants" => check(kind, line, &expected, &probe::probe_constants(&input)),
            "content" => {
                let [name, sub] = input.items() else {
                    panic!("{line}: content input is [name, sub]")
                };
                let got =
                    probe::boss_content(name, sub).map_or(Value::Null, |c| Value::Str(c.into()));
                check(kind, line, &expected, &got);
            }
            "outcome" => {
                check(
                    kind,
                    line,
                    &expected,
                    &Value::Str(
                        probe::gate_outcome(input.get("gate"), input.get("samples").items()).into(),
                    ),
                );
            }
            "refusal" => {
                let err =
                    probe::summarize_probe(&input, &opts).expect_err("must refuse a non-capture");
                assert_eq!(
                    err,
                    expected
                        .as_str()
                        .unwrap_or_else(|| panic!("{line}: refusal text")),
                    "{line}"
                );
            }
            other => panic!("{line}: unknown oracle kind `{other}`"),
        }
    }
    for (kind, floor) in [
        ("summary", 30),
        ("fight", 5),
        ("split", 6),
        ("charttop", 8),
        ("charttotals", 4),
        ("constants", 10),
        ("content", 20),
        ("outcome", 20),
        ("refusal", 3),
    ] {
        assert!(
            seen.get(kind).copied().unwrap_or(0) >= floor,
            "the oracle covered too few `{kind}` cases: {:?}",
            seen.get(kind).copied().unwrap_or(0)
        );
    }
}

#[test]
fn a_fractional_player_count_is_the_js_range_error() {
    // LOCAL INVARIANT (src/probe.js:65): `Array(Math.max(0, count - known.length))` is a RangeError for a non-integer
    // fill count, and `tests/probe_oracle.mjs` pins that the JS throws. The port raises the same RangeError instead of
    // truncating to a card the JS never prints.
    let sample = |t: f64, hp: f64| {
        Value::Obj(vec![
            ("t".into(), Value::Num(t)),
            (
                "boss".into(),
                Value::Obj(vec![("hp".into(), Value::Num(hp))]),
            ),
        ])
    };
    let samples = Value::Arr(vec![
        sample(0.0, 100.0),
        sample(1000.0, 90.0),
        sample(2000.0, 80.0),
    ]);
    let mut data = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("players".into(), Value::Num(2.0)),
        ("levels".into(), Value::Arr(vec![])),
        ("samples".into(), samples.clone()),
    ]);
    let out = probe::summarize_probe(&data, &Value::Undefined).expect("the port answers");
    assert_eq!(out.get("fights").items().len(), 1);
    let fight = &out.get("fights").items()[0];
    assert_eq!(fight.get("players"), &Value::Num(2.0));

    // A fractional count: the fill count (count - known.length) is 2.5, so the JS `Array(...)` throws and the port does
    // too. The capture's top-level `players` still echoes the document, as the JS does.
    data.set("players", Value::Num(2.5));
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe::summarize_probe(&data, &Value::Undefined)
    }))
    .expect_err("a fractional fill count is refused");
    let range = payload
        .downcast_ref::<dfo_core::model_blow::JsRangeError>()
        .expect("the JS RangeError payload");
    assert_eq!(range.0, "RangeError: Invalid array length");

    // A NaN count: `summarizeProbe` sanitises a NaN `players` to the default (`Number(x) || default`), so NaN reaches the
    // fill only through `fightSummary`'s own `players` option, which is where the JS `Math.max(1, NaN)` is NaN and
    // `Array(NaN)` throws. This is a LOCAL INVARIANT of that function (the JS script's pins are at the summarize level).
    let nan_opts = Value::Obj(vec![("players".into(), Value::Num(f64::NAN))]);
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe::fight_summary(samples.items(), &nan_opts)
    }))
    .expect_err("a NaN fill count is refused, not read as 0");
    let range = payload
        .downcast_ref::<dfo_core::model_blow::JsRangeError>()
        .expect("the JS RangeError payload");
    assert_eq!(range.0, "RangeError: Invalid array length");
}

#[test]
fn many_unique_sub_phases_summarize_within_a_generous_time_limit() {
    // LOCAL INVARIANT (the audit's finding, not a JS number): the sub-phase map was a linear `find` per sample, so a
    // capture with a unique `boss.sub` on every sample was quadratic. The JS `Map` is linear. 20,000 unique names keep
    // the test cheap and are far past a quadratic pass; each name's 0.5 s is summed and sorted by seconds.
    use std::time::{Duration, Instant};
    let mut samples = Vec::new();
    for i in 0..20_000 {
        samples.push(Value::Obj(vec![
            ("t".into(), Value::Num((i as f64) * 500.0)),
            (
                "boss".into(),
                Value::Obj(vec![
                    ("hp".into(), Value::Num(1_000.0 - i as f64 * 0.01)),
                    ("sub".into(), Value::Str(format!("phase {i}"))),
                ]),
            ),
        ]));
    }
    let data = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("samples".into(), Value::Arr(samples)),
    ]);
    let started = Instant::now();
    let out = probe::summarize_probe(&data, &Value::Undefined).expect("a capture prices");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "20,000 sub-phases took {elapsed:?}; the map must be linear, not quadratic"
    );
    let subs = out.get("fights").items()[0].get("subs").items().len();
    assert_eq!(
        subs, 19_999,
        "one sub-phase per gap (the last sample has none)"
    );
}

#[test]
fn a_huge_player_count_is_refused_not_filled() {
    // LOCAL INVARIANT (src/probe.js:65): the JS `Array(count - known.length)` throws a `RangeError` (V8's array-length
    // ceiling or an OOM) for a group of 1e15 players, so the port refuses it too instead of filling a billion terms.
    // The CLI turns the payload into the JS crash line and exit 1.
    let sample = |t: f64, hp: f64| {
        Value::Obj(vec![
            ("t".into(), Value::Num(t)),
            (
                "boss".into(),
                Value::Obj(vec![("hp".into(), Value::Num(hp))]),
            ),
        ])
    };
    let data = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("players".into(), Value::Num(1e15)),
        ("levels".into(), Value::Arr(vec![])),
        (
            "samples".into(),
            Value::Arr(vec![
                sample(0.0, 100.0),
                sample(1000.0, 90.0),
                sample(2000.0, 80.0),
            ]),
        ),
    ]);
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe::summarize_probe(&data, &Value::Undefined)
    }))
    .expect_err("a huge group is refused");
    let range = payload
        .downcast_ref::<dfo_core::model_blow::JsRangeError>()
        .expect("the JS RangeError payload");
    assert_eq!(range.0, "RangeError: Invalid array length");

    // Just under the guard still prices (the guard is a ceiling, not a ban on large groups).
    let at_cap = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("players".into(), Value::Num(1_000_000.0)),
        ("levels".into(), Value::Arr(vec![])),
        (
            "samples".into(),
            Value::Arr(vec![
                sample(0.0, 100.0),
                sample(1000.0, 90.0),
                sample(2000.0, 80.0),
            ]),
        ),
    ]);
    let out = probe::summarize_probe(&at_cap, &Value::Undefined).expect("the guard's own bound");
    assert_eq!(
        out.get("fights").items()[0].get("players"),
        &Value::Num(1_000_000.0)
    );
}

#[test]
fn boss_content_is_the_source_regex_order() {
    // ORACLE (`src/probe.js:17-23`): the first matching family wins, and the sky-ketch name outranks the rest.
    let content = |name: &str, sub: &str| {
        probe::boss_content(&Value::Str(name.into()), &Value::Str(sub.into()))
            .unwrap_or("unknown")
            .to_owned()
    };
    assert_eq!(content("Sky-ketch Warden", ""), "skyketch");
    assert_eq!(content("", "tonal steersman"), "skyketch");
    assert_eq!(content("Abyss Remnant", ""), "abyss");
    assert_eq!(content("Brass Clock", ""), "abyss");
    assert_eq!(content("Valkynaz Ruhn", "level 45"), "breach");
    assert_eq!(content("The Warden", ""), "breach");
    assert_eq!(content("plain foe", ""), "unknown");
}

#[test]
fn a_capture_whose_fights_would_copy_a_huge_chart_is_refused() {
    // LOCAL INVARIANT (`src/probe.js:194-212`): `summarizeProbe` sets the capture's own `chart` on EVERY fight and
    // re-derives its `chartTop`, so the answer's size is fights x chart. The audit's case is ~10,000 small fights plus a
    // 1 MB chart (~10 GB); the JS would run to an OOM. Here the guard sits on a small chart and the number of fights:
    // 1,000 minimal fights with a chart of 50,000 one-character rows is ~50M nodes, just over the 64 MiB copy budget.
    let sample = |t: f64, hp: f64| {
        Value::Obj(vec![
            ("t".into(), Value::Num(t)),
            (
                "boss".into(),
                Value::Obj(vec![("hp".into(), Value::Num(hp))]),
            ),
        ])
    };
    // A fight is >2 samples, 1 s apart, and split at a >5 s gap.
    let mut samples = Vec::new();
    for i in 0..1_000 {
        let base = (i as f64) * 20_000.0;
        samples.push(sample(base, 100.0));
        samples.push(sample(base + 500.0, 90.0));
        samples.push(sample(base + 1_000.0, 80.0));
    }
    let rows: Vec<Value> = (0..50_000)
        .map(|_| {
            Value::Obj(vec![
                ("cls".into(), Value::Str("wb-dmg-row".into())),
                ("text".into(), Value::Str("x".into())),
            ])
        })
        .collect();
    let data = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("samples".into(), Value::Arr(samples)),
        (
            "chart".into(),
            Value::Obj(vec![("rows".into(), Value::Arr(rows))]),
        ),
    ]);
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe::summarize_probe(&data, &Value::Undefined)
    }));
    assert!(
        payload.is_err(),
        "fights x chart past the copy budget is refused"
    );
    let payload = payload.unwrap_err();
    let range = payload
        .downcast_ref::<dfo_core::model_blow::JsRangeError>()
        .expect("the JS RangeError payload");
    assert_eq!(range.0, "RangeError: Invalid array length");
    // A tiny chart on the same capture still prices every fight: the guard bounds the copy, not the fight count.
    let mut small = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        (
            "samples".into(),
            Value::Arr(data.get("samples").items().to_vec()),
        ),
        (
            "chart".into(),
            Value::Obj(vec![(
                "rows".into(),
                Value::Arr(vec![Value::Obj(vec![
                    ("cls".into(), Value::Str("wb-dmg-row".into())),
                    ("text".into(), Value::Str("x".into())),
                ])]),
            )]),
        ),
    ]);
    small.set("samples", data.get("samples").clone());
    let out = probe::summarize_probe(&small, &Value::Undefined).expect("a small chart prices");
    assert_eq!(out.get("fights").items().len(), 1_000);
}

#[test]
fn a_capture_whose_per_fight_fields_add_up_past_the_budget_is_refused() {
    // LOCAL INVARIANT (`src/probe.js:194-212`): besides the chart, every fight gets a fresh `levels` array, the gate,
    // `playerEnd`/`playerStart`, the content, name and sub strings, and its own curve/dpsCurve. A capture can keep the
    // chart tiny and still ask for gigabytes by repeating a long `levels` list and a long `playerEnd` across many fights,
    // which the chart-only guard missed. The guard must count what a fight copies, not just the chart.
    let sample = |t: f64, hp: f64| {
        Value::Obj(vec![
            ("t".into(), Value::Num(t)),
            (
                "boss".into(),
                Value::Obj(vec![("hp".into(), Value::Num(hp))]),
            ),
        ])
    };
    let mut samples = Vec::new();
    for i in 0..1_000 {
        let base = (i as f64) * 20_000.0;
        samples.push(sample(base, 100.0));
        samples.push(sample(base + 500.0, 90.0));
        samples.push(sample(base + 1_000.0, 80.0));
    }
    // A long (but valid: 1..=60) levels list, rebuilt for every fight.
    let levels: Vec<Value> = (0..5_000)
        .map(|i| Value::Num((i % 60) as f64 + 1.0))
        .collect();
    // A long `playerEnd` record, cloned onto every fight.
    let many_stats: Vec<(String, Value)> = (0..5_000)
        .map(|i| (format!("s{i}"), Value::Str("x".repeat(20))))
        .collect();
    let data = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("levels".into(), Value::Arr(levels)),
        ("playerEnd".into(), Value::Obj(many_stats)),
        ("samples".into(), Value::Arr(samples)),
        (
            "chart".into(),
            Value::Obj(vec![(
                "rows".into(),
                Value::Arr(vec![Value::Obj(vec![
                    ("cls".into(), Value::Str("wb-dmg-row".into())),
                    ("text".into(), Value::Str("x".into())),
                ])]),
            )]),
        ),
    ]);
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe::summarize_probe(&data, &Value::Undefined)
    }));
    assert!(
        payload.is_err(),
        "repeating levels and playerEnd across fights is refused, not priced"
    );
    let payload = payload.unwrap_err();
    let range = payload
        .downcast_ref::<dfo_core::model_blow::JsRangeError>()
        .expect("the JS RangeError payload");
    assert_eq!(range.0, "RangeError: Invalid array length");
    // The same capture with a handful of fights still prices: the guard bounds the copy, not the fields themselves.
    let mut few = Value::Obj(vec![
        ("version".into(), Value::Num(1.0)),
        ("levels".into(), data.get("levels").clone()),
        ("playerEnd".into(), data.get("playerEnd").clone()),
    ]);
    few.set(
        "samples",
        Value::Arr(data.get("samples").items()[..6].to_vec()),
    );
    let out = probe::summarize_probe(&few, &Value::Undefined).expect("a few fights price");
    assert_eq!(out.get("fights").items().len(), 2);
}

#[test]
fn a_capture_that_is_not_version_one_is_refused() {
    // ORACLE (`src/probe.js:195`): the message is the JS `Error`'s.
    let err = probe::summarize_probe(&Value::Num(1.0), &Value::Undefined).unwrap_err();
    assert_eq!(err, "not a Combat Probe capture (version 1)");
    let err = probe::summarize_probe(&Value::Null, &Value::Undefined).unwrap_err();
    assert_eq!(err, "not a Combat Probe capture (version 1)");
}
