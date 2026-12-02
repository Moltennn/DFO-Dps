//! The commands as a user runs them: `cargo xtask <command>` from `rust/`.
//!
//! The heavy tiers (`gate` builds and runs every suite) are `#[ignore]`d here so a plain `cargo test` stays fast; run
//! them with `cargo test -p xtask --test cli -- --ignored`.

use std::process::Command;

/// The binary under test, with stdout and stderr.
fn xtask(args: &[&str]) -> (bool, String) {
    xtask_with_env(args, &[])
}

/// [`xtask`] with extra environment variables set for the child.
fn xtask_with_env(args: &[&str], env: &[(&str, &str)]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command.args(args);
    for (name, value) in env {
        command.env(name, value);
    }
    let out = command.output().expect("the xtask binary runs");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn help_and_a_missing_command_carry_the_usage() {
    let (ok, text) = xtask(&["--help"]);
    assert!(ok, "{text}");
    assert!(text.contains("cargo xtask"), "{text}");
    let (ok, text) = xtask(&[]);
    assert!(!ok);
    assert!(text.contains("usage:"), "{text}");
}

#[test]
fn the_generated_lock_matches_the_committed_tables() {
    let (ok, text) = xtask(&["data", "--check"]);
    assert!(ok, "{text}");
    assert!(text.contains("generated files match"), "{text}");
}

#[test]
fn the_frozen_sample_and_oracle_answers_match_their_manifests() {
    let (ok, text) = xtask(&["frozen"]);
    assert!(ok, "{text}");
    assert!(text.contains("every sha256 and count matches"), "{text}");
    let (ok, text) = xtask(&["frozen", "--oracle"]);
    assert!(ok, "{text}");
    assert!(text.contains("every sha256 and count matches"), "{text}");
}

#[test]
fn the_committed_snapshots_match_their_manifest() {
    let (ok, text) = xtask(&["snapshots", "verify"]);
    assert!(ok, "{text}");
    assert!(text.contains("every sha256 and count matches"), "{text}");
}

#[test]
fn the_dist_records_pin_every_citation() {
    let (ok, text) = xtask(&["dist"]);
    assert!(ok, "{text}");
    assert!(text.contains("every citation resolves"), "{text}");
}

#[test]
fn the_mutator_lists_candidates_for_a_real_file() {
    let (ok, text) = xtask(&["mutate", "round.rs", "--list"]);
    assert!(ok, "{text}");
    assert!(text.contains("candidate mutants in round.rs"), "{text}");
    std::fs::write("/tmp/opencode/mut-rust.txt", &text).ok();
}

/// The candidate list is the JavaScript tool's list: same count, same order for the same seed, same spans.
#[test]
fn the_mutator_lists_the_javascript_tools_mutants() {
    let (ok, text) = xtask(&["mutate", "round.rs", "--list", "--seed", "1"]);
    assert!(ok, "{text}");
    std::fs::write("/tmp/opencode/mut-rust-seed1.txt", &text).ok();
    let first = text
        .lines()
        .find(|l| l.contains("candidate mutants"))
        .unwrap_or("");
    assert_eq!(first, "46 candidate mutants in round.rs", "{text}");
    // Every line after the header is `line:col:len:repl:what`, in the seeded order.
    let rows: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.contains("candidate mutants"))
        .skip(1)
        .collect();
    assert_eq!(rows.len(), 46);
    assert_eq!(rows[0], "66:8:3: >= :'>' -> '>='", "first mutant");
    assert_eq!(rows[45], "102:19:3:1.0:0.0 -> 1", "last mutant");
}

#[test]
fn the_mutator_refuses_a_file_outside_the_core() {
    let (ok, text) = xtask(&["mutate", "no_such_file.rs", "--list"]);
    assert!(!ok);
    assert!(text.contains("not a readable file"), "{text}");
}

/// Item 1: an absolute path, and a `..` climb, are refused before anything is read or written. `Path::join` would
/// silently replace its base for an absolute name, so this is the check that keeps a mutant off a real file.
#[test]
fn the_mutator_refuses_an_escaping_path() {
    for bad in [
        "/etc/passwd",
        "../../dfo-cli/src/main.rs",
        "../Cargo.toml",
        "./round.rs",
    ] {
        let (ok, text) = xtask(&["mutate", bad, "--list"]);
        assert!(!ok, "{bad} must be refused:\n{text}");
        assert!(
            text.contains("relative") || text.contains("climbs out") || text.contains("`.`"),
            "{bad}: {text}"
        );
    }
}

/// Item 6: an unknown flag fails everywhere it is typed, including the JavaScript-tier flag on `cargo xtask gate`.
#[test]
fn unknown_flags_are_refused_by_name() {
    for (args, needle) in [
        (vec!["gate", "--live"], "unknown option --live"),
        (vec!["gate", "--spot", "0.25"], "unknown option --spot"),
        (
            vec!["mutate", "round.rs", "--list", "--full"],
            "unknown option --full",
        ),
        (
            vec!["mutate", "round.rs", "--list", "--no-mem-cap"],
            "unknown option --no-mem-cap",
        ),
        (vec!["data", "--check", "--bogus"], "unknown option --bogus"),
    ] {
        let (ok, text) = xtask(&args);
        assert!(!ok, "{args:?} must be refused:\n{text}");
        assert!(text.contains(needle), "{args:?}: {text}");
    }
}

/// Item 3: `--test-jobs 0` would queue nothing and report a pass; it is refused.
#[test]
fn a_gate_cannot_run_with_zero_workers() {
    let (ok, text) = xtask(&["gate", "--test-jobs", "0"]);
    assert!(!ok, "{text}");
    assert!(text.contains("at least 1"), "{text}");
}

/// Item 6: malformed `--lines` is refused, not silently an empty scope.
#[test]
fn a_malformed_lines_option_fails_the_cli() {
    for bad in ["x", "1-", "0", "3-1", "1-2-3"] {
        let (ok, text) = xtask(&["mutate", "round.rs", "--list", "--lines", bad]);
        assert!(!ok, "--lines {bad:?} must be refused:\n{text}");
        assert!(text.contains("--lines"), "{bad}: {text}");
    }
}

/// Item 4: `--tests` naming something that does not exist fails, even if another name matches.
#[test]
fn a_gate_tests_name_that_matches_nothing_fails() {
    let (ok, text) = xtask(&["gate", "--tests", "round,no_such_suite"]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("no test target named \"no_such_suite\""),
        "{text}"
    );
}

/// Item 10: `--stage` never deletes a user directory; a non-empty one is refused.
#[test]
fn bless_refuses_a_non_empty_stage() {
    let dir = std::env::temp_dir().join(format!("dfo-xtask-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("keep.txt"), "user data").unwrap();
    let stage = dir.to_string_lossy().into_owned();
    let (ok, text) = xtask(&["snapshots", "record", "--from", "rust", "--stage", &stage]);
    assert!(!ok, "{text}");
    assert!(text.contains("not empty"), "{text}");
    // The user's file survived.
    assert_eq!(
        std::fs::read_to_string(dir.join("keep.txt")).unwrap(),
        "user data"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 15: `frozen --update` needs a reason, and `data --lock` without provenance or `--hand-edited` is refused.
#[test]
fn the_manifest_updates_need_a_reason() {
    let (ok, text) = xtask(&["frozen", "--update"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--reason"), "{text}");
    let (ok, text) = xtask(&["data", "--lock", "--hand-edited"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--reason"), "{text}");
}

/// Item 13: a recorder value that is neither `js` nor `rust` is refused by name.
#[test]
fn a_bad_from_value_is_refused() {
    let (ok, text) = xtask(&["snapshots", "record", "--from", "python"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--from wants `js` or `rust`"), "{text}");
}

/// The whole quick tier: fmt, clippy, the manifests, the snapshots, the suite and its coverage.
#[test]
#[ignore]
fn the_quick_gate_passes() {
    let (ok, text) = xtask(&["gate", "--quick"]);
    std::fs::write("/tmp/opencode/gate-quick.log", &text).ok();
    assert!(ok, "{text}");
    assert!(text.contains("GATE PASSED"), "{text}");
    assert!(text.contains("snapshot coverage"), "{text}");
    assert!(text.contains("--quick: "), "{text}");
}

/// The full tier: every suite, no `--quick` skip list. The 6-minute budget is measured here.
#[test]
#[ignore]
fn the_full_gate_passes() {
    let (ok, text) = xtask(&["gate"]);
    std::fs::write("/tmp/opencode/gate-full.log", &text).ok();
    assert!(ok, "{text}");
    assert!(text.contains("GATE PASSED"), "{text}");
    assert!(text.contains("snapshot coverage"), "{text}");
}

/// One mutant on a real file, capped, to prove the pool and the cap work end to end. Line 142 of round.rs has three
/// mutants `tests/round.rs` kills, so a run that writes the wrong path (every mutant "surviving") fails here.
#[test]
#[ignore]
fn a_capped_mutation_sweep_on_one_file() {
    let (ok, text) = xtask(&[
        "mutate",
        "round.rs",
        "--tests",
        "round",
        "--lines",
        "142",
        "--jobs",
        "1",
        "--max-mem",
        "4G",
    ]);
    assert!(ok, "{text}");
    std::fs::write("/tmp/opencode/mutate-one.log", &text).ok();
    assert!(text.contains("file unchanged: true"), "{text}");
    assert!(text.contains("cap 4096 MiB per worker"), "{text}");
    assert!(
        text.contains("3 killed"),
        "the mutants must be applied and killed, not silently skipped:\n{text}"
    );
    assert!(text.contains("0 survived"), "{text}");
}

/// The payload-identity proof (stage D step 3), run while the JavaScript still existed: re-record every CLI snapshot
/// from the Rust binary and compare it with the committed JavaScript-recorded file **by decoded payload**. No move and
/// no add meant every stored answer is the same text; the file bytes were not compared because a gzip container is not
/// portable between recorders (Node zlib writes one, `flate2` another), and the MANIFEST digests the container.
///
/// The proof DIED with the JavaScript (`last-js`): `snapshots check` without `--from rust` refuses because `src/save.js`
/// is gone, and `--from rust` cannot reproduce the reference's answers byte for byte (the program name alone differs,
/// `dfo-forge` vs `dfo-dps`). What still holds, and is what this test now checks, is the deletion's own promise: the
/// JavaScript recorder refuses with a reason naming `src/save.js`, instead of failing on a missing file or, worse,
/// silently recording the Rust binary under the JS recorder's name. `#[ignore]`d because it spawns the `xtask` binary.
#[test]
#[ignore]
fn the_javascript_recorder_refuses_after_the_deletion() {
    let dir = snapshots_dir();
    let before = fingerprint(&dir);
    let (ok, text) = xtask(&["snapshots", "check"]);
    std::fs::write("/tmp/opencode/snapshots-check.log", &text).ok();
    assert!(
        !ok,
        "`snapshots check` must refuse without --from rust now that src/ is gone:\n{text}"
    );
    assert!(
        text.contains("--from js needs src/save.js"),
        "the refusal must name the missing JavaScript, not fail obscurely:\n{text}"
    );
    let after = fingerprint(&dir);
    assert_eq!(
        before, after,
        "a refused `snapshots check` wrote to the snapshot tree"
    );
}

/// Item 13: the Rust recorder (`--from rust`, the mode that survives the JavaScript deletion) never writes on an
/// unchanged tree. It cannot produce the same answers as the JavaScript (the product name alone differs, `dfo-forge` vs
/// `dfo-dps`), so its first pass legitimately reports moves; the guarantee is that an UNDECLARED move writes nothing and
/// the tree keeps every committed byte. A declared change is what writes, and only the files whose payload moved.
#[test]
#[ignore]
fn a_rust_recording_on_an_unchanged_tree_changes_no_file() {
    let dir = snapshots_dir();
    let before = fingerprint(&dir);
    let (ok, text) = xtask(&["snapshots", "record", "--from", "rust"]);
    std::fs::write("/tmp/opencode/snapshots-record-rust.log", &text).ok();
    // An undeclared move is refused, so the run exits 1 — that is the guarantee, not a failure.
    assert!(
        text.contains("refused, nothing written"),
        "the Rust recorder must refuse undeclared moves:\n{text}"
    );
    let _ = ok;
    let after = fingerprint(&dir);
    assert_eq!(
        before, after,
        "a `--from rust` run wrote to the snapshot tree"
    );
}

/// Item 13: the Rust recorder never writes to the tree even when asked to stage, and its staging pass leaves the
/// committed bytes untouched. That is what makes `--from rust` safe to run after the JavaScript is gone.
#[test]
#[ignore]
fn a_staged_rust_recording_leaves_the_tree_untouched() {
    let dir = snapshots_dir();
    let before = fingerprint(&dir);
    let stage = std::env::temp_dir().join(format!("dfo-xtask-rust-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    let (ok, text) = xtask(&[
        "snapshots",
        "record",
        "--from",
        "rust",
        "--stage",
        stage.to_str().expect("utf-8 stage"),
    ]);
    std::fs::write("/tmp/opencode/snapshots-rust-stage.log", &text).ok();
    assert!(
        text.contains("refused, nothing written") || ok,
        "the staging pass must refuse undeclared moves or succeed:\n{text}"
    );
    assert_eq!(
        fingerprint(&dir),
        before,
        "the staging run wrote to the tree"
    );
    let _ = std::fs::remove_dir_all(&stage);
}

/// Every file's bytes under `dir`, sorted: the "the tree did not move" fingerprint.
fn fingerprint(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)
        .expect("the snapshot directory")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        out.push((name, std::fs::read(entry.path()).expect("a readable file")));
    }
    out.sort();
    out
}

/// The gate clears all three inherited tier variables before any step: a value from the caller's shell would point the
/// sample tests at another copy (or the full archive, which is the mutation tool's tier) and prove the wrong thing.
#[test]
fn the_gate_clears_every_inherited_tier_variable() {
    let mut cleared: Vec<String> = Vec::new();
    let line = xtask::gate::clear_tier_env(&mut |name| cleared.push(name.to_owned()));
    assert_eq!(
        cleared,
        ["DFO_VECTORS_DIR", "DFO_FROZEN_DIR", "DFO_FROZEN_OUT"]
    );
    assert_eq!(
        line,
        "vectors: the committed frozen sample (rust/tests/frozen)"
    );
}

fn snapshots_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("dfo-cli")
        .join("tests")
        .join("snapshots")
}
