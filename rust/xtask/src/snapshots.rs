//! The committed CLI answers (`rust/dfo-cli/tests/snapshots/`): the verify, coverage and re-record commands.
//!
//! `verify` needs no test binary: it checks each `.snap`'s digest and call count against the MANIFEST and parses the
//! file. `record`/`check` build every dfo-cli test target, run it with `DFO_ORACLE=record` into a scratch stage, and
//! assemble one file per target from its sorted `.part` files — the same bytes `tools/snapshots.mjs` assembled.
//!
//! A re-record from the Rust binary can never produce the same *file* as the JavaScript recorder: the answers are the
//! same (payload identity), but a gzip container is not (Node zlib writes `XFL=2, OS=3`; miniz writes a different
//! deflate stream and `OS=255`), and the MANIFEST digest is over the gzip bytes. So `record` compares **decoded** per-test
//! bytes, rewrites only a file whose payload changed, and leaves every other file and MANIFEST row untouched.
//!
//! Byte-identical output only ever comes from the `DFO_SNAPSHOT_STAGE` a test binary wrote (the recording run): a record
//! pass never re-zips an unchanged file.

use crate::{gunzip, gzip, rust_dir, scratch, sha256_hex};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `rust/dfo-cli/tests/snapshots`.
pub fn dir() -> PathBuf {
    rust_dir().join("dfo-cli").join("tests").join("snapshots")
}

/// One snapshot file as test name -> the concatenated bytes of its calls.
type ByTest = BTreeMap<String, Vec<u8>>;

fn parse_line<'a>(bytes: &'a [u8], at: &mut usize) -> Result<&'a str, String> {
    let end = bytes[*at..]
        .iter()
        .position(|b| *b == b'\n')
        .ok_or_else(|| "malformed snapshot file (no newline)".to_owned())?;
    let line = std::str::from_utf8(&bytes[*at..*at + end])
        .map_err(|_| "malformed snapshot file (not UTF-8)".to_owned())?;
    *at += end + 1;
    Ok(line)
}

/// A snapshot file as test name -> the bytes of its calls (`tests/common/snapshot.rs`'s format).
pub fn by_test(bytes: &[u8]) -> Result<ByTest, String> {
    let mut out: ByTest = BTreeMap::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let head = parse_line(bytes, &mut at)?;
        let Some(rest) = head.strip_prefix("#call ") else {
            return Err(format!("malformed snapshot file: `{head}`"));
        };
        let Some((test, _index)) = rest.rsplit_once(' ') else {
            return Err(format!("malformed call header `{head}`"));
        };
        let mut line = parse_line(bytes, &mut at)?.to_owned();
        while line != "#end" {
            if line.starts_with("stdout ")
                || line.starts_with("stderr ")
                || line.starts_with("file ")
            {
                let len: usize = line
                    .rsplit_once(' ')
                    .and_then(|(_, n)| n.parse().ok())
                    .ok_or_else(|| format!("malformed block header `{line}`"))?;
                at += len;
                if bytes.get(at) != Some(&b'\n') {
                    return Err("malformed snapshot file: block length".to_owned());
                }
                at += 1;
            }
            line = parse_line(bytes, &mut at)?.to_owned();
        }
        out.entry(test.to_owned())
            .or_default()
            .extend_from_slice(&bytes[start..at]);
    }
    Ok(out)
}

/// The number of `#call ` headers in a decoded snapshot.
pub fn call_count(bytes: &[u8]) -> usize {
    bytes.windows(6).filter(|w| *w == b"#call ").count()
}

/// One MANIFEST row: file, gzip sha256, call count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub file: String,
    pub sha: String,
    pub calls: usize,
}

/// Parse the MANIFEST: comment lines (including the `# moved` history) kept apart from the rows.
pub fn read_manifest(dir: &Path) -> Result<(Vec<String>, Vec<Row>), String> {
    let path = dir.join("MANIFEST");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut comments = Vec::new();
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            comments.push(line.to_owned());
            continue;
        }
        let f: Vec<&str> = line.split(' ').collect();
        let [file, sha, calls] = f.as_slice() else {
            return Err(format!("{}:{}: malformed row", path.display(), i + 1));
        };
        rows.push(Row {
            file: (*file).to_owned(),
            sha: (*sha).to_owned(),
            calls: calls
                .parse()
                .map_err(|_| format!("{}:{}: bad call count", path.display(), i + 1))?,
        });
    }
    Ok((comments, rows))
}

/// The MANIFEST text for `rows` with the history comments above it.
pub fn manifest_text(comments: &[String], rows: &[Row]) -> String {
    let mut lines: Vec<String> = comments.to_vec();
    for row in rows {
        lines.push(format!("{} {} {}", row.file, row.sha, row.calls));
    }
    format!("{}\n", lines.join("\n"))
}

/// Every committed `.snap`'s digest, call count and parse against the MANIFEST; a file with no row and a row with no
/// file both fail.
pub fn verify() -> Result<String, String> {
    let dir = dir();
    let (_, rows) = read_manifest(&dir)?;
    let mut bad = Vec::new();
    let mut total = 0;
    for row in &rows {
        let path = dir.join(&row.file);
        let packed = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                bad.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if sha256_hex(&packed) != row.sha {
            bad.push(format!("{}: sha256 differs from MANIFEST", row.file));
        }
        let raw = match gunzip(&packed) {
            Ok(raw) => raw,
            Err(e) => {
                bad.push(format!("{}: not readable gzip: {e}", row.file));
                continue;
            }
        };
        let calls = call_count(&raw);
        if calls != row.calls {
            bad.push(format!(
                "{}: {calls} calls, MANIFEST {}",
                row.file, row.calls
            ));
        }
        if let Err(e) = by_test(&raw) {
            bad.push(format!("{}: {e}", row.file));
        }
        total += calls;
    }
    let on_disk: BTreeSet<String> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".snap"))
        .collect();
    for row in &rows {
        if !on_disk.contains(&row.file) {
            bad.push(format!("{}: MANIFEST row, no file", row.file));
        }
    }
    let recorded: BTreeSet<String> = rows.iter().map(|r| r.file.clone()).collect();
    for file in &on_disk {
        if !recorded.contains(file) {
            bad.push(format!("{file}: no MANIFEST row"));
        }
    }
    if bad.is_empty() {
        Ok(format!(
            "{} files, {total} stored calls, every sha256 and count matches MANIFEST",
            rows.len()
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// The recorder a `record` run drives (item 13): the JavaScript until the deletion, the Rust binary after it. The tree
/// is past the deletion now (`last-js`), so `Javascript` exists only to refuse `--from js` with the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorder {
    /// `DFO_ORACLE=record`: the real JS CLI answers, the committed snapshots' original source. Dead since the JavaScript
    /// was deleted (`last-js`); kept so `--from js` refuses with its reason instead of vanishing.
    Javascript,
    /// `DFO_ORACLE=record-rust`: the Rust binary answers through the same store; usable with no `src/`.
    Rust,
}

/// The environment a recording run uses: no game data can reach a snapshot (an empty launcher config, no user data, the
/// synthetic spellbook), and the stage is a scratch directory.
///
/// Item 11: the variables that would change what a recording sees are REMOVED, not merely overridden — an inherited
/// `DAGGER_USER_DATA` would point the run at the player's saves, `DFO_REAL_SPELLS` at the real book, and a stale
/// `DFO_SNAPSHOT_DIR`/`DFO_ORACLE_STATS` at the committed answers. `DFO_ORACLE` is set explicitly, so an inherited value
/// cannot turn the recording back into a replay.
pub fn record_env(stage: &Path, recorder: Recorder) -> Vec<(String, String)> {
    for name in [
        "DAGGER_USER_DATA",
        "DFO_REAL_SPELLS",
        "DFO_ORACLE_STATS",
        "DFO_SNAPSHOT_DIR",
        "DFO_CORE_ORACLE",
        "DFO_VECTORS_DIR",
        "DFO_FROZEN_DIR",
        "PLANNERS_SLOW",
    ] {
        std::env::remove_var(name);
    }
    let config = scratch("snapconfig");
    vec![
        (
            "DFO_ORACLE".to_owned(),
            match recorder {
                Recorder::Javascript => "record".to_owned(),
                Recorder::Rust => "record-rust".to_owned(),
            },
        ),
        (
            "DFO_SNAPSHOT_STAGE".to_owned(),
            stage.to_string_lossy().into_owned(),
        ),
        ("PLANNERS_SLOW".to_owned(), "1".to_owned()),
        (
            "XDG_CONFIG_HOME".to_owned(),
            config.to_string_lossy().into_owned(),
        ),
    ]
}

/// The `--stage DIR` a caller named: it must not exist, or be an empty directory. Never a recursive delete of a user
/// path (item 10): a `--stage` that already holds anything is refused, and the tool writes only into an empty dir.
fn prepare_stage(dir: &Path) -> Result<(), String> {
    match fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(dir).map_err(|e| format!("--stage {}: {e}", dir.display()))
        }
        Err(e) => Err(format!("--stage {}: {e}", dir.display())),
        Ok(entries) => {
            if entries.count() == 0 {
                Ok(())
            } else {
                Err(format!(
                    "--stage {}: the directory is not empty; give a fresh path (it is never deleted for you)",
                    dir.display()
                ))
            }
        }
    }
}

/// A dfo-cli test target: its name and test binary.
struct Target {
    name: String,
    exe: PathBuf,
}

/// `cargo test -p dfo-cli --no-run --message-format=json`, sorted by target name.
fn build() -> Result<Vec<Target>, String> {
    let out = Command::new("cargo")
        .args(["test", "-p", "dfo-cli", "--no-run", "--message-format=json"])
        .current_dir(rust_dir())
        .output()
        .map_err(|e| format!("cargo test --no-run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "build failed\n{}",
            crate::head_lines(&String::from_utf8_lossy(&out.stderr), 25)
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut targets = Vec::new();
    for line in text.lines() {
        if !line.starts_with('{') {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if msg.get("reason").and_then(|r| r.as_str()) != Some("compiler-artifact") {
            continue;
        }
        if !msg
            .get("profile")
            .and_then(|p| p.get("test"))
            .and_then(|t| t.as_bool())
            .unwrap_or(false)
        {
            continue;
        }
        let kind_is_test = msg
            .get("target")
            .and_then(|t| t.get("kind"))
            .and_then(|k| k.as_array())
            .is_some_and(|k| k.iter().any(|v| v.as_str() == Some("test")));
        let (Some(exe), true) = (msg.get("executable").and_then(|e| e.as_str()), kind_is_test)
        else {
            continue;
        };
        let name = msg
            .get("target")
            .and_then(|t| t.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or(exe)
            .to_owned();
        targets.push(Target {
            name,
            exe: PathBuf::from(exe),
        });
    }
    targets.sort_by(|a, b| a.name.cmp(&b.name));
    if targets.is_empty() {
        return Err("no dfo-cli test target was built".to_owned());
    }
    Ok(targets)
}

/// A recorded stage: target name -> assembled bytes (a target that made no JS call has no entry).
type Stage = BTreeMap<String, Vec<u8>>;

/// Targets whose tests assert a DELIBERATE JavaScript/Rust difference, or drive a `node -e` oracle with no Rust
/// equivalent, with the EXACT test names that fail for that reason. The Rust binary cannot be its own oracle for them.
///
/// Matching the test names, not just the target, is the point: a target whose real defect makes a DIFFERENT test fail
/// must still fail the run. A target that exits nonzero with a failing test not named here is a defect.
pub const EXPECTED_RUST_DIFFERENCES: &[(&str, &[&str])] = &[
    ("build", &["build_usage_errors_match_the_js"]),
    ("cli_enchant", &["the_flag_refusals_match_the_js"]),
    (
        "cli_firmament",
        &["firmament_refusals_match_the_js_where_they_can"],
    ),
    (
        "cli_graph",
        &[
            "graph_flags_are_refused_elsewhere",
            "graph_refuses_to_overwrite",
        ],
    ),
    ("cli_imprints", &["imprints_refusals_match_the_js"]),
    (
        "cli_loadout",
        &[
            "the_cli_refuses_a_positional_extra_where_the_js_ignores_it",
            "the_cli_refuses_build_where_the_js_ignores_it",
            "the_cli_refuses_categories_where_the_js_ignores_it",
            "the_cli_refuses_family_where_the_js_ignores_it",
            "the_cli_refuses_series_where_the_js_ignores_it",
            "the_cli_refuses_stat_where_the_js_ignores_it",
            "the_cli_refuses_target_where_the_js_ignores_it",
        ],
    ),
    (
        "cli_report",
        &[
            "report_refusals_match_the_js_where_they_can",
            "report_refuses_to_overwrite",
        ],
    ),
    ("cli_scale", &["scale_flags_are_refused_elsewhere"]),
    (
        "cli_spells",
        &["the_refusals_are_explicit", "spells_refuses_to_overwrite"],
    ),
    (
        "cli_theory",
        &["a_reference_foe_is_refused_instead_of_crashing"],
    ),
    ("compare", &["compare_usage_matches_the_js_cli"]),
    (
        "doctor",
        &["the_program_name_normalisation_cannot_hide_another_difference"],
    ),
    ("firmament", &["renders_the_firmament_page_like_the_js"]),
    ("graph", &["renders_line_charts_and_pages_like_the_js"]),
    (
        "probe",
        &[
            "probe_escapes_capture_derived_text_in_the_page",
            "probe_page_write_is_create_only",
        ],
    ),
    ("report", &["renders_the_report_page_like_the_js"]),
    (
        "save_text_edges",
        &["a_non_number_mod_channel_is_refused_by_name"],
    ),
    (
        "weapons",
        &["the_refusals_are_explicit", "weapons_refuses_to_overwrite"],
    ),
];

/// The expected failing test names for a target, empty when it has none.
pub fn expected_failures(target: &str) -> &'static [&'static str] {
    EXPECTED_RUST_DIFFERENCES
        .iter()
        .find(|(name, _)| *name == target)
        .map(|(_, tests)| *tests)
        .unwrap_or(&[])
}

/// What a non-green target means: `Skip` only when EVERY failing test is one of the target's declared JavaScript/Rust
/// differences, `FailOnly` when that target was named in `--only` (a re-record that cannot happen), and `Fail` for
/// anything else — including a target with no failing test names at all (a build or harness failure, never a difference).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFailure {
    Skip,
    FailOnly,
    Fail,
}

/// The decision for one non-green target. Separated from the run so it is testable without spawning cargo.
pub fn failed_target_decision(
    expected: &[&str],
    failing: &[String],
    named_only: bool,
) -> TargetFailure {
    let all_expected =
        !failing.is_empty() && failing.iter().all(|test| expected.contains(&test.as_str()));
    match (all_expected, named_only) {
        (true, true) => TargetFailure::FailOnly,
        (true, false) => TargetFailure::Skip,
        _ => TargetFailure::Fail,
    }
}

/// The `test NAME ... FAILED` lines of a libtest run: the tests that actually failed.
pub fn failing_tests(out: &str) -> Vec<String> {
    crate::strip_ansi(out)
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("test ")?;
            let name = rest.strip_suffix(" ... FAILED")?;
            Some(name.to_owned())
        })
        .collect()
}

/// Run every selected target against the recording harness and assemble its `.part` files. `stage` keeps the parts
/// (a proof run compares them itself); otherwise the scratch directory is removed.
///
/// With `Recorder::Javascript` every selected target must be green: that is what certifies a stored answer. With
/// `Recorder::Rust` a target on [`EXPECTED_RUST_DIFFERENCES`] may fail (its test compares the port to the JavaScript by
/// design, so both sides are the same program now); it is reported and left untouched. Any other failure is returned as
/// an error, so a genuine defect can never become a silently skipped target.
fn record_stage(
    only: &[String],
    stage: Option<&Path>,
    recorder: Recorder,
) -> Result<StageResult, String> {
    let targets = build()?;
    for name in only {
        if !targets.iter().any(|t| &t.name == name) {
            return Err(format!("--only: no dfo-cli test target \"{name}\""));
        }
    }
    let kept = stage.is_some();
    // `record` already prepared a caller's stage; an internal one is fresh.
    let work = match stage {
        Some(dir) => dir.to_path_buf(),
        None => scratch("snapshots"),
    };
    let stage = work.clone();
    let env = record_env(&stage, recorder);
    let env_refs: Vec<(&str, &std::ffi::OsStr)> = env
        .iter()
        .map(|(n, v)| (n.as_str(), std::ffi::OsStr::new(v)))
        .collect();
    let crate_dir = rust_dir().join("dfo-cli");
    let mut fresh = Stage::new();
    let ran: Vec<&Target> = targets
        .iter()
        .filter(|t| only.is_empty() || only.contains(&t.name))
        .collect();
    let mut failed = Vec::new();
    let mut skipped = Vec::new();
    for target in ran {
        let finished = crate::run_in(
            &target.exe.to_string_lossy(),
            &[],
            &crate_dir,
            &env_refs,
            None,
        );
        if !finished.ok() {
            let tail: Vec<&str> = finished.out.lines().rev().take(60).collect();
            let detail = format!(
                "{}: not green ({:.1}s), nothing written\n{}",
                target.name,
                finished.secs,
                tail.into_iter().rev().collect::<Vec<_>>().join("\n")
            );
            // Item 2: the decision matches the EXACT failing test names of a target's declared differences. A target
            // whose real defect fails a DIFFERENT test is a `Fail`, never a skip.
            let expected = if recorder == Recorder::Rust {
                expected_failures(&target.name)
            } else {
                &[][..]
            };
            let failing = failing_tests(&finished.out);
            match failed_target_decision(expected, &failing, only.contains(&target.name)) {
                TargetFailure::Skip => {
                    skipped.push(target.name.clone());
                    println!(
                        "skipped {}: the only failing tests are its declared JS/Rust differences ({}), so the Rust \
                         binary cannot be its own oracle ({:.1}s); its committed answer stands",
                        target.name,
                        failing.join(", "),
                        finished.secs
                    );
                }
                TargetFailure::FailOnly => {
                    failed.push(format!(
                        "--only {}: this target asserts a deliberate JS/Rust difference and cannot be re-recorded from \
                         the Rust binary",
                        target.name
                    ));
                }
                TargetFailure::Fail => {
                    // Name the failing tests that were NOT declared, so a real defect is visible in one line.
                    let unexpected: Vec<&String> = failing
                        .iter()
                        .filter(|t| !expected.contains(&t.as_str()))
                        .collect();
                    if !unexpected.is_empty() {
                        failed.push(format!(
                            "{}: {} failing test(s) not among its declared JS/Rust differences: {}\n{detail}",
                            target.name,
                            unexpected.len(),
                            unexpected
                                .iter()
                                .map(|t| t.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    } else {
                        failed.push(detail);
                    }
                }
            }
            continue;
        }
        let target_stage = stage.join(&target.name);
        if target_stage.exists() {
            let mut parts: Vec<PathBuf> = fs::read_dir(&target_stage)
                .map_err(|e| format!("{}: {e}", target_stage.display()))?
                .flatten()
                .map(|e| e.path())
                .collect();
            parts.sort();
            let mut bytes = Vec::new();
            for part in &parts {
                bytes.extend_from_slice(
                    &fs::read(part).map_err(|e| format!("{}: {e}", part.display()))?,
                );
            }
            let home = std::env::var_os("HOME").unwrap_or_default();
            let home = home.to_string_lossy();
            if !home.is_empty() && bytes.windows(home.len()).any(|w| w == home.as_bytes()) {
                failed.push(format!(
                    "{}: a recorded answer names the home directory, nothing written",
                    target.name
                ));
                continue;
            }
            println!(
                "green {}: {} calls ({:.1}s)",
                target.name,
                call_count(&bytes),
                finished.secs
            );
            fresh.insert(target.name.clone(), bytes);
        } else {
            println!("green {}: 0 calls ({:.1}s)", target.name, finished.secs);
        }
    }
    if !kept {
        let _ = fs::remove_dir_all(&work);
    }
    if failed.is_empty() {
        Ok(StageResult { fresh, skipped })
    } else {
        Err(failed.join("\n"))
    }
}

/// A recorded stage plus the targets a Rust recording left untouched (they assert a JS/Rust difference).
struct StageResult {
    fresh: Stage,
    skipped: Vec<String>,
}

/// What moved between the committed files and a fresh stage.
pub struct Diff {
    moved: Vec<(String, String, &'static str)>,
    added: Vec<String>,
}

fn diff(
    committed: &BTreeMap<String, Vec<u8>>,
    fresh: &Stage,
    only: &[String],
) -> Result<Diff, String> {
    let in_scope = |file: &str| {
        let target = file.strip_suffix(".snap").unwrap_or(file);
        only.is_empty() || only.iter().any(|n| n == target)
    };
    let mut moved = Vec::new();
    let mut added = Vec::new();
    let mut names: BTreeSet<String> = BTreeSet::new();
    names.extend(committed.keys().cloned());
    names.extend(fresh.keys().map(|n| format!("{n}.snap")));
    for file in names {
        if !in_scope(&file) {
            continue;
        }
        let target = file.strip_suffix(".snap").unwrap_or(&file).to_owned();
        let was = committed
            .get(&file)
            .map(|b| by_test(b))
            .transpose()?
            .unwrap_or_default();
        let now = fresh
            .get(&target)
            .map(|b| by_test(b))
            .transpose()?
            .unwrap_or_default();
        for (test, bytes) in &was {
            match now.get(test) {
                None => moved.push((target.clone(), test.clone(), "removed")),
                Some(now) if now != bytes => moved.push((target.clone(), test.clone(), "changed")),
                Some(_) => {}
            }
        }
        for test in now.keys() {
            if !was.contains_key(test) {
                added.push(format!("{target}::{test}"));
            }
        }
    }
    Ok(Diff { moved, added })
}

/// The committed snapshots, decoded.
fn committed() -> Result<BTreeMap<String, Vec<u8>>, String> {
    let dir = dir();
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !file.ends_with(".snap") {
            continue;
        }
        let packed =
            fs::read(entry.path()).map_err(|e| format!("{}: {e}", entry.path().display()))?;
        let raw = gunzip(&packed).map_err(|e| format!("{file}: {e}"))?;
        out.insert(file, raw);
    }
    Ok(out)
}

/// The flags and options a `snapshots`/`bless` recording run implements.
pub const SNAPSHOTS_FLAGS: [&str; 0] = [];
pub const SNAPSHOTS_OPTS: [&str; 5] = ["only", "moved", "reason", "stage", "from"];

/// Which targets a write may touch (item C): the `--only` names, or every committed/recorded target minus the skipped
/// ones. A skipped target keeps its committed file no matter what `--moved` says.
pub fn write_scope(
    only: &[String],
    before: &BTreeMap<String, Vec<u8>>,
    fresh: &Stage,
    skipped: &[String],
) -> Vec<String> {
    if !only.is_empty() {
        return only.to_vec();
    }
    let all: BTreeSet<String> = before
        .keys()
        .filter_map(|f| f.strip_suffix(".snap").map(str::to_owned))
        .chain(fresh.keys().cloned())
        .collect();
    all.into_iter().filter(|t| !skipped.contains(t)).collect()
}

/// `check`: a record pass that writes nothing and fails if any stored answer would move.
pub fn check(args: &crate::Args) -> i32 {
    record(args, true)
}

/// `record`: run every target, compare by test, refuse an undeclared move and an idle declaration, then write only the
/// files whose payload changed (and their MANIFEST rows). `--stage DIR` keeps the raw `.part` files a proof run reads.
/// `--from rust` records the Rust binary's answers (item 13). `--from js` was the default while `src/` existed; the
/// JavaScript is gone (`last-js`), so it is refused by [`record`] with that reason and `--from rust` is the only recorder.
pub fn record(args: &crate::Args, check_only: bool) -> i32 {
    if let Err(why) = args.validate("snapshots", &SNAPSHOTS_FLAGS, &SNAPSHOTS_OPTS, 1) {
        eprintln!("snapshots: {why}");
        return 2;
    }
    let only = args.list("only");
    let declared = args.list("moved");
    let reason = args.opt("reason");
    let recorder = match args.opt("from").as_deref() {
        None | Some("js") => Recorder::Javascript,
        Some("rust") => Recorder::Rust,
        Some(other) => {
            eprintln!("snapshots: --from wants `js` or `rust`, got {other:?}");
            return 2;
        }
    };
    if recorder == Recorder::Javascript && !crate::js_present() {
        eprintln!(
            "snapshots: --from js needs src/save.js (the JavaScript was deleted); re-record from the Rust binary \
             with `--from rust`"
        );
        return 2;
    }
    if !declared.is_empty() && reason.as_deref().is_none_or(|r| r.starts_with("--")) {
        eprintln!("--moved needs --reason <changelog id>");
        return 2;
    }
    // Item 10: the stage is validated BEFORE any build, so a non-empty user directory is never touched.
    let stage = args
        .opt("stage")
        .map(PathBuf::from)
        .filter(|s| !s.as_os_str().is_empty());
    if let Some(dir) = &stage {
        if let Err(why) = prepare_stage(dir) {
            eprintln!("snapshots: {why}");
            return 2;
        }
    }
    let recorded = match record_stage(&only, stage.as_deref(), recorder) {
        Ok(recorded) => recorded,
        Err(why) => {
            eprintln!("{why}");
            return 1;
        }
    };
    let StageResult { fresh, skipped } = recorded;
    if !skipped.is_empty() {
        println!(
            "{} target(s) left at their committed JavaScript answers: {}",
            skipped.len(),
            skipped.join(", ")
        );
    }
    // Item C: a skipped target never enters diff or write scope. It is not "removed": its committed file is untouched.
    // `--only` on a skipped target is already an error (record_stage returns it as a failure).
    if only.iter().any(|t| skipped.contains(t)) {
        eprintln!(
            "refused, nothing written: {} cannot be re-recorded from the Rust binary",
            only.iter()
                .filter(|t| skipped.contains(t))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 1;
    }
    let before = match committed() {
        Ok(before) => before,
        Err(why) => {
            eprintln!("{why}");
            return 1;
        }
    };
    // Every committed target still in play: the narrowed names, or all of them minus the skipped (which keep their
    // file). A skipped target is NEVER in scope (item C), so a `--moved` that names it cannot delete it.
    let effective_only = write_scope(&only, &before, &fresh, &skipped);
    let diff = match diff(&before, &fresh, &effective_only) {
        Ok(diff) => diff,
        Err(why) => {
            eprintln!("{why}");
            return 1;
        }
    };
    println!(
        "{} tests added, {} moved",
        diff.added.len(),
        diff.moved.len()
    );
    for (target, test, how) in diff.moved.iter().take(40) {
        println!("  {how} {target}::{test}");
    }
    if check_only {
        // Item 2: a check run must say which targets it could NOT verify (the declared JS/Rust differences), so a
        // green `--from rust` check is not read as "every target was re-recorded".
        if !skipped.is_empty() {
            println!(
                "{} target(s) not verified by this check (their failing tests are declared JS/Rust differences): {}",
                skipped.len(),
                skipped.join(", ")
            );
        }
        return i32::from(!diff.moved.is_empty() || !diff.added.is_empty() || !skipped.is_empty());
    }
    let names = |target: &str, test: &str, d: &str| d == target || d == format!("{target}::{test}");
    let plan = plan_write(recorder, &diff, &declared, &names);
    if let Some(refusal) = &plan.refusal {
        eprintln!("{refusal}");
        return 1;
    }
    // Item 1: the JavaScript recorder REFUSES an undeclared move (that is what certifies a stored answer). The Rust
    // recorder cannot prove parity, so instead of refusing it reports the undeclared moves and KEEPS their committed
    // bytes (write only takes the declared and new tests), which is what makes `--from rust` usable for one intended
    // change.
    if !plan.undeclared.is_empty() {
        println!(
            "{} undeclared answer(s) keep their committed bytes (declare one with --moved <target>::<test> to re-record \
             it):",
            plan.undeclared.len()
        );
        for (target, test, how) in plan.undeclared.iter().take(40) {
            println!("  kept {how} {target}::{test}");
        }
    }
    match write(
        &fresh,
        &before,
        &effective_only,
        &declared,
        reason.as_deref(),
        plan.declared_moves,
    ) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    }
}

/// What `record` does with the diff: which moves are undeclared (kept), how many are declared, and what to refuse.
/// Factored out so the decision is testable without spawning cargo or touching the tree.
pub struct WritePlan {
    pub declared_moves: usize,
    pub undeclared: Vec<(String, String, &'static str)>,
    /// A refusal reason, when the run must write nothing; `None` when it may write.
    pub refusal: Option<String>,
}

/// The decision for one record run (item 1): the JavaScript recorder refuses any undeclared move; the Rust recorder keeps
/// the undeclared moves' committed bytes and writes only declared/new ones. A declaration that moved nothing is refused
/// for both (an idle `--moved` is a mistake, not a no-op).
pub fn plan_write(
    recorder: Recorder,
    diff: &Diff,
    declared: &[String],
    names: &dyn Fn(&str, &str, &str) -> bool,
) -> WritePlan {
    let undeclared: Vec<(String, String, &'static str)> = diff
        .moved
        .iter()
        .filter(|(t, test, _)| !declared.iter().any(|d| names(t, test, d)))
        .cloned()
        .collect();
    let declared_moves = diff.moved.len() - undeclared.len();
    let idle: Vec<&String> = declared
        .iter()
        .filter(|d| !diff.moved.iter().any(|(t, test, _)| names(t, test, d)))
        .collect();
    let refusal = if !undeclared.is_empty() && recorder == Recorder::Javascript {
        let targets: BTreeSet<&str> = undeclared.iter().map(|(t, _, _)| t.as_str()).collect();
        Some(format!(
            "refused, nothing written: {} stored answers would move without being declared. If the change is intended, --moved {} --reason <changelog id>",
            undeclared.len(),
            targets.into_iter().collect::<Vec<_>>().join(",")
        ))
    } else if !idle.is_empty() {
        Some(format!(
            "refused, nothing written: declared to move but did not: {}",
            idle.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    } else {
        None
    };
    WritePlan {
        declared_moves,
        undeclared,
        refusal,
    }
}

/// How one target's file is written: which tests take the fresh bytes, which keep the committed ones.
struct Merge {
    /// The bytes to write for the target (the committed ones for every test not moved or added).
    bytes: Vec<u8>,
    /// Whether the file content actually changed.
    changed: bool,
}

/// Merge one target's recorded bytes with its committed file **per test** (item D): take the fresh bytes only for a moved
/// or added test, keep the committed bytes for every other test. That is what lets one intended change be declared
/// without rewriting the rest of the file, and it is why `--moved T::test` changes only that test.
///
/// The committed and fresh bytes are both `#call`-framed; the tests are matched by name. Fresh bytes for a test that the
/// committed file does not have is an addition; a committed test missing from fresh bytes is a removal (the caller has
/// already refused that unless it was declared).
fn merge_target(
    committed: Option<&[u8]>,
    fresh: &[u8],
    declared: &[String],
    target: &str,
) -> Result<Merge, String> {
    let Some(committed) = committed else {
        return Ok(Merge {
            bytes: fresh.to_vec(),
            changed: true,
        });
    };
    let was = by_test(committed)?;
    let declared_test = |test: &str| {
        declared
            .iter()
            .any(|d| d == target || d == &format!("{target}::{test}"))
    };
    // Output follows the COMMITTED order, so an unchanged test keeps its exact position. Tests the fresh recording added
    // are appended in fresh order.
    let mut now = by_test(fresh)?;
    let mut out = Vec::new();
    let mut any_changed = false;
    for (test, old) in &was {
        match now.get(test).map(|b| b.as_slice()) {
            // The test moved: take the fresh bytes only when declared (an undeclared move was refused before this runs).
            Some(fresh_block) if fresh_block != old.as_slice() => {
                if declared_test(test) {
                    out.extend_from_slice(fresh_block);
                    any_changed = true;
                } else {
                    out.extend_from_slice(old);
                }
            }
            Some(fresh_block) => out.extend_from_slice(fresh_block),
            // The test vanished from the recording: a removal. Keep it unless the caller declared it (an undeclared
            // removal was refused before this runs).
            None => {
                if !declared_test(test) {
                    out.extend_from_slice(old);
                } else {
                    any_changed = true;
                }
            }
        }
    }
    // Tests the committed file did not have are additions: always fresh, in the recording's order.
    for (test, fresh_block) in &now {
        if !was.contains_key(test) {
            out.extend_from_slice(fresh_block);
            any_changed = true;
        }
    }
    now.clear();
    Ok(Merge {
        bytes: out,
        changed: any_changed,
    })
}

/// Write the merged payloads and MANIFEST rows; leave every unchanged file byte-identical to the committed one. The
/// merge is per test (item D), so a declared `--moved T::test` rewrites only that test's bytes.
fn write(
    fresh: &Stage,
    before: &BTreeMap<String, Vec<u8>>,
    only: &[String],
    declared: &[String],
    reason: Option<&str>,
    moved: usize,
) -> Result<String, String> {
    let dir = dir();
    let (comments, _) = read_manifest(&dir)?;
    let in_scope = |file: &str| {
        let target = file.strip_suffix(".snap").unwrap_or(file);
        only.is_empty() || only.iter().any(|n| n == target)
    };
    // A target that recorded nothing is a removed answer. That is only legitimate for a target the caller declared (a
    // `--moved T` for a file that vanished); an undeclared one was refused before reaching here.
    for entry in fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !file.ends_with(".snap") || !in_scope(&file) {
            continue;
        }
        let target = file.strip_suffix(".snap").unwrap_or(&file);
        if !fresh.contains_key(target) && declared.iter().any(|d| d == target) {
            fs::remove_file(entry.path()).map_err(|e| format!("{file}: {e}"))?;
        }
    }
    let mut raw_total = 0;
    let mut call_total = 0;
    let mut rewritten = Vec::new();
    for (target, bytes) in fresh {
        let file = format!("{target}.snap");
        let path = dir.join(&file);
        let committed_raw = before.get(&file).map(Vec::as_slice);
        // A removed file whose target disappears is handled above; a target with fresh bytes is merged with its committed
        // file, so only a declared (or new) test takes fresh bytes.
        let merged = merge_target(committed_raw, bytes, declared, target)?;
        // Only a changed PAYLOAD is rewritten: an unchanged answer keeps the committed file (and its container), so a
        // dry run leaves the tree and the MANIFEST untouched.
        let on_disk = fs::read(&path).ok().and_then(|b| gunzip(&b).ok());
        if merged.changed || on_disk.as_deref() != Some(merged.bytes.as_slice()) {
            fs::write(&path, gzip(&merged.bytes)).map_err(|e| format!("{file}: {e}"))?;
            rewritten.push(file);
        }
        raw_total += merged.bytes.len();
        call_total += call_count(&merged.bytes);
    }
    // Nothing changed: not one file byte and not the MANIFEST. This is the "two recordings are identical" claim.
    if rewritten.is_empty() && moved == 0 {
        return Ok(format!(
            "no file changed: {call_total} calls, {raw_total} bytes raw, the tree and MANIFEST are untouched"
        ));
    }
    // Rebuild every row from the bytes on disk: an unchanged file keeps its committed digest, a rewritten one gets its
    // new container's digest.
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".snap"))
        .collect();
    names.sort();
    let mut rows = Vec::new();
    let mut on_disk = 0;
    for file in names {
        let bytes = fs::read(dir.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        let raw = gunzip(&bytes).map_err(|e| format!("{file}: {e}"))?;
        on_disk += bytes.len();
        rows.push(Row {
            file,
            sha: sha256_hex(&bytes),
            calls: call_count(&raw),
        });
    }
    let mut comments = comments;
    if moved > 0 {
        comments.push(format!(
            "# moved {}: {}",
            reason.unwrap_or(""),
            declared.join(",")
        ));
    }
    fs::write(dir.join("MANIFEST"), manifest_text(&comments, &rows))
        .map_err(|e| format!("MANIFEST: {e}"))?;
    Ok(format!(
        "wrote {} files ({} re-encoded), {call_total} calls re-recorded, {raw_total} bytes raw, {on_disk} bytes on disk",
        rows.len(),
        rewritten.len()
    ))
}

/// The scratch a record run used, for the caller that wants its parts (`--stage`).
pub fn stage() -> PathBuf {
    scratch("snapshot-stage")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny snapshot file: two calls of one test, with a stdout block and a file block.
    fn sample() -> Vec<u8> {
        let mut out = Vec::new();
        for i in 0..2 {
            out.extend_from_slice(format!("#call a_test {i}\n").as_bytes());
            out.extend_from_slice(
                b"argv [\"theory\"]\ncwd /tmp\nenv {}\nstdin -\nfixture abc\nexit 0\n",
            );
            out.extend_from_slice(b"stdout 4\nbody");
            out.push(b'\n');
            out.extend_from_slice(b"file root:page.html 3\nabc");
            out.push(b'\n');
            out.extend_from_slice(b"#end\n");
        }
        out
    }

    #[test]
    fn by_test_assembles_the_calls_of_each_test() {
        let parsed = by_test(&sample()).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed["a_test"], sample());
        assert_eq!(call_count(&sample()), 2);
    }

    #[test]
    fn a_malformed_file_is_refused() {
        assert!(by_test(b"#call a 0\nstdout 9\nshort").is_err());
        assert!(by_test(b"not a header\n").is_err());
        assert!(by_test(b"#call a 0\nstdout 4\nbody\n").is_err());
    }

    #[test]
    fn a_changed_test_is_a_move_and_a_new_one_is_an_add() {
        let mut before = BTreeMap::new();
        before.insert("demo.snap".to_owned(), sample());
        let mut fresh = Stage::new();
        let mut changed = sample();
        // A changed answer inside the test *and* a new test.
        let changed_at = changed
            .windows(4)
            .position(|w| w == b"body")
            .expect("the body");
        changed[changed_at] = b'B';
        changed.extend_from_slice(b"#call new_test 0\nargv []\ncwd /tmp\nenv {}\nstdin -\nfixture abc\nexit 0\nstdout 2\nhi\n#end\n");
        fresh.insert("demo".to_owned(), changed);
        let diff = diff(&before, &fresh, &[]).unwrap();
        assert_eq!(diff.moved.len(), 1);
        assert_eq!(diff.moved[0].2, "changed");
        assert_eq!(diff.added, ["demo::new_test"]);
    }

    /// Item C: only an expected difference is skipped, and naming it in `--only` is a failure; a genuine defect always
    /// fails.
    #[test]
    fn a_failing_target_is_skipped_only_when_expected_and_never_when_named() {
        let expected = ["expected_one", "expected_two"];
        let fail = |names: &[&str]| {
            failed_target_decision(
                &expected,
                &names.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                false,
            )
        };
        // Every failing test declared -> Skip.
        assert_eq!(fail(&["expected_one"]), TargetFailure::Skip);
        assert_eq!(fail(&["expected_one", "expected_two"]), TargetFailure::Skip);
        // A failing test NOT declared (a hidden defect) -> Fail, even alongside declared ones.
        assert_eq!(fail(&["real_defect"]), TargetFailure::Fail);
        assert_eq!(fail(&["expected_one", "real_defect"]), TargetFailure::Fail);
        // No failing test names at all (build/harness failure) -> Fail, never Skip.
        assert_eq!(fail(&[]), TargetFailure::Fail);
        // Named in --only: a re-record that cannot happen.
        assert_eq!(
            failed_target_decision(&expected, &["expected_one".to_owned()], true),
            TargetFailure::FailOnly
        );
    }

    /// Item 1: `--from rust` keeps the committed bytes of an undeclared move and plans to write the declared one; the JS
    /// recorder refuses the undeclared move. This exercises record's own decision (`plan_write`), not merge_target alone.
    #[test]
    fn the_rust_recorder_keeps_undeclared_moves_while_the_js_recorder_refuses() {
        let diff = Diff {
            moved: vec![
                (
                    "cli_spell".to_owned(),
                    "declared_test".to_owned(),
                    "changed",
                ),
                ("cli_spell".to_owned(), "other_test".to_owned(), "changed"),
            ],
            added: vec![],
        };
        let names = |t: &str, test: &str, d: &str| d == t || d == format!("{t}::{test}");
        let declared = ["cli_spell::declared_test".to_owned()];

        // Rust: only the declared move is written; the other is kept, not refused.
        let rust = plan_write(Recorder::Rust, &diff, &declared, &names);
        assert!(rust.refusal.is_none(), "{:?}", rust.refusal);
        assert_eq!(rust.declared_moves, 1);
        assert_eq!(rust.undeclared.len(), 1);
        assert_eq!(rust.undeclared[0].1, "other_test");

        // JavaScript: the same undeclared move is a refusal.
        let js = plan_write(Recorder::Javascript, &diff, &declared, &names);
        assert!(js
            .refusal
            .as_deref()
            .is_some_and(|r| r.starts_with("refused, nothing written")));
        assert_eq!(js.declared_moves, 1);

        // An idle declaration is a refusal for both recorders.
        let idle = ["cli_spell::nothing".to_owned()];
        assert!(plan_write(Recorder::Rust, &diff, &idle, &names)
            .refusal
            .is_some());
        assert!(plan_write(Recorder::Javascript, &diff, &idle, &names)
            .refusal
            .is_some());
    }

    /// Item 1 end to end through the write: a declared test takes fresh bytes, an undeclared one keeps committed bytes.
    #[test]
    fn a_rust_write_takes_only_the_declared_test() {
        // Two tests, each two calls; the fresh recording changes both.
        let mut committed = Vec::new();
        for test in ["alpha", "beta"] {
            for i in 0..2 {
                committed.extend_from_slice(format!("#call {test} {i}\n").as_bytes());
                committed.extend_from_slice(
                    b"argv []\ncwd /tmp\nenv {}\nstdin -\nfixture abc\nexit 0\n",
                );
                committed.extend_from_slice(b"stdout 4\nbody");
                committed.push(b'\n');
                committed.extend_from_slice(b"#end\n");
            }
        }
        let fresh = String::from_utf8(committed.clone())
            .unwrap()
            .replace("body", "BODY")
            .into_bytes();
        let before = by_test(&committed).unwrap();
        let now = by_test(&fresh).unwrap();
        let merged = merge_target(
            Some(&committed),
            &fresh,
            &["demo::alpha".to_owned()],
            "demo",
        )
        .unwrap();
        let merged_by_test = by_test(&merged.bytes).unwrap();
        assert_eq!(merged_by_test["alpha"], now["alpha"]);
        assert_eq!(merged_by_test["beta"], before["beta"]);
    }

    /// Item C: a skipped target is never in write scope, so `--moved` naming it cannot delete its file.
    #[test]
    fn a_skipped_target_is_out_of_write_scope() {
        let mut before = BTreeMap::new();
        before.insert("doctor.snap".to_owned(), sample());
        before.insert("round.snap".to_owned(), sample());
        let mut fresh = Stage::new();
        fresh.insert("round".to_owned(), sample());
        let scope = write_scope(&[], &before, &fresh, &["doctor".to_owned()]);
        assert!(!scope.contains(&"doctor".to_owned()), "{scope:?}");
        assert!(scope.contains(&"round".to_owned()), "{scope:?}");
        // With `--only`, the named target is the scope, but `record` refuses a skipped `--only` before this is reached.
        let scope = write_scope(&["round".to_owned()], &before, &fresh, &[]);
        assert_eq!(scope, ["round"]);
    }

    /// Item D: two differences in one target, declare one: only that test's bytes change, the other keeps the committed
    /// bytes. This is the merge that makes `--from rust` usable for a single intended change.
    #[test]
    fn a_declared_move_rewrites_only_that_test() {
        // A file with two tests, each two calls.
        let mut committed = Vec::new();
        for test in ["alpha", "beta"] {
            for i in 0..2 {
                committed.extend_from_slice(format!("#call {test} {i}\n").as_bytes());
                committed.extend_from_slice(
                    b"argv []\ncwd /tmp\nenv {}\nstdin -\nfixture abc\nexit 0\n",
                );
                committed.extend_from_slice(b"stdout 4\nbody");
                committed.push(b'\n');
                committed.extend_from_slice(b"#end\n");
            }
        }
        // The fresh recording changes BOTH tests (`body` -> `BODY` in each).
        let fresh = String::from_utf8(committed.clone())
            .unwrap()
            .replace("body", "BODY")
            .into_bytes();
        let was = by_test(&committed).unwrap();
        let now = by_test(&fresh).unwrap();
        assert_ne!(was["alpha"], now["alpha"]);
        assert_ne!(was["beta"], now["beta"]);

        // Declare only `demo::alpha`; beta keeps its committed bytes.
        let merged = merge_target(
            Some(&committed),
            &fresh,
            &["demo::alpha".to_owned()],
            "demo",
        )
        .unwrap();
        let merged_by_test = by_test(&merged.bytes).unwrap();
        assert_eq!(
            merged_by_test["alpha"], now["alpha"],
            "alpha took the fresh bytes"
        );
        assert_eq!(
            merged_by_test["beta"], was["beta"],
            "beta kept the committed bytes, though the recording differs"
        );
        assert!(merged.changed);
    }

    /// Item C: a target on the expected-difference list is the only kind a Rust recording may skip, and naming it in
    /// `--only` is refused. (The list itself is the contract; this pins that it is non-empty and stable.)
    #[test]
    fn the_expected_rust_differences_are_an_explicit_list() {
        // A target is listed with its EXACT failing test names, so a different failing test is a defect.
        assert_eq!(
            expected_failures("doctor"),
            ["the_program_name_normalisation_cannot_hide_another_difference"]
        );
        assert!(expected_failures("cli_theory")
            .contains(&"a_reference_foe_is_refused_instead_of_crashing"));
        assert!(expected_failures("round").is_empty());
        // A target that is not listed fails no matter what its test is called.
        assert_eq!(expected_failures("no_such_target"), &[] as &[&str]);
    }

    #[test]
    fn an_unchanged_payload_is_not_a_move() {
        let mut before = BTreeMap::new();
        before.insert("demo.snap".to_owned(), sample());
        let mut fresh = Stage::new();
        fresh.insert("demo".to_owned(), sample());
        let diff = diff(&before, &fresh, &[]).unwrap();
        assert!(diff.moved.is_empty() && diff.added.is_empty());
    }

    #[test]
    fn the_manifest_keeps_the_history_and_writes_its_rows() {
        let rows = [
            Row {
                file: "a.snap".to_owned(),
                sha: "00".repeat(32),
                calls: 3,
            },
            Row {
                file: "b.snap".to_owned(),
                sha: "11".repeat(32),
                calls: 5,
            },
        ];
        let comments = ["# header".to_owned(), "# moved abc: a".to_owned()];
        let text = manifest_text(&comments, &rows);
        assert!(text.starts_with("# header\n# moved abc: a\n"));
        assert!(text.contains(&format!("a.snap {} 3", "00".repeat(32))));
    }
}
