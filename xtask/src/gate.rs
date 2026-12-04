//! `cargo xtask gate [--quick]`: the Rust gate. Formatting, clippy, the frozen sample and oracle manifests, the
//! generated-table lock, the snapshots' own integrity, the snapshot coverage of the suites that ran, and the test suite
//! itself with one process per TEST (a per-binary queue leaves the longest suite on one worker for its whole run).
//!
//! No step needs external tooling: the tests replay the committed snapshots and frozen answers, and the replayed PATH
//! holds only `sh` and `head`, so a stray spawn fails instead of passing.

use crate::{head_lines, root, run, run_in, scratch, strip_ansi};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The suites `--quick` skips, by the same path `cargo test --message-format=json` reports (both crates have a
/// `planners.rs`, so a bare name would skip the wrong one). Measured from `--record-timings` on a warm cache: together
/// they are most of the gate's wall time, and each one's cases are still covered by the full tier.
const QUICK_SKIP: [&str; 10] = [
    "dfo-forge/tests/cli_loadout.rs",
    "dfo-forge/tests/loadout.rs",
    "dfo-core/tests/real_build.rs",
    "dfo-core/tests/planner_shortlist.rs",
    "dfo-forge/tests/planner_shortlist.rs",
    "dfo-forge/tests/weapons.rs",
    "dfo-forge/tests/cli_flag_matrix.rs",
    "dfo-forge/tests/cli_tradeoff.rs",
    "dfo-forge/tests/cli_imprints.rs",
    "dfo-forge/tests/cli_enchant_plan.rs",
];

struct Report {
    results: Vec<(String, bool)>,
    keep_going: bool,
}

impl Report {
    fn step(&mut self, name: &str, ok: bool, summary: &str, detail: &str) {
        println!("[{}] {name}: {summary}", if ok { " ok " } else { "FAIL" });
        if !ok && !detail.is_empty() {
            for line in detail.lines() {
                println!("       {line}");
            }
        }
        self.results.push((name.to_owned(), ok));
    }

    /// The first failure stops the run unless `--keep-going` is given.
    fn stop(&self) -> bool {
        !self.keep_going && self.results.iter().any(|(_, ok)| !ok)
    }
}

/// Parallel work this run may use. `available_parallelism()` counts ALLOWED cpus; a cgroup quota can be lower, and
/// starting more work than the quota only adds contention (this host under a game: 8 allowed, quota 6). The quota can be
/// set on any ancestor scope, so walk up from this process's own cgroup.
fn usable_cores() -> usize {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let group = fs::read_to_string("/proc/self/cgroup")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.strip_prefix("0::").map(str::to_owned))
        })
        .unwrap_or_default();
    let parts: Vec<&str> = group.split('/').filter(|p| !p.is_empty()).collect();
    for i in (0..=parts.len()).rev() {
        let mut dir = PathBuf::from("/sys/fs/cgroup");
        for part in &parts[..i] {
            dir.push(part);
        }
        let Ok(text) = fs::read_to_string(dir.join("cpu.max")) else {
            continue;
        };
        let mut fields = text.split_whitespace();
        let (Some(quota), Some(period)) = (fields.next(), fields.next()) else {
            continue;
        };
        if quota == "max" {
            return cpus;
        }
        let limit = quota
            .parse::<usize>()
            .ok()
            .zip(period.parse::<usize>().ok())
            .map(|(q, p)| q / p.max(1))
            .unwrap_or(0);
        return if limit > 0 { cpus.min(limit) } else { cpus };
    }
    cpus
}

/// A test binary and the workspace-relative test file it was built from.
struct Exe {
    path: PathBuf,
    /// `dfo-forge/tests/cli_theory.rs`: unique across crates (five names exist in both).
    name: String,
}

/// What a libtest `--exact` run reported: passed, failed, ignored, and whether the single test it asked for ran.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LibtestCounts {
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
}

impl LibtestCounts {
    /// Did exactly the one test this run asked for pass? Anything else — zero tests matched, the test was `#[ignore]`d,
    /// it failed — is not a pass.
    pub fn passed_exactly_one(&self) -> bool {
        self.passed == 1 && self.failed == 0 && self.ignored == 0
    }
}

/// Parse the `test result:` line of a libtest run. `--exact TEST` normally prints exactly one line; a `--` variant with
/// several summaries is summed, and `ignored` is read too so an `#[ignore]`d match cannot look like a pass.
pub fn parse_libtest(out: &str) -> LibtestCounts {
    let text = strip_ansi(out);
    let mut counts = LibtestCounts::default();
    for line in text.lines() {
        let Some(rest) = line.split("test result: ").nth(1) else {
            continue;
        };
        // Fields are `digits word` pairs separated by `;`: "ok. 1 passed; 0 failed; ...". The leading word (`ok.` or
        // `FAILED.`) is skipped by looking for a number wherever it appears.
        for field in rest.split(';') {
            let words: Vec<&str> = field.split_whitespace().collect();
            for pair in words.windows(2) {
                let (Some(n), Some(kind)) = (pair[0].parse::<usize>().ok(), Some(pair[1])) else {
                    continue;
                };
                match kind {
                    "passed" => counts.passed += n,
                    "failed" => counts.failed += n,
                    "ignored" => counts.ignored += n,
                    _ => {}
                }
            }
        }
    }
    counts
}

/// Every call in the MANIFEST was asked for: a removed or shortened test cannot leave a stale answer behind, and an
/// added call is a MANIFEST row that no longer matches.
///
/// Without `--quick` or `--tests` the run must be the whole suite, so EVERY snapshot target is required — a
/// suite deleted from the tree (or a binary cargo stopped building) is a missing answer, not out of scope.
fn snapshot_coverage(
    stats: &Path,
    ran: &BTreeSet<String>,
    narrowed: bool,
    slow: bool,
) -> (bool, String, Vec<String>) {
    let calls = match snapshot_calls() {
        Ok(calls) => calls,
        Err(e) => return (false, e, Vec::new()),
    };
    // `ran` holds the source path (`dfo-forge/tests/cli_theory.rs`); the MANIFEST keys by target (`cli_theory`).
    let ran: BTreeSet<&str> = ran
        .iter()
        .filter_map(|name| name.rsplit('/').next().and_then(|f| f.strip_suffix(".rs")))
        .collect();
    let mut replayed: HashMap<String, BTreeSet<String>> = HashMap::new();
    if let Ok(text) = fs::read_to_string(stats) {
        for line in text.lines() {
            let fields: Vec<&str> = line.split(' ').collect();
            if let ["snap", target, test, index] = fields.as_slice() {
                replayed
                    .entry((*target).to_owned())
                    .or_default()
                    .insert(format!("{test} {index}"));
            }
        }
    }
    let mut bad = Vec::new();
    let mut total = 0;
    let mut expected = 0;
    for (target, count) in &calls {
        // `planners_slow` makes its calls only under `--full` (PLANNERS_SLOW=1).
        let slow_target = target == "planners_slow";
        if slow_target && !slow {
            continue;
        }
        // A narrowed run says which suites it ran; a full run must have run every target the MANIFEST names.
        if narrowed && !ran.contains(target.as_str()) {
            continue;
        }
        if !narrowed && !slow_target && !ran.contains(target.as_str()) {
            bad.push(format!(
                "{target}: in the MANIFEST, but no suite by that name ran (a deleted or unbuilt suite)"
            ));
            continue;
        }
        expected += count;
        let got = replayed.get(target).map_or(0, BTreeSet::len);
        total += got;
        if got != *count {
            bad.push(format!("{target}: {got} of {count} stored calls replayed"));
        }
    }
    let summary = if total == expected {
        format!("{total} stored calls replayed")
    } else {
        format!("{total} of {expected} stored calls replayed")
    };
    (bad.is_empty(), summary, bad)
}

/// `--tests a,b` must name targets that exist. A typo that matches nothing is refused instead of leaving a run
/// with zero suites (which used to look like "everything passed").
pub fn narrow_targets(only: &[String], names: &BTreeSet<String>) -> Result<(), String> {
    for name in only {
        let found = names
            .iter()
            .any(|full| full.ends_with(&format!("/tests/{name}.rs")));
        if !found {
            return Err(format!("--tests: no test target named \"{name}\""));
        }
    }
    Ok(())
}

/// `.snap` file name -> the stored call count, from the snapshot MANIFEST.
fn snapshot_calls() -> Result<BTreeMap<String, usize>, String> {
    let path = root().join("dfo-forge/tests/snapshots/MANIFEST");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut calls = BTreeMap::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let fields: Vec<&str> = line.split(' ').collect();
        let [file, _sha, count] = fields.as_slice() else {
            return Err(format!("{}: malformed line `{line}`", path.display()));
        };
        let target = file.strip_suffix(".snap").unwrap_or(file).to_owned();
        let count: usize = count
            .parse()
            .map_err(|_| format!("{}: bad count `{count}`", path.display()))?;
        calls.insert(target, count);
    }
    Ok(calls)
}

/// The recorded timings, keyed by test file path. It lives at the repository root, beside the gate that reads it.
fn recorded_timings() -> HashMap<String, f64> {
    let path = crate::root().join("gate-timings.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<HashMap<String, f64>>(&text).ok())
        .unwrap_or_default()
}

fn write_timings(timings: &HashMap<String, f64>) -> Result<(), String> {
    // The committed file's own keys, values and order are kept; a re-record replaces only the numbers it measured (the
    // old recorder never dropped a binary a narrowed run did not execute). Its order is not byte order (the JS recorder
    // sorted with `localeCompare`), so it is preserved rather than recomputed.
    let path = crate::root().join("gate-timings.json");
    let original = fs::read_to_string(&path).unwrap_or_default();
    // serde_json without `preserve_order` sorts a Map, so the order is read from the committed text itself: one key per
    // line, in file order.
    let mut names: Vec<String> = original
        .lines()
        .filter_map(|l| {
            let line = l.trim();
            let rest = line.strip_prefix('"')?;
            let end = rest.find("\":")?;
            Some(rest[..end].to_owned())
        })
        .collect();
    for name in timings.keys() {
        if !names.iter().any(|n| n == name) {
            names.push(name.clone());
        }
    }
    let committed: HashMap<String, f64> = original
        .lines()
        .filter_map(|l| {
            let line = l.trim();
            let rest = line.strip_prefix('"')?;
            let (name, value) = rest.split_once("\":")?;
            let value = value.trim().trim_end_matches(',').trim_end_matches('}');
            Some((name.to_owned(), value.parse().ok()?))
        })
        .collect();
    let mut out = String::from("{\n");
    let mut first = true;
    for name in names {
        // A measured number wins; an untouched binary keeps its committed one.
        let secs = match timings.get(&name) {
            Some(secs) => *secs,
            None => match committed.get(&name) {
                Some(secs) => *secs,
                None => continue,
            },
        };
        let rounded = (secs * 10.0).round() / 10.0;
        let text = if rounded.fract() == 0.0 {
            format!("{}", rounded as i64)
        } else {
            format!("{rounded:.1}")
        };
        if !first {
            out.push_str(",\n");
        }
        first = false;
        out.push_str(&format!(
            "  {}: {text}",
            serde_json::to_string(&name).unwrap()
        ));
    }
    out.push_str("\n}\n");
    fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// The frozen-answer plan: a temp `PATH` holding only `sh` and `head`, and the replay environment. This is what makes
/// "nothing is spawned" structural: there is no `node` on the path the tests see.
///
/// A live tier (an inherited `DFO_ORACLE=live|use|fresh`) is refused rather than honoured: the reference that tier ran is
/// gone (`last-js`), so a run that selected it would fail loudly. The gate always replays.
fn replay_plan() -> (PathBuf, Vec<(String, String)>) {
    if matches!(
        std::env::var("DFO_ORACLE").ok().as_deref(),
        Some("live" | "off" | "use" | "fresh")
    ) {
        eprintln!(
            "       DFO_ORACLE names a live tier the reference can no longer answer; the gate runs the frozen replay \
             (unset DFO_ORACLE)"
        );
    }
    let dir = scratch("hermetic");
    for name in ["sh", "head"] {
        let found: Option<PathBuf> = std::env::var_os("PATH").and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join(name))
                .find(|p| p.exists())
        });
        if let Some(found) = found {
            let _ = std::os::unix::fs::symlink(found, dir.join(name));
        }
    }
    let stats = dir.join("stats.txt");
    let env = vec![
        ("DFO_ORACLE".to_owned(), "snapshot".to_owned()),
        (
            "DFO_ORACLE_STATS".to_owned(),
            stats.to_string_lossy().into_owned(),
        ),
        ("PATH".to_owned(), dir.to_string_lossy().into_owned()),
    ];
    (dir, env)
}

/// `cargo fmt --check`: the gate's formatting step. `cargo fmt` takes no `--locked` (it reads no lock file).
fn cargo_fmt_args() -> Vec<String> {
    vec!["fmt".to_owned(), "--check".to_owned()]
}

/// `cargo clippy`: every target, warnings are errors. `--locked` keeps a stale `Cargo.lock` a failure instead of a
/// silent rewrite that would then fail the generated lock check for the wrong reason.
fn cargo_clippy_args() -> Vec<String> {
    vec![
        "clippy".to_owned(),
        "--locked".to_owned(),
        "--all-targets".to_owned(),
        "--".to_owned(),
        "-D".to_owned(),
        "warnings".to_owned(),
    ]
}

/// `cargo test -p xtask`: the tool's own command-line tests (a separate build, outside the replay PATH).
fn cargo_xtask_test_args() -> Vec<String> {
    vec![
        "test".to_owned(),
        "--locked".to_owned(),
        "--quiet".to_owned(),
        "--package".to_owned(),
        "xtask".to_owned(),
    ]
}

/// `cargo test --no-run --message-format=json`: every test binary and its source path. With `narrow`, only that one
/// package target is built: the dev loop links one suite instead of all 137.
fn cargo_test_args(narrow: Option<(&str, &str)>) -> Vec<String> {
    let mut args = vec![
        "test".to_owned(),
        "--locked".to_owned(),
        "--no-run".to_owned(),
        "--message-format=json".to_owned(),
    ];
    if let Some((krate, target)) = narrow {
        args.push("-p".to_owned());
        args.push(krate.to_owned());
        args.push("--test".to_owned());
        args.push(target.to_owned());
    }
    args
}

fn build_tests(env: &[(&str, &str)], narrow: Option<(&str, &str)>) -> Result<Vec<Exe>, String> {
    let args = cargo_test_args(narrow);
    let dir = root();
    let mut command = std::process::Command::new("cargo");
    command.args(&args).current_dir(&dir);
    for (name, value) in env {
        // The replay PATH (only `sh` and `head`) is for the TEST BINARIES; the build needs cargo and rustc.
        if *name != "PATH" {
            command.env(name, value);
        }
    }
    let out = command
        .output()
        .map_err(|e| format!("cargo test --no-run: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut exes: Vec<Exe> = Vec::new();
    let mut diagnostics = Vec::new();
    for line in text.lines() {
        if !line.starts_with('{') {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if msg.get("reason").and_then(|r| r.as_str()) == Some("compiler-artifact") {
            let is_test = msg
                .get("profile")
                .and_then(|p| p.get("test"))
                .and_then(|t| t.as_bool())
                .unwrap_or(false);
            let Some(exe) = msg.get("executable").and_then(|e| e.as_str()) else {
                continue;
            };
            let src = msg
                .get("target")
                .and_then(|t| t.get("src_path"))
                .and_then(|s| s.as_str());
            let name = src
                .and_then(|s| Path::new(s).strip_prefix(&dir).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .or_else(|| {
                    msg.get("target")
                        .and_then(|t| t.get("name"))
                        .and_then(|n| n.as_str())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| exe.to_owned());
            if is_test {
                exes.push(Exe {
                    path: PathBuf::from(exe),
                    name,
                });
            }
        }
        if msg.get("reason").and_then(|r| r.as_str()) == Some("compiler-message") {
            let message = msg.get("message");
            if message
                .and_then(|m| m.get("level"))
                .and_then(|l| l.as_str())
                == Some("error")
            {
                let rendered = message
                    .and_then(|m| m.get("rendered"))
                    .and_then(|r| r.as_str())
                    .unwrap_or("");
                diagnostics.push(rendered.lines().next().unwrap_or("").to_owned());
            }
        }
    }
    if !out.status.success() || exes.is_empty() {
        return Err(format!(
            "build failed\n{}",
            [
                diagnostics.join("\n"),
                head_lines(&text.replace('{', ""), 12)
            ]
            .iter()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("{\"reason"))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
        ));
    }
    Ok(exes)
}

/// One test to run: its binary, its source path and its name.
struct Work {
    exe: PathBuf,
    name: String,
    test: String,
    estimate: f64,
}

/// One finished test: source path, test name, pass, seconds and its panic lines.
type TestResult = (String, String, bool, f64, String);

/// The panic and vector-file lines of a failed test's output, for the gate's report.
fn panic_lines(out: &str) -> Vec<String> {
    let text = strip_ansi(out);
    let lines: Vec<&str> = text.lines().collect();
    let mut panics = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.contains("panicked at") {
            panics.push(
                format!(
                    "{} | {}",
                    line.trim(),
                    lines.get(i + 1).unwrap_or(&"").trim()
                )
                .trim_end()
                .to_owned(),
            );
        } else if line.contains(".txt:")
            && line.contains(':')
            && !panics.contains(&line.trim().to_owned())
        {
            panics.push(line.trim().to_owned());
        }
    }
    panics
}

/// The tests a binary lists, split into runnable and `#[ignore]`d. `--list` names every test; `--list --ignored` names
/// only the ignored ones, so subtracting leaves what a normal run would execute.
fn list_tests(exe: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let read = |extra: &[&str]| -> Result<Vec<String>, String> {
        let mut args = vec!["--list".to_owned()];
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        let listed = run(
            &exe.to_string_lossy(),
            &args,
            Some(Duration::from_secs(120)),
        );
        if !listed.ok() {
            return Err(head_lines(&listed.out, 10));
        }
        Ok(strip_ansi(&listed.out)
            .lines()
            .filter_map(|l| l.strip_suffix(": test").map(str::to_owned))
            .collect())
    };
    let all = read(&[])?;
    let ignored = read(&["--ignored"]).unwrap_or_default();
    let runnable = all
        .iter()
        .filter(|t| !ignored.contains(t))
        .cloned()
        .collect();
    Ok((runnable, ignored))
}

/// Run every test in one process per test, `workers` at a time, longest first.
///
/// The sort is by estimate DESCENDING (`b` before `a`), so the longest test starts first and the tail is a
/// short test. a run counts as a pass only when libtest reports exactly one test passed and none ignored or
/// failed; `#[ignore]`d tests are not queued at all, so an ignored match can never look like a pass, and the caller
/// checks the list length equals the queue.
fn run_tests(
    exes: &[Exe],
    workers: usize,
    env: &[(String, String)],
    timings: &HashMap<String, f64>,
) -> (Vec<TestResult>, Option<String>, usize) {
    let mut work = Vec::new();
    let mut ignored_total = 0;
    for exe in exes {
        let (tests, ignored) = match list_tests(&exe.path) {
            Ok(lists) => lists,
            Err(why) => {
                return (
                    Vec::new(),
                    Some(format!("{}, --list failed\n{why}", exe.name)),
                    0,
                )
            }
        };
        ignored_total += ignored.len();
        // A test binary whose harness lists no runnable tests (an empty unit-test binary, or one whose every test is
        // `#[ignore]`d) is not work.
        let each = timings
            .get(&exe.name)
            .map(|secs| secs / tests.len().max(1) as f64)
            .unwrap_or(f64::INFINITY);
        for test in tests {
            work.push(Work {
                exe: exe.path.clone(),
                name: exe.name.clone(),
                test,
                estimate: each,
            });
        }
    }
    // Longest first: `b.estimate` compared to `a.estimate`, so the larger estimate sorts earlier.
    work.sort_by(|a, b| b.estimate.total_cmp(&a.estimate));
    let queued = work.len();
    let queue = std::sync::Mutex::new(work);
    let outputs = std::sync::Mutex::new(Vec::new());
    let workers = workers.min(queued.max(1));
    let core_dir = root().join("dfo-core");
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(item) = {
                    let mut q = queue.lock().unwrap();
                    q.pop()
                } {
                    let started = Instant::now();
                    let env_refs: Vec<(&str, &std::ffi::OsStr)> = env
                        .iter()
                        .map(|(n, v)| (n.as_str(), std::ffi::OsStr::new(v)))
                        .collect();
                    let finished = crate::run_in(
                        &item.exe.to_string_lossy(),
                        &["-q".to_owned(), "--exact".to_owned(), item.test.clone()],
                        &core_dir,
                        &env_refs,
                        None,
                    );
                    let counts = parse_libtest(&finished.out);
                    let ok = finished.ok() && counts.passed_exactly_one();
                    outputs.lock().unwrap().push((
                        item.name,
                        item.test,
                        ok,
                        started.elapsed().as_secs_f64(),
                        panic_lines(&finished.out).join("\n"),
                    ));
                }
            });
        }
    });
    let outputs = outputs.into_inner().unwrap();
    if outputs.len() != queued {
        let done = outputs.len();
        return (
            outputs,
            Some(format!("{done} of {queued} queued tests finished")),
            0,
        );
    }
    (outputs, None, ignored_total)
}

/// The gate owns the tier its tests read: an inherited `DFO_VECTORS_DIR` (the extracted full archive, which is the
/// mutation tool's full tier), `DFO_FROZEN_DIR` or `DFO_FROZEN_OUT` would silently point the run at something other than
/// the committed sample, so the run would prove the wrong thing. All three are cleared, and the tier is said aloud.
/// `remove` is `std::env::remove_var` in the gate and a recorder in the unit test.
/// It is `pub` so the `xtask` CLI test can assert the exact variable list without spawning a gate.
pub fn clear_tier_env(remove: &mut dyn FnMut(&str)) -> &'static str {
    for name in ["DFO_VECTORS_DIR", "DFO_FROZEN_DIR", "DFO_FROZEN_OUT"] {
        remove(name);
    }
    "vectors: the committed frozen sample (tests/frozen)"
}

/// The flags and options `gate` implements. Anything else (`--live`, `--spot`, `--fresh`, `--oracle-dir`, ...) was part
/// of the reference tier and must fail here, not be silently dropped: those flags surrounded this command while the
/// JavaScript existed (`last-js`); they are refused now that it is gone.
const GATE_FLAGS: [&str; 6] = [
    "quick",
    "full",
    "keep-going",
    "no-game",
    "record-timings",
    "help",
];
const GATE_OPTS: [&str; 3] = ["lines", "test-jobs", "tests"];

/// `cargo xtask test <suite> [filter]`: the dev loop. It builds ONE test target and runs it, without the gate's fmt,
/// clippy, manifest and snapshot-seal steps, which cost ~20 s together and cannot fail from a source edit. The replay
/// environment is the gate's, so a snapshot-using suite answers from the committed files exactly as the gate does. It is
/// not a gate and proves nothing about the rest of the tree; run `cargo xtask gate` before a commit.
///
/// `<suite>` is a `tests/<name>.rs` target in dfo-core or dfo-forge; a name both crates have (`probe`, `planners`,
/// `theory`, ...) runs both, as `gate --tests` does. `[filter]` is passed to libtest, as `cargo test -- <filter>`.
pub fn run_test_loop(args: &crate::Args) -> i32 {
    if let Err(why) = args.validate("test", &[], &[], 2) {
        eprintln!("test: {why}");
        return 2;
    }
    let words = args.words();
    let bare: Vec<&String> = words.iter().filter(|w| !w.starts_with("--")).collect();
    let Some(suite) = bare.first() else {
        eprintln!("test: want `cargo xtask test <suite> [filter]` (a tests/<suite>.rs target)");
        return 2;
    };
    let filter = bare.get(1).map(|s| s.as_str());
    let mut targets: Vec<(&str, String)> = Vec::new();
    for (krate, dir) in [
        ("dfo-core", root().join("dfo-core/tests")),
        ("dfo-forge", root().join("dfo-forge/tests")),
    ] {
        if dir.join(format!("{suite}.rs")).is_file() {
            targets.push((krate, suite.to_string()));
        }
    }
    if targets.is_empty() {
        eprintln!("test: no test target named \"{suite}\" in dfo-core/tests or dfo-forge/tests");
        return 2;
    }
    let started = Instant::now();
    let (hermetic, oracle_env) = replay_plan();
    let env_refs: Vec<(&str, &str)> = oracle_env
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    let mut exes = Vec::new();
    for target in &targets {
        let built = match build_tests(&env_refs, Some((target.0, target.1.as_str()))) {
            Ok(exes) => exes,
            Err(why) => {
                eprintln!("test: build failed\n{why}");
                let _ = fs::remove_dir_all(&hermetic);
                return 1;
            }
        };
        let want = format!("{}/tests/{}.rs", target.0, target.1);
        match built.into_iter().find(|e| e.name == want) {
            Some(exe) => exes.push(exe),
            None => {
                eprintln!("test: {want} built, but cargo reported no executable for it");
                let _ = fs::remove_dir_all(&hermetic);
                return 1;
            }
        }
    }
    let built = started.elapsed().as_secs_f64();
    let mut run_args = vec!["--quiet".to_owned()];
    if let Some(filter) = filter {
        run_args.push(filter.to_owned());
    }
    let mut passed = 0;
    let mut failed = 0;
    for exe in &exes {
        let mut command = std::process::Command::new(&exe.path);
        command.args(&run_args).current_dir(root().join("dfo-core"));
        for (name, value) in &oracle_env {
            if name != "PATH" {
                command.env(name, value);
            }
        }
        command.env("PATH", &hermetic);
        match command.output() {
            Ok(out) => {
                print!("{}", String::from_utf8_lossy(&out.stdout));
                let text = String::from_utf8_lossy(&out.stderr);
                print!("{text}");
                let counts =
                    parse_libtest(&format!("{}{}", String::from_utf8_lossy(&out.stdout), text));
                passed += counts.passed;
                failed += counts.failed;
                if !out.status.success() {
                    failed += 1;
                }
            }
            Err(why) => {
                eprintln!("test: {}: {why}", exe.path.display());
                failed += 1;
            }
        }
    }
    let test_secs = started.elapsed().as_secs_f64() - built;
    let _ = fs::remove_dir_all(&hermetic);
    if failed > 0 || passed == 0 {
        println!("test: FAILED ({:.1}s build, {:.1}s run)", built, test_secs);
        return 1;
    }
    println!(
        "test: {} passed in {:.1}s ({:.1}s build, {:.1}s run)",
        passed,
        built + test_secs,
        built,
        test_secs
    );
    0
}

pub fn run_gate(args: &crate::Args) -> i32 {
    if let Err(why) = args.validate("gate", &GATE_FLAGS, &GATE_OPTS, 0) {
        eprintln!("gate: {why}");
        return 2;
    }
    let quick = args.flag("quick");
    // `--full` is the opt-in PLANNERS_SLOW tier (minutes each). The default run is the full
    // tier of the ordinary suites, and `--quick` drops the ten heavy ones by name.
    let slow = args.flag("full");
    let keep_going = args.flag("keep-going");
    let lines = match args.opt("lines") {
        None => 25,
        Some(text) => match text.parse::<usize>() {
            Ok(n) => n,
            Err(_) => {
                eprintln!("gate: --lines: want a count, got {text:?}");
                return 2;
            }
        },
    };
    // At least one worker. A `--test-jobs 0` used to queue nothing and report a pass.
    let test_workers = match args.opt("test-jobs") {
        None => None,
        Some(text) => match text.parse::<usize>() {
            Ok(n) if n >= 1 => Some(n),
            Ok(_) => {
                eprintln!("gate: --test-jobs: want at least 1, got {text}");
                return 2;
            }
            Err(_) => {
                eprintln!("gate: --test-jobs: want a positive integer, got {text:?}");
                return 2;
            }
        },
    };
    let only = args.list("tests");
    // `--tests` must name real targets, checked before the run so a typo fails immediately rather than after
    // fmt/clippy. The target names are the dfo-*/tests/*.rs files themselves.
    if !only.is_empty() {
        let mut known = BTreeSet::new();
        for dir in [root().join("dfo-forge"), root().join("dfo-core")] {
            if let Ok(entries) = fs::read_dir(dir.join("tests")) {
                let crate_name = dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.ends_with(".rs") {
                        known.insert(format!("{crate_name}/tests/{name}"));
                    }
                }
            }
        }
        if let Err(why) = narrow_targets(&only, &known) {
            eprintln!("gate: {why}");
            return 2;
        }
    }
    let mut report = Report {
        results: Vec::new(),
        keep_going,
    };
    let started = Instant::now();

    // Disk hygiene, not a failure: a `target/` past 20 GB is worth a `cargo xtask clean` before the next cold build.
    // One line, printed before the first step; it never changes the gate's result.
    let target_bytes = crate::clean::bytes_under(&root().join("target"));
    const TARGET_WARN_BYTES: u64 = 20 * 1024 * 1024 * 1024;
    if target_bytes > TARGET_WARN_BYTES {
        println!(
            "       target/ is {} (over 20 GiB); `cargo xtask clean` removes target/ and tests/vectors/ after printing their sizes",
            crate::clean::human(target_bytes)
        );
    }

    // The gate owns the tier the tests read. See `clear_tier_env` for why all three variables are cleared.
    println!(
        "       {}",
        clear_tier_env(&mut |name| std::env::remove_var(name))
    );
    // A snapshot stage or directory from a recording run must never decide what a gate replays. `DFO_REAL_SPELLS` is
    // a leftover of the old gate's `--real-spells` tier: no test reads it now, so it is passed through unchanged and
    // only named, so nobody mistakes the run for a real-book tier.
    for name in ["DFO_SNAPSHOT_DIR", "DFO_SNAPSHOT_STAGE"] {
        std::env::remove_var(name);
    }
    if std::env::var_os("DFO_REAL_SPELLS").is_some() {
        println!("       DFO_REAL_SPELLS is set, but no test reads it: this is the ordinary tier");
    }
    if args.flag("no-game") {
        let config = scratch("noconfig");
        std::env::set_var("XDG_CONFIG_HOME", &config);
        std::env::remove_var("DAGGER_USER_DATA");
        println!("(gate without game data: XDG_CONFIG_HOME is empty, DAGGER_USER_DATA unset)");
    }

    // 1. The generated-table lock: a hand edit to a generated file fails here and in `cargo test` alike.
    match crate::manifests::check_generated() {
        Ok(text) => report.step("generated lock", true, &text, ""),
        Err(why) => report.step("generated lock", false, "the generated tables moved", &why),
    }

    // 2. The frozen sample and its oracle answers against their own MANIFESTs: cheap, and it needs no generator.
    if !report.stop() {
        match crate::manifests::verify_sample(&crate::manifests::frozen_dir()) {
            Ok(text) => report.step("frozen sample", true, &text, ""),
            Err(why) => report.step(
                "frozen sample",
                false,
                "sample does not match MANIFEST",
                &why,
            ),
        }
    }
    if !report.stop() {
        match crate::manifests::verify_oracle(&crate::manifests::frozen_dir().join("oracle")) {
            Ok(text) => report.step("frozen oracle", true, &text, ""),
            Err(why) => report.step(
                "frozen oracle",
                false,
                "answers do not match MANIFEST",
                &why,
            ),
        }
    }
    // 3. The snapshots' own seal: every file's digest and every call count against the MANIFEST.
    if !report.stop() {
        match crate::snapshots::verify() {
            Ok(text) => report.step("snapshots", true, &text, ""),
            Err(why) => report.step("snapshots", false, "snapshots do not match MANIFEST", &why),
        }
    }
    // 4. Formatting and lints. A build step that never returns is a failure, not a quiet wait: every one is timed.
    if !report.stop() {
        let r = run_in(
            "cargo",
            &cargo_fmt_args(),
            &root(),
            &[],
            Some(Duration::from_secs(600)),
        );
        report.step(
            "cargo fmt",
            r.ok(),
            &if r.ok() {
                format!("clean ({:.1}s)", r.secs)
            } else {
                format!("exit {}", r.status.unwrap_or(-1))
            },
            &head_lines(&r.out, lines),
        );
    }
    if !report.stop() {
        let r = run_in(
            "cargo",
            &cargo_clippy_args(),
            &root(),
            &[],
            Some(Duration::from_secs(1800)),
        );
        report.step(
            "cargo clippy",
            r.ok(),
            &if r.ok() {
                format!("clean ({:.1}s)", r.secs)
            } else {
                format!("exit {}", r.status.unwrap_or(-1))
            },
            &head_lines(&r.out, lines),
        );
    }

    // 5. The tests, one process per test, with the frozen replay in force.
    let (hermetic, mut oracle_env) = replay_plan();
    // The gate owns the tier: an inherited PLANNERS_SLOW would change what the run proves (and cost minutes).
    std::env::remove_var("PLANNERS_SLOW");
    if slow {
        oracle_env.push(("PLANNERS_SLOW".to_owned(), "1".to_owned()));
        println!("       --slow: the sampled planner suites run (PLANNERS_SLOW=1)");
    }
    let env_refs: Vec<(&str, &str)> = oracle_env
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    let mut ran: BTreeSet<String> = BTreeSet::new();
    if !report.stop() {
        match build_tests(&env_refs, None) {
            Err(why) => report.step(
                "cargo test",
                false,
                "build failed",
                &head_lines(&why, lines),
            ),
            Ok(mut exes) => {
                let all: BTreeSet<String> = exes.iter().map(|e| e.name.clone()).collect();
                // A `--tests` name that matches nothing is refused, even if others match.
                if !only.is_empty() {
                    if let Err(why) = narrow_targets(&only, &all) {
                        report.step("cargo test", false, &why, "");
                        exes.clear();
                    }
                }
                // The tool's OWN tests spawn cargo (they are the gate's own command-line checks), so they cannot run
                // inside the gate's replay PATH: they are a separate `cargo test -p xtask`, not a gate step.
                let before = exes.len();
                exes.retain(|e| !e.name.starts_with("xtask/"));
                if exes.len() != before {
                    println!(
                        "       {} xtask/ suite(s) run by `cargo test -p xtask`, not inside the replay gate",
                        before - exes.len()
                    );
                }
                if quick {
                    let before = exes.len();
                    exes.retain(|e| !QUICK_SKIP.contains(&e.name.as_str()));
                    for name in QUICK_SKIP {
                        println!("       --quick skips {name}");
                    }
                    println!("       --quick: {} of {before} suites run", exes.len());
                }
                if !only.is_empty() {
                    exes.retain(|e| {
                        only.iter()
                            .any(|name| e.name.ends_with(&format!("/tests/{name}.rs")))
                    });
                }
                // The runnable set must not be empty, and the queue must produce one verdict per test.
                if !exes.is_empty() {
                    ran = exes.iter().map(|e| e.name.clone()).collect();
                    let timings = recorded_timings();
                    let cores = usable_cores();
                    let workers = test_workers.unwrap_or_else(|| (cores * 12 / 10).max(1));
                    let t0 = Instant::now();
                    let (mut outputs, failure, ignored) =
                        run_tests(&exes, workers, &oracle_env, &timings);
                    if let Some(why) = failure {
                        report.step("cargo test", false, &why, "");
                    } else if outputs.is_empty() {
                        report.step(
                            "cargo test",
                            false,
                            "no test ran (an empty suite is not a pass)",
                            "",
                        );
                    } else {
                        outputs.sort_by(|a, b| b.3.total_cmp(&a.3));
                        let mut passed = 0;
                        let mut failed = 0;
                        let mut details = Vec::new();
                        for (name, test, ok, secs, panics) in &outputs {
                            if *ok {
                                passed += 1;
                            } else {
                                failed += 1;
                                details.push(format!(
                                    "[{name} {test}] {}",
                                    if panics.is_empty() {
                                        "the test failed".to_owned()
                                    } else {
                                        panics.lines().take(3).collect::<Vec<_>>().join(" | ")
                                    }
                                ));
                            }
                            let _ = secs;
                        }
                        if args.flag("record-timings") {
                            let mut fresh: HashMap<String, f64> = HashMap::new();
                            for (name, _, _, secs, _) in &outputs {
                                *fresh.entry(name.clone()).or_default() += secs;
                            }
                            let mut map = timings.clone();
                            map.extend(fresh);
                            if let Err(why) = write_timings(&map) {
                                println!("       --record-timings: {why}");
                            }
                        }
                        println!(
                            "       slowest: {}",
                            outputs
                                .iter()
                                .take(8)
                                .map(|(_, test, _, secs, _)| format!("{test} {secs:.1}s"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        );
                        report.step(
                            "cargo test",
                            failed == 0,
                            &format!(
                                "{passed} passed, {failed} failed in {} tests over {} suites, {} workers, {ignored} ignored ({:.1}s)",
                                outputs.len(),
                                exes.len(),
                                workers.min(outputs.len().max(1)),
                                t0.elapsed().as_secs_f64()
                            ),
                            &details
                                .iter()
                                .take(8)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                } else if report.results.iter().all(|(_, ok)| *ok) {
                    report.step("cargo test", false, "no test suite left to run", "");
                }
            }
        }
    }

    // 6. Every stored call of the MANIFEST was asked for. A narrowed run checks only the suites it ran; a full run
    // must account for every snapshot target (item 4).
    if !report.stop() {
        let stats = hermetic.join("stats.txt");
        let narrowed = quick || !only.is_empty();
        let (ok, summary, bad) = snapshot_coverage(&stats, &ran, narrowed, slow);
        report.step("snapshot coverage", ok, &summary, &bad.join("\n"));
    }
    let _ = fs::remove_dir_all(&hermetic);

    // 7. The tool's OWN command-line tests (item 3). They spawn `cargo`, so they cannot run inside the replay PATH: they
    // are a separate `cargo test -p xtask`. `DFO_XTASK_GATE_NESTED` marks this process as a gate already running them, so
    // a nested gate (a test that runs `gate`) does not run the suite again: that is the recursion guard.
    if !report.stop() {
        if std::env::var_os("DFO_XTASK_GATE_NESTED").is_some() {
            report.step(
                "cargo test -p xtask",
                true,
                "skipped: nested gate (the outer run already executes the xtask tests)",
                "",
            );
        } else {
            let t = run_in(
                "cargo",
                &cargo_xtask_test_args(),
                &root(),
                &[("DFO_XTASK_GATE_NESTED", std::ffi::OsStr::new("1"))],
                Some(Duration::from_secs(1800)),
            );
            let summary = strip_ansi(&t.out)
                .lines()
                .filter(|l| l.starts_with("test result:"))
                .map(|l| l.trim_start_matches("test result: ").to_owned())
                .collect::<Vec<_>>()
                .join("; ");
            let text = if t.ok() {
                summary
            } else {
                format!("exit {}", t.status.unwrap_or(-1))
            };
            report.step(
                "cargo test -p xtask",
                t.ok(),
                &text,
                &head_lines(&t.out, lines),
            );
        }
    }

    let failed: Vec<&String> = report
        .results
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(name, _)| name)
        .collect();
    println!(
        "\n{}",
        if failed.is_empty() {
            "GATE PASSED".to_owned()
        } else {
            format!(
                "GATE FAILED: {}",
                failed
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    );
    println!("       total {:.1}s", started.elapsed().as_secs_f64());
    if failed.is_empty() {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The libtest summary is read as `digits word` pairs, so `ok. 1 passed` counts one pass. A zero-match run
    /// and an `#[ignore]`d match are not passes.
    #[test]
    fn a_libtest_summary_is_counted_not_guessed() {
        let counts = parse_libtest("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.01s\n");
        assert_eq!(
            counts,
            LibtestCounts {
                passed: 1,
                failed: 0,
                ignored: 0
            }
        );
        assert!(counts.passed_exactly_one());

        let zero = parse_libtest(
            "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out\n",
        );
        assert!(!zero.passed_exactly_one(), "zero matches is not a pass");

        let ignored = parse_libtest("test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured\n");
        assert!(
            !ignored.passed_exactly_one(),
            "an ignored match is not a pass"
        );

        let failed = parse_libtest("test result: FAILED. 0 passed; 1 failed; 0 ignored\n");
        assert!(!failed.passed_exactly_one());
        assert_eq!(failed.failed, 1);
    }

    /// A full run requires every snapshot target; a narrowed one only the suites it ran.
    #[test]
    fn coverage_requires_every_target_unless_narrowed() {
        // The committed MANIFEST names `cli_theory`; a run that skipped it must fail a FULL run and pass a narrowed one.
        let stats = crate::scratch("coverage-stats");
        let stats_file = stats.join("stats.txt");
        fs::write(&stats_file, "").unwrap();
        let mut ran = BTreeSet::new();
        ran.insert("dfo-forge/tests/round.rs".to_owned());
        let (full_ok, _, full_bad) = snapshot_coverage(&stats_file, &ran, false, false);
        assert!(!full_ok, "a full run that missed cli_theory must fail");
        assert!(
            full_bad.iter().any(|b| b.starts_with("cli_theory:")),
            "{full_bad:?}"
        );
        let _ = fs::remove_dir_all(&stats);
    }

    /// A `--tests` name that matches nothing is refused.
    #[test]
    fn an_unknown_test_target_is_refused() {
        let names: BTreeSet<String> = ["dfo-forge/tests/round.rs".to_owned()]
            .into_iter()
            .collect();
        assert!(narrow_targets(&["round".to_owned()], &names).is_ok());
        let err = narrow_targets(&["typo".to_owned()], &names).unwrap_err();
        assert!(err.contains("no test target named \"typo\""), "{err}");
    }

    /// The gate must never rewrite `Cargo.lock`. A cargo command that may update the lock gets `--locked`, so a stale
    /// lock fails the step instead of silently changing a committed file and then failing some later check for a reason
    /// that is not the real one. `cargo fmt` reads no lock, so it takes no `--locked`.
    #[test]
    fn every_cargo_step_that_can_write_the_lock_is_locked() {
        for (step, args) in [
            ("test --no-run", cargo_test_args(None)),
            (
                "test --no-run (narrow)",
                cargo_test_args(Some(("dfo-core", "round"))),
            ),
            ("clippy", cargo_clippy_args()),
            ("test -p xtask", cargo_xtask_test_args()),
        ] {
            assert!(
                args.iter().any(|a| a == "--locked"),
                "cargo {step} can update Cargo.lock but its arguments are {args:?}"
            );
        }
        assert_eq!(
            cargo_fmt_args(),
            ["fmt", "--check"],
            "fmt takes no --locked"
        );

        // The alias is the other entry point the gate is reached through (`cargo xtask gate`); a rewrite there would
        // happen before the gate's own first step. Read the committed file, not a copy.
        let alias =
            fs::read_to_string(root().join(".cargo/config.toml")).expect(".cargo/config.toml");
        let line = alias
            .lines()
            .find(|l| l.trim_start().starts_with("xtask ="))
            .unwrap_or_else(|| panic!("no xtask alias in .cargo/config.toml:\n{alias}"));
        assert!(
            line.contains("--locked"),
            "the xtask alias runs cargo without --locked: {line}"
        );
    }
}
