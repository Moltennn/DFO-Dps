//! Ported from `test/cliUsage.test.js`: the usage-error contract, as Rust-only assertions.
//!
//! LOCAL INVARIANTS on the port's own binary (no Node, no differential): a usage error exits 2, prints no stack, and
//! names the bad value; an unknown command is reported before any save lookup; commands that read no save run with an
//! empty save folder. The JS snapshots the exact stderr bytes; those live in the CLI snapshot stage, not here.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dfo-forge"))
}

/// A fresh empty user-data root, so no real save is read.
fn empty_root(label: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("dfo-ported-cli-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Saves")).expect("a temp save folder");
    root
}

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    bin()
        .args(args)
        .current_dir(root)
        .env("DAGGER_USER_DATA", root)
        .env("HOME", root)
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANG", "en_US.UTF-8")
        .output()
        .expect("the Rust CLI runs")
}

/// A fresh page path under the temp root: the report page is create-only, so a reused path is a usage error.
fn page(root: &std::path::Path, name: &str) -> String {
    root.join(format!("{name}.html"))
        .to_str()
        .expect("utf-8 page path")
        .to_owned()
}

/// Exit 2, stderr carries `needle`, and no stack frame is printed.
fn usage_error(root: &std::path::Path, args: &[&str], needle: &str) {
    let out = run(root, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(stderr.contains(needle), "{args:?}: {stderr}");
    assert!(
        !stderr.contains("\n    at "),
        "a usage error prints no stack: {stderr}"
    );
}

#[test]
fn version_prints_the_crate_version_and_exits_0() {
    // A binary release is identified by `dfo-forge --version`; the version is the crate's, so the two cannot drift.
    let root = empty_root("version");
    let out = run(&root, &["--version"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert_eq!(
        stdout.trim_end(),
        format!("dfo-forge {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn an_unknown_target_exits_2_and_lists_the_valid_names() {
    let root = empty_root("target");
    usage_error(
        &root,
        &["build", "--theory", "--target", "toguh"],
        "unknown target \"toguh\"",
    );
    let out = run(&root, &["build", "--theory", "--target", "toguh"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    for name in [
        "soft", "tough", "armoured", "human", "boss", "gate", "breach", "ruhn", "skyketch", "abyss",
    ] {
        assert!(stderr.contains(name), "the list names {name}: {stderr}");
    }
}

#[test]
fn validation_errors_exit_2_without_a_stack() {
    let root = empty_root("validation");
    usage_error(&root, &["compare", "--theory"], "compare needs --stat");
    usage_error(
        &root,
        &[
            "scale", "--theory", "--stat", "strength", "--stat", "agility",
        ],
        "one --stat per run",
    );
    usage_error(&root, &["scale", "--theory"], "scale needs --stat");
    usage_error(
        &root,
        &["graph", "--theory", "--series", "skill:abc"],
        "bad skill id",
    );
    usage_error(
        &root,
        &["graph", "--theory", "--series", "foo"],
        "graph series must be",
    );
    usage_error(
        &root,
        &["graph", "--theory", "--series", "stat"],
        "needs an attribute name",
    );
    usage_error(
        &root,
        &["build", "--theory", "--weapon", "999:9"],
        "unknown weapon template 999",
    );
    usage_error(
        &root,
        &["report", "--theory", "--out", "/no/such/dir/x.html"],
        "cannot write /no/such/dir/x.html",
    );
}

#[test]
fn two_bad_flags_name_the_one_the_js_names() {
    // LOCAL INVARIANT (pinned to the JS `validateFlags` order, `src/cli.js:322-390`): with two bad flags the JS
    // reports whichever it checks first. The port must name the same one, not merely fail.
    let root = empty_root("twobad");
    for (args, needle) in [
        (
            // `--weapon` (386) before `--encounter` (387-389).
            &["theory", "--weapon", "999", "--encounter", "x"][..],
            "--weapon: unknown weapon template 999",
        ),
        (
            // `--passive` (365-370) before `--race` (371-373).
            &["build", "--passive", "x", "--race", "y"][..],
            "--passive must be none or one of",
        ),
        (
            // `--trials` (330) before `--top` (331): both numeric, trials is checked first.
            &["build", "--trials", "0", "--top", "0"][..],
            "--trials must be an integer at least 1",
        ),
        (
            // `--race` (371-373) before `--shield` (377-382).
            &["build", "--race", "y", "--shield", "zzz"][..],
            "--race must be one of",
        ),
        (
            // `--game-build` (383-385) before `--weapon` (386).
            &["build", "--game-build", "1", "--weapon", "999"][..],
            "--game-build must be one of",
        ),
    ] {
        let out = run(&root, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(needle), "{args:?}: {stderr}");
    }
}

/// `--race`/`--passive` with a built-in name (`constructor`) and `--swing` with `toString` pass the JS by accident:
/// `THEORY_RACES["constructor"]`, `MARTIAL_PATHS["constructor"]` and `SWING_MODS["toString"]` are inherited members, so
/// the JS `if (!THEORY_RACES[...])` is false and it prices a card (or reads a function as a swing). This port refuses
/// all three by name: a deliberate divergence, pinned to exit 2 here.
#[test]
fn inherited_names_in_race_passive_and_swing_are_refused() {
    let root = empty_root("inherited");
    for (args, needle) in [
        (
            &["build", "--theory", "--race", "constructor"][..],
            "--race must be one of",
        ),
        (
            &["build", "--theory", "--passive", "constructor"][..],
            "--passive must be none or one of",
        ),
        (
            &["build", "--theory", "--swing", "toString"][..],
            "--swing must be random or one of",
        ),
    ] {
        let out = run(&root, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(needle), "{args:?}: {stderr}");
    }
}

#[test]
fn an_unknown_core_exits_2() {
    let root = empty_root("core");
    usage_error(
        &root,
        &["build", "--theory", "--core", "clasic"],
        "unknown core \"clasic\"",
    );
}

#[test]
fn game_build_validates_and_selects_the_shipped_build() {
    let root = empty_root("build");
    usage_error(
        &root,
        &["build", "--theory", "--game-build", "14513"],
        "--game-build must be one of 14512, 14631",
    );
    let plain = run(&root, &["build", "--theory", "--json"]);
    let cut = run(
        &root,
        &["build", "--theory", "--game-build", "14512", "--json"],
    );
    let drift = run(
        &root,
        &["build", "--theory", "--game-build", "14631", "--json"],
    );
    for (label, out) in [("plain", &plain), ("cut", &cut), ("drift", &drift)] {
        assert_eq!(
            out.status.code(),
            Some(0),
            "{label}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert_eq!(
        plain.stdout, drift.stdout,
        "no --game-build is the live build"
    );
    assert_ne!(
        plain.stdout, cut.stdout,
        "14512 moves the card back to the cut"
    );
    let live = String::from_utf8_lossy(&plain.stdout);
    let cut_text = String::from_utf8_lossy(&cut.stdout);
    assert!(
        live.contains("\"gearAdd\""),
        "the live card carries the flat add"
    );
    assert!(
        !cut_text.contains("\"gearAdd\""),
        "and the cut has no such field"
    );
}

#[test]
fn game_build_is_rejected_by_every_command_that_does_not_read_it() {
    let root = empty_root("notread");
    for cmd in ["firmament", "probe", "saves", "doctor", "spells", "spell"] {
        let out = run(&root, &[cmd, "--theory", "--game-build", "14631"]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{cmd}: {stderr}");
        assert!(
            stderr.contains(&format!("--game-build is not read by {cmd}")),
            "{cmd}: {stderr}"
        );
    }
    for cmd in [
        "build",
        "rank",
        "imprints",
        "weapons",
        "skills",
        "enchant-plan",
        "gear-plan",
    ] {
        let p = page(&root, cmd);
        let mut argv = vec![cmd, "--theory", "--game-build", "14631"];
        if matches!(
            cmd,
            "imprints" | "weapons" | "skills" | "enchant-plan" | "gear-plan"
        ) {
            argv.extend(["--out", p.as_str()]);
        }
        let out = run(&root, &argv);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn help_names_every_accepted_target_and_describes_all_data_and_compare() {
    let root = empty_root("help");
    let out = run(&root, &["--help"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    for name in [
        "soft", "tough", "armoured", "human", "boss", "gate", "breach", "ruhn", "skyketch", "abyss",
    ] {
        assert!(text.contains(name), "help names {name}");
    }
    assert!(
        text.contains("scale: every relevant channel"),
        "help describes scale --all's meaning"
    );
    assert!(
        !text.contains("scale/compare every relevant channel"),
        "help does not attribute --all to compare"
    );
    // `--data` is a probe/spell/spells flag, and each is named.
    assert!(text.contains("--data"), "help describes --data");
}

#[test]
fn commands_that_read_no_save_run_with_an_empty_save_folder() {
    let root = empty_root("nosave");
    for (i, args) in [
        &["imprints"][..],
        &["enchant-plan"][..],
        &["firmament", "--build", "bow"][..],
        &["loadout", "--uncapped", "--target", "soft"][..],
        &["weapons"][..],
        &["saves"][..],
        &["doctor"][..],
    ]
    .into_iter()
    .enumerate()
    {
        let p = page(&root, &format!("nosave{i}"));
        let mut argv: Vec<&str> = args.to_vec();
        if !matches!(args[0], "saves" | "doctor") {
            argv.extend(["--out", p.as_str()]);
        }
        let out = run(&root, &argv);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{argv:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn probe_without_a_capture_is_a_usage_error_not_a_save_lookup() {
    let root = empty_root("probe");
    let out = run(&root, &["probe"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("probe: a capture file is required"),
        "{stderr}"
    );
    assert!(!stderr.contains("no saves found"), "{stderr}");
    assert!(!stderr.contains("\n    at "), "{stderr}");
}

#[test]
fn an_unknown_command_is_reported_before_any_save_lookup() {
    let root = empty_root("unknown");
    let out = run(&root, &["buidl"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("unknown command \"buidl\""), "{stderr}");
    assert!(!stderr.contains("no saves found"), "{stderr}");
}

#[test]
fn a_missing_or_named_away_save_is_a_usage_error() {
    let root = empty_root("missing");
    let missing = run(&root, &["build", "--target", "soft"]);
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert_eq!(missing.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("no saves found under"), "{stderr}");
    assert!(stderr.contains("Saves"), "{stderr}");
    assert!(!stderr.contains("\n    at "), "{stderr}");
    let named = run(&root, &["rank", "--save", "nope"]);
    let stderr = String::from_utf8_lossy(&named.stderr);
    assert_eq!(named.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("save \"nope\" not found"), "{stderr}");
    assert!(!stderr.contains("\n    at "), "{stderr}");
}

#[test]
fn star_channels_are_usage_errors() {
    let root = empty_root("star");
    usage_error(
        &root,
        &["build", "--theory", "--star-stat", "strength=99"],
        "Firmament attribute channel is capped",
    );
    usage_error(
        &root,
        &["build", "--theory", "--star-skill", "99=1"],
        "bad skill id",
    );
}

#[test]
fn json_writes_json_and_nothing_else_for_every_command_that_supports_it() {
    let root = empty_root("json");
    for args in [
        &["enchant", "--theory", "--json"][..],
        &["scale", "--theory", "--stat", "strength", "--json"][..],
        &["tradeoff", "--theory", "--json"][..],
        &["build", "--theory", "--json"][..],
        &["theory", "--json"][..],
    ] {
        let out = run(&root, args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        let trimmed = text.trim();
        assert!(
            trimmed.starts_with('{') || trimmed.starts_with('['),
            "{args:?} must print only JSON"
        );
        assert!(trimmed.ends_with('}') || trimmed.ends_with(']'), "{args:?}");
    }
}

#[test]
fn out_is_rejected_where_the_command_writes_no_file() {
    let root = empty_root("noout");
    let p = page(&root, "noout");
    for cmd in ["build", "theory", "compare", "scale", "enchant", "tradeoff"] {
        let out = run(
            &root,
            &[cmd, "--theory", "--stat", "strength", "--out", p.as_str()],
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{cmd}: {stderr}");
        assert!(
            stderr.contains("--out is only for commands that write a file"),
            "{cmd}: {stderr}"
        );
        assert!(
            stderr.contains(&format!("not \"{cmd}\"")),
            "{cmd}: {stderr}"
        );
    }
}

// ── loadoutShortlist.test.js: the shortlist's usage errors ─────────────────

#[test]
fn invalid_shortlist_options_exit_2() {
    let root = empty_root("shortlist");
    for (args, needle) in [
        (&["loadout", "--shortlist=-1"][..], "shortlist"),
        (&["loadout", "--shortlist", "1.5"][..], "shortlist"),
        (&["loadout", "--shortlist", "9999"][..], "eligible"),
        (
            &[
                "loadout",
                "--shortlist",
                "1",
                "--objective",
                "stochastic-relay",
            ][..],
            "uncapped",
        ),
        (
            &[
                "loadout",
                "--shortlist",
                "1",
                "--cap-aware",
                "--objective",
                "kill-probability",
            ][..],
            "stochastic-relay",
        ),
        (
            &["loadout", "--shortlist", "1", "--trials", "999"][..],
            "1000",
        ),
        (
            &[
                "loadout",
                "--shortlist",
                "1",
                "--cap-aware",
                "--health",
                "100",
            ][..],
            "does not apply",
        ),
        (
            &["loadout", "--shortlist", "1", "--health", "0"][..],
            "must be a positive",
        ),
        (
            &["loadout", "--shortlist", "1", "--no-carry"][..],
            "--no-carry does not apply to --shortlist",
        ),
    ] {
        let out = run(&root, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(needle), "{args:?}: {stderr}");
    }
}

// ── objectiveCli.test.js: the objective command's usage refusals ───────────

#[test]
fn objective_usage_errors_exit_2_and_list_the_objective_names() {
    let root = empty_root("objective");
    for (args, needle) in [
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--objective",
                "toString",
            ][..],
            "unknown objective",
        ),
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--objective",
                "stochastic-ttk",
                "--trials",
                "999",
            ][..],
            "at least 1000 trials",
        ),
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--trials",
                "1000.5",
            ][..],
            "integer",
        ),
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--objective",
                "stochastic-relay",
            ][..],
            "not a relay body",
        ),
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--objective",
                "fight",
                "--health",
                "0",
            ][..],
            "positive",
        ),
        (
            &[
                "objective",
                "--theory",
                "--target",
                "soft",
                "--seed",
                "1.25",
            ][..],
            "integer",
        ),
    ] {
        let out = run(&root, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(needle), "{args:?}: {stderr}");
    }
    // The unknown-objective message lists every accepted name.
    let out = run(
        &root,
        &[
            "objective",
            "--theory",
            "--target",
            "soft",
            "--objective",
            "toString",
        ],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    for name in [
        "snapshot",
        "fight",
        "relay",
        "relay-ceiling",
        "stochastic-ttk",
        "stochastic-relay",
        "kill-probability",
    ] {
        assert!(stderr.contains(name), "the list names {name}: {stderr}");
    }
}

#[test]
fn the_objective_cli_refuses_a_boss_gate_or_trait_target_for_sampled_non_relay_objectives() {
    // ORACLE-DERIVED (objectiveCli "refuses a boss, gate or trait target..."): exit 2, names the plain ordinary foe and
    // the supported targets.
    let root = empty_root("objective-foe");
    for args in [
        &[
            "objective",
            "--theory",
            "--target",
            "boss",
            "--health",
            "12000",
            "--objective",
            "stochastic-ttk",
        ][..],
        &[
            "objective",
            "--theory",
            "--target",
            "gate",
            "--objective",
            "kill-probability",
        ][..],
        &[
            "objective",
            "--theory",
            "--target",
            "soft",
            "--traits",
            "curbing",
            "--objective",
            "stochastic-ttk",
        ][..],
    ] {
        let out = run(root.as_path(), args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains("plain ordinary foe"), "{args:?}: {stderr}");
        assert!(
            stderr.contains("supported targets: soft, tough, armoured, human"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn the_existing_build_text_is_unchanged_under_the_cut() {
    // ORACLE-DERIVED (objectiveCli "existing build text is unchanged"): the SHA-256 of `build --theory --target soft
    // --game-build 14512` stdout is a95ba7586582b02bfbd48e2f460f4a1fb0fb1a21b33f41911b98ca755857a9b7 (the JS prints the
    // same bytes). The digest is the vendored cut's text, so the scenario names the cut. The one 14512 text change is
    // TEXT-14631's row label: `mastery / gear` became `Mastery` for BOTH builds, because a build-dependent label differed
    // from the JS in one of the two cases; no number moved.
    let root = empty_root("build-digest");
    let out = run(
        root.as_path(),
        &[
            "build",
            "--theory",
            "--target",
            "soft",
            "--game-build",
            "14512",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let digest = sha256_hex(&out.stdout);
    assert_eq!(
        digest, "a95ba7586582b02bfbd48e2f460f4a1fb0fb1a21b33f41911b98ca755857a9b7",
        "the build text digest"
    );
}

#[test]
fn both_public_json_emitters_carry_procs_before_break_and_its_basis() {
    // ORACLE-DERIVED (durabilityAccounting G6-1): `build --json` and `enchant --json` both carry
    // procsBeforeBreakBasis = "cws-bill-only", and the two procsBeforeBreak figures agree (same weapon, same capacity).
    let root = empty_root("procs-basis");
    let json_of = |args: &[&str]| -> serde_json::Value {
        let out = run(root.as_path(), args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        // `enchant --json` prints its table first, then the document.
        let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
        let at = text.find("\n{").map_or(0, |i| i + 1);
        serde_json::from_str(&text[at..]).unwrap_or_else(|e| panic!("{args:?}: {e}: {text}"))
    };
    let build = json_of(&["build", "--theory", "--json"]);
    let enchant = json_of(&["enchant", "--theory", "--json"]);
    let basis = |doc: &serde_json::Value| {
        doc["result"]["procsBeforeBreakBasis"]
            .as_str()
            .map(str::to_owned)
    };
    assert_eq!(
        basis(&build).as_deref(),
        Some("cws-bill-only"),
        "`build --json`"
    );
    assert_eq!(
        basis(&enchant).as_deref(),
        Some("cws-bill-only"),
        "`enchant --json`"
    );
    let n = |doc: &serde_json::Value| doc["result"]["procsBeforeBreak"].as_f64();
    assert!(
        n(&build).is_some_and(|v| v >= 0.0 && v.fract() == 0.0),
        "the build's procsBeforeBreak is a nonnegative integer"
    );
    assert_eq!(
        n(&build),
        n(&enchant),
        "the same weapon reads the same bill capacity"
    );
}

/// A plain SHA-256 over the bytes (the test crate has no hashing dependency).
fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in sha256(bytes) {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// FIPS 180-4 SHA-256.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

#[test]
fn the_planners_take_game_build_and_a_non_planner_is_unchanged() {
    // ORACLE-DERIVED (planners14631 2-3): every planner command accepts `--game-build 14631` (exit 0), loadout
    // included; a command that is not a planner refuses it by name; and a non-planner's output does not move with the
    // flag at all (it is refused, not silently accepted).
    let root = empty_root("planners-build");
    for cmd in [
        "build",
        "rank",
        "imprints",
        "weapons",
        "skills",
        "enchant-plan",
        "gear-plan",
    ] {
        let p = page(&root, cmd);
        let mut argv = vec![cmd, "--theory", "--game-build", "14631"];
        if matches!(
            cmd,
            "imprints" | "weapons" | "skills" | "enchant-plan" | "gear-plan"
        ) {
            argv.extend(["--out", p.as_str()]);
        }
        let out = run(&root, &argv);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    // `loadout --json` accepts the flag too; it is the slow one, so only the acceptance is pinned here (the row values
    // are the frozen `real_build` vectors). A non-planner is unchanged because it refuses the flag.
    let out = run(
        &root,
        &[
            "loadout",
            "--json",
            "--uncapped",
            "--game-build",
            "14631",
            "--out",
            &page(&root, "loadout"),
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "loadout: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // A command that is not a planner refuses the flag, so its output cannot move with it.
    let out = run(&root, &["saves", "--theory", "--game-build", "14631"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--game-build is not read by saves"));
    // The default (no --game-build) is the LIVE build: `build --json` with no flag prints the same document as
    // `--game-build 14631`, and a different one from `--game-build 14512`.
    let json = |args: &[&str]| -> serde_json::Value {
        let out = run(&root, args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).expect("build --json prints JSON")
    };
    let plain = json(&["build", "--theory", "--json"]);
    let live = json(&["build", "--theory", "--json", "--game-build", "14631"]);
    let cut = json(&["build", "--theory", "--json", "--game-build", "14512"]);
    assert_eq!(plain, live, "no --game-build is the live build");
    assert_ne!(plain, cut, "14512 moves the card to the cut");
}
