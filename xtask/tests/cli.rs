//! The commands as a user runs them: `cargo xtask <command>` from the repository root.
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

/// The dev loop builds and runs one named suite, and refuses a name no suite has (a typo must not look like a pass).
/// It is the fast path beside `gate`, not a replacement: it runs no fmt/clippy/manifest step.
#[test]
fn the_loop_runs_one_suite_and_refuses_an_unknown_one() {
    let (ok, text) = xtask(&["test", "round"]);
    assert!(ok, "{text}");
    assert!(text.contains("passed in"), "{text}");
    let (ok, text) = xtask(&["test", "no_such_suite"]);
    assert!(!ok, "{text}");
    assert!(text.contains("no test target named"), "{text}");
}

#[test]
fn the_mutator_lists_candidates_for_a_real_file() {
    let (ok, text) = xtask(&["mutate", "dfo-core/src/round.rs", "--list"]);
    assert!(ok, "{text}");
    assert!(
        text.contains("candidate mutants in dfo-core/src/round.rs"),
        "{text}"
    );
}

/// `clean` prints each tree's size and removes nothing under `--dry-run`; a non-empty repo's `target/` (which a test run
/// always has) must be reported, so a silent no-op cannot pass.
#[test]
fn clean_reports_sizes_and_a_dry_run_removes_nothing() {
    let (ok, text) = xtask(&["clean", "--dry-run"]);
    assert!(ok, "{text}");
    assert!(text.contains("target"), "{text}");
    assert!(text.contains("dry run, nothing removed"), "{text}");
    assert!(
        text.lines().any(|l| l.contains("target: directory")),
        "the build tree is reported with a size:\n{text}"
    );
}

/// The candidate list is the original tool's list: same count, same order for the same seed, same spans.
#[test]
fn the_mutator_lists_the_round_file_mutants() {
    let (ok, text) = xtask(&["mutate", "dfo-core/src/round.rs", "--list", "--seed", "1"]);
    assert!(ok, "{text}");
    let first = text
        .lines()
        .find(|l| l.contains("candidate mutants"))
        .unwrap_or("");
    assert_eq!(
        first, "46 candidate mutants in dfo-core/src/round.rs",
        "{text}"
    );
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
    let (ok, text) = xtask(&["mutate", "dfo-core/src/no_such_file.rs", "--list"]);
    assert!(!ok);
    assert!(text.contains("not a readable file"), "{text}");
}

/// An absolute path, a `..` climb, a bare file name and a third crate are refused before anything is read or written.
/// `Path::join` would silently replace its base for an absolute name, so this is the check that keeps a mutant off a
/// real file.
#[test]
fn the_mutator_refuses_an_escaping_path() {
    for bad in [
        "dfo-core/src/../../dfo-forge/src/main.rs",
        "dfo-core/src/../../../xtask/src/lib.rs",
        "dfo-core/src/../../Cargo.toml",
        "dfo-core/src/./round.rs",
        "dfo-core/src//etc/passwd",
        "dfo-core/round.rs",
        "dfo-forge/main.rs",
        "xtask/src/lib.rs",
        "probe.rs",
        "src/probe.rs",
    ] {
        let (ok, text) = xtask(&["mutate", bad, "--list"]);
        assert!(!ok, "{bad} must be refused:\n{text}");
        assert!(
            text.contains("relative")
                || text.contains("climbs out")
                || text.contains("`.`")
                || text.contains("must name a file as"),
            "{bad}: {text}"
        );
    }
}

/// An unknown flag fails everywhere it is typed, including a removed flag on `cargo xtask gate`.
#[test]
fn unknown_flags_are_refused_by_name() {
    for (args, needle) in [
        (vec!["gate", "--live"], "unknown option --live"),
        (vec!["gate", "--spot", "0.25"], "unknown option --spot"),
        (
            vec!["mutate", "dfo-core/src/round.rs", "--list", "--full"],
            "unknown option --full",
        ),
        (
            vec!["mutate", "dfo-core/src/round.rs", "--list", "--no-mem-cap"],
            "unknown option --no-mem-cap",
        ),
        (vec!["data", "--check", "--bogus"], "unknown option --bogus"),
    ] {
        let (ok, text) = xtask(&args);
        assert!(!ok, "{args:?} must be refused:\n{text}");
        assert!(text.contains(needle), "{args:?}: {text}");
    }
}

/// `--test-jobs 0` would queue nothing and report a pass; it is refused.
#[test]
fn a_gate_cannot_run_with_zero_workers() {
    let (ok, text) = xtask(&["gate", "--test-jobs", "0"]);
    assert!(!ok, "{text}");
    assert!(text.contains("at least 1"), "{text}");
}

/// Malformed `--lines` is refused, not silently an empty scope.
#[test]
fn a_malformed_lines_option_fails_the_cli() {
    for bad in ["x", "1-", "0", "3-1", "1-2-3"] {
        let (ok, text) = xtask(&["mutate", "dfo-core/src/round.rs", "--list", "--lines", bad]);
        assert!(!ok, "--lines {bad:?} must be refused:\n{text}");
        assert!(text.contains("--lines"), "{bad}: {text}");
    }
}

/// `--tests` naming something that does not exist fails, even if another name matches.
#[test]
fn a_gate_tests_name_that_matches_nothing_fails() {
    let (ok, text) = xtask(&["gate", "--tests", "round,no_such_suite"]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("no test target named \"no_such_suite\""),
        "{text}"
    );
}

/// `--stage` never deletes a user directory; a non-empty one is refused.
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

/// `frozen --update` needs a reason, and `data --lock` without provenance or `--hand-edited` is refused.
#[test]
fn the_manifest_updates_need_a_reason() {
    let (ok, text) = xtask(&["frozen", "--update"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--reason"), "{text}");
    let (ok, text) = xtask(&["data", "--lock", "--hand-edited"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--reason"), "{text}");
}

/// A recorder value other than `rust` is refused by name: the Rust binary is the only recorder.
#[test]
fn a_bad_from_value_is_refused() {
    let (ok, text) = xtask(&["snapshots", "record", "--from", "python"]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("--from wants `rust`"),
        "the refusal names the only recorder:\n{text}"
    );
}

/// The whole quick tier: fmt, clippy, the manifests, the snapshots, the suite and its coverage.
#[test]
#[ignore]
fn the_quick_gate_passes() {
    let (ok, text) = xtask(&["gate", "--quick"]);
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
        "dfo-core/src/round.rs",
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
    assert!(text.contains("file unchanged: true"), "{text}");
    assert!(text.contains("cap 4096 MiB per worker"), "{text}");
    assert!(
        text.contains("3 killed"),
        "the mutants must be applied and killed, not silently skipped:\n{text}"
    );
    assert!(text.contains("0 survived"), "{text}");
}

/// One tiny sweep in `dfo-forge/src`, to prove the runner's path rule, the two-crate copy and the `-p dfo-forge` test
/// selection work end to end. Line 51 is this crate's own `--players` refusal, which `cli_hardening`'s new cases kill.
#[test]
#[ignore]
fn a_capped_mutation_smoke_on_a_forge_file() {
    let (ok, text) = xtask(&[
        "mutate",
        "dfo-forge/src/probe.rs",
        "--tests",
        "probe,cli_hardening",
        "--lines",
        "51",
        "--jobs",
        "1",
        "--max-mem",
        "4G",
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("file unchanged: true"), "{text}");
    assert!(text.contains("cap 4096 MiB per worker"), "{text}");
    assert!(
        text.contains("killed"),
        "the mutant must be applied and killed:\n{text}"
    );
    assert!(text.contains("0 survived"), "{text}");
}

/// The payload-identity guarantee, kept without the reference: a recording run over an unchanged tree never writes. It
/// cannot reproduce the committed bytes (the program name alone differs, `dfo-forge` vs `dfo-dps`), so its pass
/// legitimately reports moves; the promise is that an UNDECLARED move writes nothing and the tree keeps every committed
/// byte. A declared change is what writes, and only the files whose payload moved.
#[test]
#[ignore]
fn a_rust_recording_on_an_unchanged_tree_changes_no_file() {
    let dir = snapshots_dir();
    let before = fingerprint(&dir);
    let (_, text) = xtask(&["snapshots", "record", "--from", "rust"]);
    assert!(
        text.contains("keep their committed bytes") || text.contains("no file changed"),
        "the Rust recorder must keep undeclared moves:\n{text}"
    );
    let after = fingerprint(&dir);
    assert_eq!(
        before, after,
        "a `--from rust` run wrote to the snapshot tree"
    );
}

/// The Rust recorder never writes to the tree even when asked to stage, and its staging pass leaves the committed bytes
/// untouched. That is what makes a recording run safe.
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
    assert!(
        text.contains("keep their committed bytes") || ok,
        "the staging pass must keep undeclared moves or succeed:\n{text}"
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
    assert_eq!(line, "vectors: the committed frozen sample (tests/frozen)");
}

/// The docs-only list is read, not copied: CI's tier job and the pre-push hook both parse `xtask/docs-only.paths`, so a
/// new pattern needs one edit. This fails if CI ever reintroduces a second, hand-written copy.
#[test]
fn ci_reads_the_docs_only_list_instead_of_copying_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let patterns = xtask::docs::documentation_paths(&root).expect("docs-only.paths");
    assert!(
        patterns.iter().any(|p| p == "*.md"),
        "every .md file must be documentation only (the dist scan reads them): {patterns:?}"
    );
    assert!(
        patterns.iter().any(|p| p == "docs/**"),
        "the docs tree must be documentation only: {patterns:?}"
    );
    assert!(
        xtask::docs::is_documentation_path(&patterns, "README.md"),
        "README.md must be documentation only"
    );
    assert!(
        !xtask::docs::is_documentation_path(&patterns, "dfo-core/src/lib.rs"),
        "a Rust source is never documentation only"
    );
    let ci = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("ci.yml");
    assert!(
        ci.contains("xtask/docs-only.paths"),
        "ci.yml must read xtask/docs-only.paths for its tier decision"
    );
    // A `paths-ignore` block would be a second copy of the list that nothing compares any more.
    assert!(
        !ci.contains("paths-ignore:"),
        "ci.yml must not carry a paths-ignore list beside xtask/docs-only.paths"
    );
}

/// `*` and `?` are the whole grammar, and `*` crosses a `/` (shell `case` patterns, not pathname expansion):
/// `docs/**` and `docs/*.svg` both cover `docs/a/b.md`-style paths. The test says so, so a future pattern author cannot
/// assume `*.md` is a single segment.
#[test]
fn the_documentation_path_patterns_match_like_shell_case() {
    use xtask::docs::matches;
    assert!(matches("*.md", "README.md"));
    assert!(matches("*.md", "docs/a/b.md"));
    assert!(!matches("*.md", "src/a.rs"));
    assert!(matches("docs/**", "docs/a/b.md"));
    assert!(matches("docs/**", "docs/"));
    assert!(!matches("docs/**", "docs.md"));
    assert!(matches("docs/*.svg", "docs/badge-license-mit.svg"));
    // `*` crosses `/` in a shell `case` pattern, unlike a pathname glob.
    assert!(matches("docs/*.svg", "docs/a/b.svg"));
    assert!(matches("LICENSE", "LICENSE"));
    assert!(!matches("LICENSE", "LICENSE2"));
    assert!(matches("a?c", "abc"));
    assert!(!matches("a?c", "ac"));
}

/// The docs tier end to end. Ignored here so a plain `cargo test -p xtask` stays fast; run it with
/// `cargo test -p xtask --test cli -- --ignored the_docs_tier_passes`, or just `cargo xtask docs`.
#[test]
#[ignore]
fn the_docs_tier_passes() {
    let (ok, text) = xtask(&["docs"]);
    assert!(ok, "{text}");
    assert!(text.contains("docs tier passed"), "{text}");
    assert!(text.contains("dist citations"), "{text}");
    assert!(text.contains("test ported_waivers"), "{text}");
    assert!(text.contains("test third_party_notices"), "{text}");
    assert!(text.contains("Markdown links"), "{text}");
}

/// A stray argument is refused, like every other command.
#[test]
fn the_docs_tier_refuses_an_unknown_option() {
    let (ok, text) = xtask(&["docs", "--live"]);
    assert!(!ok, "{text}");
    assert!(text.contains("unknown option --live"), "{text}");
}

fn snapshots_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("dfo-forge")
        .join("tests")
        .join("snapshots")
}
