//! The cut-over audit's hardening cases, against the recorded JS CLI answers (`last-js`) where the JS has a verdict at
//! all.
//!
//! These are crash/limit paths, not numbers: a range the JS `for (v += step)` never advances (it appends forever), a
//! player group the JS `Array(count - known.length)` cannot index (a `RangeError`, or an OOM), a closed stdout, an
//! argument with an invalid UTF-8 byte, and a corrupt save that names an inherited property or writes a property onto
//! a primitive. The port must exit with a status, never with a panic report; where the JS itself crashes the port
//! keeps the JS crash shape (one message line, exit 1), and where the JS answers, the answers are compared.
//!
//! A missing snapshot panics rather than skips, because a skipped differential proves nothing.

mod common;

use common::{js, rust, temp_root};

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// A tiny offline save, so a corrupt-save case reads a real document shape.
fn save(text: &str) -> String {
    text.to_owned()
}

fn write_save(root: &Path, text: &str) {
    let dir = root.join("Saves").join("SAVE1");
    fs::create_dir_all(&dir).expect("save folder");
    fs::write(dir.join("SaveData.txt"), save(text)).expect("save fixture");
    common::pin_mtime(&dir.join("SaveData.txt"));
}

#[test]
fn a_range_the_js_cannot_price_is_refused() {
    let root = temp_root("range");
    // `1e300..1e300` with the default step: `v + step == v` past 2^53, so the JS loop never advances. Both CLIs had
    // to be stopped by hand; this port refuses the range before it prices a point. The JS half is not run at all: it
    // never terminates (the red test for this guard was waived, see the report).
    for args in [
        &[
            "scale", "--theory", "--stat", "strength", "--from", "1e300", "--to", "1e300",
        ][..],
        &[
            "scale", "--theory", "--skill", "29", "--from", "1e300", "--to", "1e300",
        ][..],
        &[
            "scale", "--theory", "--stat", "strength", "--from", "0", "--to", "1e12", "--step",
            "10",
        ][..],
        &[
            "scale",
            "--theory",
            "--stat",
            "strength",
            "--from=-1e300",
            "--to",
            "1e300",
        ][..],
    ] {
        let got = rust(args, &root);
        assert_eq!(
            got.status.code(),
            Some(2),
            "rust {args:?}: {}",
            String::from_utf8_lossy(&got.stderr)
        );
        assert!(
            String::from_utf8_lossy(&got.stderr).contains("the range "),
            "the refusal names the range: {}",
            String::from_utf8_lossy(&got.stderr)
        );
        assert!(got.stdout.is_empty(), "no card for {args:?}");
    }
    // The graph branch shares `scale_range`, so it refuses the same range.
    let got = rust(
        &[
            "graph",
            "--theory",
            "--series",
            "stat:strength",
            "--from",
            "1e300",
            "--to",
            "1e300",
            "--out",
            root.join("g.html").to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(got.status.code(), Some(2), "graph range");
    assert!(
        String::from_utf8_lossy(&got.stderr).contains("the range "),
        "{}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(!root.join("g.html").exists(), "no page for a refused range");
    // Every range the JS prices still prices, byte for byte: a long legal curve, a fractional step and a cap the step
    // does not land on.
    for args in [
        &[
            "scale", "--theory", "--stat", "strength", "--from", "0", "--to", "400", "--step", "1",
        ][..],
        &[
            "scale", "--theory", "--stat", "agility", "--from", "80", "--to", "120", "--step",
            "7.5",
        ][..],
        &[
            "scale", "--theory", "--stat", "luck", "--from", "97", "--to", "103", "--step", "2",
        ][..],
    ] {
        let want = js(args, &root);
        let got = rust(args, &root);
        assert_eq!(want.status.code(), Some(0), "js {args:?}");
        assert_eq!(got.status.code(), Some(0), "rust {args:?}");
        assert_eq!(
            String::from_utf8_lossy(&got.stdout),
            String::from_utf8_lossy(&want.stdout),
            "stdout differs for {args:?}"
        );
    }
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn a_huge_player_group_is_the_js_range_error() {
    let root = temp_root("players");
    // `Array(Math.max(0, count - known.length))` cannot index 1e15 players. Both CLIs exit 1 with one `RangeError`
    // line; this port reaches it through its fill guard, so nothing is allocated. (`--players` alone cannot produce
    // the count without a capture, so the case is a capture whose gate lists 1e15 fighters.)
    let capture = r#"{"version":1,"build":"players","level":45,"players":1,"samples":[
{"t":0,"boss":{"hp":100,"name":"The Warden","content":"breach"},"gate":{"max":1000,"hp":1000,"fighters":1e15}},
{"t":1000,"boss":{"hp":90,"name":"The Warden","content":"breach"},"gate":{"max":1000,"hp":900,"fighters":1e15}},
{"t":2000,"boss":{"hp":80,"name":"The Warden","content":"breach"},"gate":{"max":1000,"hp":800,"fighters":1e15}}],
"events":[],"chart":null}"#;
    let file = root.join("huge.json");
    fs::write(&file, capture).expect("capture fixture");
    let path = file.to_str().unwrap();
    let want = js(
        &[
            "probe",
            path,
            "--out",
            root.join("js.html").to_str().unwrap(),
        ],
        &root,
    );
    let got = rust(
        &[
            "probe",
            path,
            "--out",
            root.join("rust.html").to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(want.status.code(), Some(1), "js {want:?}");
    assert_eq!(got.status.code(), Some(1), "rust");
    assert_eq!(
        String::from_utf8_lossy(&got.stderr).trim_end(),
        "RangeError: Invalid array length",
        "the port prints one crash line"
    );
    assert!(
        !String::from_utf8_lossy(&got.stderr).contains("panicked"),
        "no panic report: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    // Fifth line: `--players` above the core's fill cap is refused as a usage error here (exit 2, one line), instead
    // of reaching that `RangeError` crash line; a capture's own huge gate still takes the JS path above.
    let small = r#"{"version":1,"build":"players","level":45,"players":1,"samples":[
{"t":0,"boss":{"hp":100,"name":"The Warden","content":"breach"}},
{"t":1000,"boss":{"hp":90,"name":"The Warden","content":"breach"}},
{"t":2000,"boss":{"hp":80,"name":"The Warden","content":"breach"}}],
"events":[],"chart":null}"#;
    let file = root.join("small.json");
    fs::write(&file, small).expect("capture fixture");
    let path = file.to_str().unwrap();
    for players in ["1e6", "1000001", "1e15"] {
        let page = root.join(format!("p-{players}.html"));
        let got = rust(
            &[
                "probe",
                path,
                "--players",
                players,
                "--out",
                page.to_str().unwrap(),
            ],
            &root,
        );
        if players == "1e6" {
            // The cap's own value is still priced: the guard is `>`, not `>=`.
            assert_eq!(got.status.code(), Some(0), "rust --players {players}");
            assert!(page.exists(), "the priced page is written");
            fs::remove_file(&page).expect("the priced page");
            continue;
        }
        assert_eq!(
            got.status.code(),
            Some(2),
            "rust --players {players}: {}",
            String::from_utf8_lossy(&got.stderr)
        );
        let err = String::from_utf8_lossy(&got.stderr);
        assert!(
            err.starts_with("probe: --players must be at most 1000000, got "),
            "a clean refusal for {players}: {err}"
        );
        assert!(!err.contains("panicked"), "no panic report: {err}");
        assert!(got.stdout.is_empty(), "no card for {players}");
        assert!(!page.exists(), "no page for a refused {players}");
    }
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn an_unexpected_panic_keeps_its_full_report() {
    // The panic hook answers only the two JS crash classes. Any other panic is a port bug and must keep the standard
    // Rust report (a `panicked at ...` line and exit 101), not a disguised refusal line and exit 1. A debug build has an
    // env-gated probe that panics inside `main` before any parsing, so this exercises the real hook in the real binary.
    let root = temp_root("panic");
    let got = std::process::Command::new(env!("CARGO_BIN_EXE_dfo-forge"))
        .current_dir(&root)
        .env("DFO_FORGE_PANIC_PROBE", "1")
        .env("HOME", common::home_root())
        .output()
        .expect("the Rust CLI runs");
    assert_eq!(got.status.code(), Some(101), "a panic exit status");
    let err = String::from_utf8_lossy(&got.stderr);
    assert!(
        err.contains("port bug probe: an unexpected panic keeps its full report"),
        "the panic's own message is printed: {err}"
    );
    assert!(
        err.contains("panicked at"),
        "the standard panic report is printed: {err}"
    );
    assert!(
        !err.starts_with("Value::set on a non-object") && !err.starts_with("RangeError:"),
        "a port bug is not disguised as a JS refusal: {err}"
    );
    assert!(got.stdout.is_empty(), "no card from a port bug");
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn an_invalid_utf8_argument_is_a_usage_error() {
    let root = temp_root("utf8");
    // Node decodes argv as UTF-8 and replaces an invalid byte with U+FFFD; `std::env::args` would panic on it. Both
    // CLIs refuse the unknown option and exit 2.
    let bad = std::ffi::OsStr::from_bytes(b"--st\xfft");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_dfo-forge"));
    command.arg(bad).current_dir(&root);
    command.env("HOME", common::home_root());
    command.env("DAGGER_USER_DATA", &root);
    let got = command.output().expect("the Rust CLI runs");
    assert_eq!(got.status.code(), Some(2), "rust invalid utf-8");
    assert!(
        String::from_utf8_lossy(&got.stderr).starts_with("Unknown option '--st"),
        "one usage line: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&got.stderr).contains("panicked"),
        "no panic report"
    );
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn an_out_path_inside_the_game_data_folder_is_refused() {
    // The audit's low gap: a page write could CREATE a new file in the game's user-data folder (an absent `config.json`,
    // a `SaveData.txt` in an empty slot), which a tool that is never a save editor must not do. The
    // JS `writeFileSync` would create it, so this is a local invariant, not a differential.
    let root = temp_root("out-in-data");
    // A valid save, so the command reaches the write rather than a read error.
    write_save(
        &root,
        r#"{"name":"Bob","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    // A page where the launcher config would be created, and one in an empty save slot.
    for target in [
        root.join("config.json"),
        root.join("Saves").join("SAVE7").join("SaveData.txt"),
    ] {
        let got = rust(
            &[
                "report",
                "--save",
                "SAVE1",
                "--out",
                target.to_str().unwrap(),
            ],
            &root,
        );
        assert_eq!(
            got.status.code(),
            Some(2),
            "rust report {}: {}",
            target.display(),
            String::from_utf8_lossy(&got.stderr)
        );
        let err = String::from_utf8_lossy(&got.stderr);
        assert!(err.contains("refusing to write"), "{err}");
        assert!(err.contains("game's data"), "{err}");
        assert!(!err.contains("panicked"), "no panic report");
        assert!(!target.exists(), "nothing is created in the game data");
    }

    // A report page elsewhere in the same user-data folder (the CLI's own supported layout) still writes.
    let ok = root.join("report.html");
    let got = rust(
        &["report", "--save", "SAVE1", "--out", ok.to_str().unwrap()],
        &root,
    );
    assert_eq!(
        got.status.code(),
        Some(0),
        "a page beside the saves writes: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(ok.exists(), "the page is written");
    fs::remove_dir_all(&root).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn a_data_folder_reached_through_a_symlink_still_refuses_its_config() {
    // The canonical comparison must canonicalise the DATA folder too: with `DAGGER_USER_DATA` itself a symlink, the
    // lexical config (`<link>/config.json`) is not the real one, and `--out <real>/config.json` (the launcher config a
    // symlinked data folder would read) used to slip through. LOCAL INVARIANT (a port guard; the JS would create it).
    use std::os::unix::fs::symlink;
    let real = temp_root("data-real");
    write_save(
        &real,
        r#"{"name":"Bob","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    let link = real.with_extension("data-link");
    let _ = fs::remove_file(&link);
    symlink(&real, &link).expect("a symlink standing in for the data folder");
    // `--out` names the REAL config path; the data folder the CLI reads is the LINK.
    let target = real.join("config.json");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_dfo-forge"));
    command
        .args([
            "report",
            "--save",
            "SAVE1",
            "--out",
            target.to_str().unwrap(),
        ])
        .current_dir(&real)
        .env("HOME", common::home_root())
        .env("DAGGER_USER_DATA", &link);
    let got = command.output().expect("the Rust CLI runs");
    assert_eq!(
        got.status.code(),
        Some(2),
        "the real config behind a symlinked data folder is refused: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        String::from_utf8_lossy(&got.stderr).contains("refusing to write"),
        "{}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(!target.exists(), "nothing is created");
    let _ = fs::remove_file(&link);
    fs::remove_dir_all(&real).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn a_symlinked_data_path_is_refused_by_its_canonical_form() {
    // The refusal must compare CANONICAL forms too: a page written through a symlink into the game's saves folder is the
    // same write as the lexical path. A lexical-only check would let `--out <link>/SAVE7/SaveData.txt` create a save.
    // LOCAL INVARIANT (a port guard; the JS `writeFileSync` would create it): the symlinked data path and the slot under
    // it are refused, and nothing is created behind the link.
    use std::os::unix::fs::symlink;
    let root = temp_root("out-symlink");
    write_save(
        &root,
        r#"{"name":"Bob","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    // A link whose name shares NOTHING with the data folder's, pointing AT the data folder.
    let link = root.with_extension("govia-link");
    let _ = fs::remove_file(&link);
    symlink(&root, &link).expect("a symlink to the data root");
    let target = link.join("Saves").join("SAVE7").join("SaveData.txt");
    let got = rust(
        &[
            "report",
            "--save",
            "SAVE1",
            "--out",
            target.to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(
        got.status.code(),
        Some(2),
        "the symlinked save path is refused: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let err = String::from_utf8_lossy(&got.stderr);
    assert!(err.contains("refusing to write"), "{err}");
    assert!(
        !root.join("Saves").join("SAVE7").exists(),
        "nothing is created behind the link"
    );
    let _ = fs::remove_file(&link);
    fs::remove_dir_all(&root).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn a_symlinked_config_parent_is_refused_by_its_canonical_form() {
    // `config.json` may not exist yet, so its PARENT is what a canonical check has to resolve: a link to the data folder
    // makes `<link>/config.json` the launcher config to create. Refused, and nothing is created.
    use std::os::unix::fs::symlink;
    let root = temp_root("out-symlink-config");
    write_save(
        &root,
        r#"{"name":"Bob","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    let link = root.with_extension("cfgvia-link");
    let _ = fs::remove_file(&link);
    symlink(&root, &link).expect("a symlink to the data root");
    let target = link.join("config.json");
    let got = rust(
        &[
            "report",
            "--save",
            "SAVE1",
            "--out",
            target.to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(
        got.status.code(),
        Some(2),
        "the symlinked config path is refused: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        !root.join("config.json").exists(),
        "nothing is created behind the link"
    );
    let _ = fs::remove_file(&link);
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn control_characters_in_a_save_name_are_not_written_to_the_terminal() {
    // LOCAL INVARIANT: a save's `name` reaches the terminal card (`Fight … | <name>` and the doctor's label). An escape
    // byte would drive the terminal; the JS writes it raw. The port substitutes U+FFFD, so the line still prints.
    let root = temp_root("control");
    write_save(
        &root,
        r#"{"name":"Bo\u001b[31mb","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    let got = rust(&["doctor", "--save", "SAVE1"], &root);
    assert_eq!(
        got.status.code(),
        Some(0),
        "doctor: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let out = String::from_utf8_lossy(&got.stdout);
    assert!(
        !out.contains('\u{1b}'),
        "no escape byte reaches the terminal: {out:?}"
    );
    assert!(out.contains('\u{fffd}'), "the byte is shown, not dropped");
    assert!(!String::from_utf8_lossy(&got.stderr).contains("panicked"));
    // A `\r` in the name must be stripped (it rewrites the line on a terminal), shown as U+FFFD too.
    assert!(!out.contains('\r'), "no carriage return reaches the line");
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn a_json_document_is_not_control_stripped() {
    // LOCAL INVARIANT: the control-byte strip is for the TERMINAL card only. `--json` must stay byte-identical to what the
    // card's writer produced, so an escape byte in a save name is the JSON `\u001b` escape, never U+FFFD, and a `\r` is
    // `\r`. Stripping the terminal text globally would corrupt the JSON a GUI parses.
    let root = temp_root("control-json");
    write_save(
        &root,
        r#"{"name":"Bo\u001b\rX","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    );
    let got = rust(&["build", "--save", "SAVE1", "--json"], &root);
    assert_eq!(
        got.status.code(),
        Some(0),
        "build --json: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let out = String::from_utf8_lossy(&got.stdout);
    // The JSON encoder writes the control byte as its `\u` escape; neither the raw byte nor U+FFFD may appear in it.
    assert!(
        out.contains("\\u001b"),
        "the escape byte is the JSON escape: {out}"
    );
    assert!(!out.contains('\u{1b}'), "no raw escape byte: {out}");
    assert!(
        !out.contains('\u{fffd}'),
        "the JSON is not control-stripped: {out}"
    );
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn an_explicit_save_path_names_that_save_not_the_newest_slot() {
    // Pins the resolution order `resolve_save` keeps: a path that exists is read as given, before any slot is looked up
    // by name, so a NEWER slot elsewhere in the folder does not shadow it. (The audit's related change - trying the path
    // before LISTING every `SaveInfo.txt` - has no reachable red on a small fixture: a malformed `SaveInfo.txt` is
    // already ignored by `list_saves`, and only a blocking FIFO would stall it, which is not safe to run. The ordering is
    // verified by reading `resolve_save`; this test keeps the contract it relies on.)
    let root = temp_root("explicit-save");
    let older = root.join("Saves").join("SAVE1");
    fs::create_dir_all(&older).expect("older slot");
    fs::write(
        older.join("SaveData.txt"),
        r#"{"name":"Older","level":1,"stats":{},"skills":[],"items":[]}"#,
    )
    .expect("older save");
    let good_dir = root.join("elsewhere");
    fs::create_dir_all(&good_dir).expect("good folder");
    let good = good_dir.join("SaveData.txt");
    fs::write(
        &good,
        r#"{"name":"Good","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{"strength":50},"skills":[100],"items":[]}"#,
    )
    .expect("good save");
    // Make the OTHER slot the newest, so a listing-then-pick resolver would read it instead.
    common::pin_mtime_at(&older.join("SaveData.txt"), 1_800_000_000);
    common::pin_mtime(&good);
    let got = rust(&["doctor", "--save", good.to_str().unwrap()], &root);
    assert_eq!(
        got.status.code(),
        Some(0),
        "doctor: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    let out = String::from_utf8_lossy(&got.stdout);
    assert!(out.contains("Good"), "the explicit save is read: {out}");
    assert!(!out.contains("Older"), "the newest slot is not read");
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn a_corrupt_save_is_an_error_not_a_panic() {
    let root = temp_root("corrupt");
    // A save whose weapon `templateIndex` names an inherited property: the JS `WEAPONS["constructor"]` is a function,
    // so its card reads nonsense (`Infinity--Infinity`) and exits 0. The port cannot hold a function, so it reads the
    // table miss and prints its own card with exit 0 (never a panic report; the label/number residual is documented).
    let stats = [
        "strength",
        "agility",
        "speed",
        "luck",
        "endurance",
        "willpower",
    ]
    .iter()
    .map(|k| format!("\"{k}\":50"))
    .collect::<Vec<_>>()
    .join(",");
    write_save(
        &root,
        &format!(
            r#"{{"name":"Ctor","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{{{stats}}},"skills":[100],"items":[
{{"group":"Weapons","templateIndex":"constructor","equipSlot":19,"name":"Odd","material":9,"currentCondition":100,"maxCondition":100}}]}}"#
        ),
    );
    let got = rust(&["build"], &root);
    assert_eq!(
        got.status.code(),
        Some(0),
        "rust build: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&got.stderr).contains("panicked"),
        "no panic report"
    );
    assert!(!got.stdout.is_empty(), "a card is printed");

    // `_mods.statMax` is a number: the JS then writes a property onto a primitive and throws a `TypeError` at the graph
    // branch (`c._mods.statMax[id] = ...`). Exit 1 with a line, not a panic report.
    write_save(
        &root,
        &format!(
            r#"{{"name":"Mods","level":30,"raceId":1,"race":"Breton","health":100,"maxHealth":120,
"stats":{{{stats}}},"skills":[100],"items":[
{{"group":"Weapons","templateIndex":121,"equipSlot":19,"name":"Blade","material":9,"currentCondition":100,"maxCondition":100}}],
"_mods":{{"statMax":1}}}}"#
        ),
    );
    let page = root.join("g.html");
    let want = js(
        &[
            "graph",
            "--series",
            "star:strength",
            "--out",
            root.join("j.html").to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(want.status.code(), Some(1), "js graph");
    let got = rust(
        &[
            "graph",
            "--series",
            "star:strength",
            "--out",
            page.to_str().unwrap(),
        ],
        &root,
    );
    assert_eq!(got.status.code(), Some(1), "rust graph");
    assert!(
        String::from_utf8_lossy(&got.stderr).starts_with("Value::set on a non-object:"),
        "one line: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&got.stderr).contains("panicked"),
        "no panic report"
    );
    assert!(!page.exists(), "no page before the crash");
    fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn a_closed_stdout_keeps_the_js_exit_status() {
    // `| head -c1`: Node's `console.log` swallowed the write error and kept its status; a `print!` would panic on the
    // broken pipe. Both CLIs answer 0 here. The reference command string is part of the recorded call's identity, so the
    // stored answer still names the JavaScript CLI it came from, at `last-js`; nothing runs it here.
    let root = temp_root("pipe");
    let rust = env!("CARGO_BIN_EXE_dfo-forge");
    let pipeline = || {
        std::process::Command::new("sh")
            .arg("-c")
            // POSIX sh has no `PIPESTATUS`: the producer's own status is written to a file inside the subshell, which
            // `head` closing the pipe does not touch, and read back after the pipeline. `cat` is not on the gate's PATH.
            .arg(format!(
                "( {rust} rank --theory --top 1000 --json; echo $? > status ) | head -c1 >/dev/null; read s < status; exit \"$s\""
            ))
            .current_dir(&root)
            .env("HOME", common::home_root())
            .env("DAGGER_USER_DATA", &root)
            .output()
            .expect("the pipeline runs")
    };
    // The recorded reference answer replays by default. A recording run stores this pipeline's answer, which runs the
    // Rust binary now (this test's subject is the broken pipe, not the reference), so the recorder has an answer.
    let want = common::js_custom(&root, &root, &["| head -c1", "rank"], &[], &pipeline);
    assert_eq!(
        want.status.code(),
        Some(0),
        "recorded: {}",
        String::from_utf8_lossy(&want.stderr)
    );
    let got = pipeline();
    assert_eq!(
        got.status.code(),
        Some(0),
        "rust: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&got.stderr).contains("panicked"),
        "no panic report"
    );
    fs::remove_dir_all(&root).expect("cleanup");
}

/// `HOME` unset on Linux: Node's `os.homedir()` reads the OS user database, where a relative path would make save
/// discovery read the working directory. The test plants a decoy save under a TEMP `HOME` (never the real one), in a
/// temp fixture root, so a relative or temp-HOME read shows up as that save's unmistakeable name
/// (`PLANTED-HOME-SAVE`) rather than as a guess about paths; pointing `HOME` at the same temp root proves the decoy is
/// loadable at all. With an empty `HOME` both CLIs read that empty path (libuv does not fall back), which is a RELATIVE
/// path in Node - the empty-HOME half therefore stays on its unplanted root (a committed snapshot) and is not used for
/// the trap.
///
/// The expectation cannot be built by running with `HOME` set to the OS home: `std::env::home_dir()` consults `HOME`
/// first, so that would replay the same host listing the code under test reads. Frozen instead: the card's own shape and
/// the decoy's absence.
#[test]
fn home_unset_is_the_os_user_database() {
    let root = temp_root("home");
    let rust = env!("CARGO_BIN_EXE_dfo-forge");
    let run = |root: &Path, home: Option<&str>| {
        let mut command = std::process::Command::new(rust);
        command
            .arg("saves")
            .current_dir(root)
            .env_remove("DAGGER_USER_DATA");
        // One locale for the child, as every other differential spawn does.
        for name in [
            "LC_ALL",
            "LC_CTYPE",
            "LC_NUMERIC",
            "LC_TIME",
            "LC_COLLATE",
            "LC_MONETARY",
            "LC_MESSAGES",
            "LANGUAGE",
        ] {
            command.env_remove(name);
        }
        command
            .env("LC_ALL", "en_US.UTF-8")
            .env("LANG", "en_US.UTF-8")
            .env_remove("XDG_CONFIG_HOME");
        match home {
            Some(value) => command.env("HOME", value),
            None => command.env_remove("HOME"),
        };
        command.output().expect("the CLI runs")
    };
    for home in [None, Some("")] {
        let got = run(&root, home);
        assert_eq!(got.status.code(), Some(0), "rust {home:?}");
        if home.is_none() {
            let text = String::from_utf8_lossy(&got.stdout);
            assert!(
                text.starts_with("Slot   Save                   Character  Modified\n")
                    || text == "No saves found.\n",
                "the saves card's own shape (header or the empty card), got {text:?}"
            );
            // The reference half is a host-dependent listing, so it cannot be a committed answer: the frozen relation
            // above is the expectation.
            continue;
        }
        let want = common::js_custom(&root, &root, &["saves"], &[("HOME", "".as_ref())], &|| {
            run(&root, home)
        });
        assert_eq!(
            want.status.code(),
            Some(0),
            "recorded {home:?}: {}",
            String::from_utf8_lossy(&want.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&got.stdout),
            String::from_utf8_lossy(&want.stdout),
            "the save lists differ for HOME={home:?}: {}",
            String::from_utf8_lossy(&want.stderr)
        );
    }
    fs::remove_dir_all(&root).expect("cleanup");

    // The trap: a decoy save under a TEMP HOME, never the real one. It sits where a relative `.config` read would look
    // (`<cwd>/.config/...`) and where `HOME` points, so setting `HOME` to the temp root is the positive control and
    // running with `HOME` unset in that same root is the assertion: the OS user database's home is not the cwd, so the
    // decoy must not be listed.
    let planted_root = temp_root("home-planted");
    let planted = planted_root
        .join(".config")
        .join("Daggerfall JavaScript")
        .join("Saves")
        .join("SAVE7");
    fs::create_dir_all(&planted).expect("planted save folder");
    fs::write(
        planted.join("SaveInfo.txt"),
        r#"{"saveName":"PLANTED-HOME-SAVE","characterName":"Planted"}"#,
    )
    .expect("planted save");
    fs::write(
        planted.join("SaveData.txt"),
        r#"{"name":"Planted","level":1,"raceId":1,"race":"Breton","health":10,"maxHealth":10,"stats":{},"skills":[],"items":[]}"#,
    )
    .expect("planted save data");
    // The plant is a real save: naming its folder as HOME makes the listing show it, which is what makes the absence
    // below an assertion about where the CLI looked rather than about a path that could never match.
    let home = planted_root.to_str().expect("utf-8 temp root");
    let direct = run(&planted_root, Some(home));
    assert!(
        String::from_utf8_lossy(&direct.stdout).contains("PLANTED-HOME-SAVE"),
        "the planted save must be loadable through HOME ({:?}): {}",
        planted_root,
        String::from_utf8_lossy(&direct.stderr)
    );
    let got = run(&planted_root, None);
    assert_eq!(got.status.code(), Some(0), "rust HOME unset, planted root");
    let text = String::from_utf8_lossy(&got.stdout);
    assert!(
        !text.contains("PLANTED-HOME-SAVE") && !text.contains("SAVE7"),
        "HOME unset read the temp HOME's launcher folder ({planted_root:?}) instead of the OS user database:\n{text}"
    );
    fs::remove_dir_all(&planted_root).expect("cleanup");
}

#[test]
fn build_save_refuses_bad_json_null_and_deep_nesting_without_a_panic_or_a_write() {
    // PORT-ONLY (the JS exits 2): `build --save` refuses a malformed save, a `null` document and a document nested past
    // the parser limit, printing a one-line error and never a panic report; the save file's bytes are unchanged.
    let cases: [(&str, &[u8]); 3] = [
        ("bad-json", b"{not json"),
        ("null-doc", b"null"),
        ("deep", {
            // 200 levels deep: past serde_json's recursion limit.
            static DEEP: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            DEEP.get_or_init(|| {
                let mut v = vec![b'['; 200];
                v.push(b'1');
                v.extend(std::iter::repeat_n(b']', 200));
                v
            })
        }),
    ];
    for (label, bytes) in cases {
        let root = temp_root(label);
        let dir = root.join("Saves").join("SAVE1");
        fs::create_dir_all(&dir).expect("save folder");
        let path = dir.join("SaveData.txt");
        fs::write(&path, bytes).expect("fixture save");
        common::pin_mtime(&path);
        let got = rust(&["build", "--save", "SAVE1"], &root);
        assert_ne!(got.status.code(), Some(0), "{label}: a bad save is refused");
        let stderr = String::from_utf8_lossy(&got.stderr);
        assert!(
            !stderr.contains("panicked"),
            "{label}: no panic report: {stderr}"
        );
        assert!(got.stdout.is_empty(), "{label}: no card for a refused save");
        assert_eq!(
            fs::read(&path).expect("read back"),
            bytes,
            "{label}: the save file is untouched"
        );
        fs::remove_dir_all(&root).expect("cleanup");
    }
}

#[test]
fn a_save_larger_than_the_64_mib_limit_is_refused() {
    // PORT-ONLY: the save reader is bounded at 64 MiB (`saves::MAX_SAVE_BYTES`); one byte past it is refused with a
    // one-line error, no panic, and the file is not written back.
    let root = temp_root("huge");
    let dir = root.join("Saves").join("SAVE1");
    fs::create_dir_all(&dir).expect("save folder");
    let path = dir.join("SaveData.txt");
    // A 64 MiB + 1 file of spaces: valid UTF-8, but far past the bound.
    let mut bytes = vec![b' '; 64 * 1024 * 1024 + 1];
    let last = bytes.len() - 1;
    bytes[0] = b'{';
    bytes[last] = b'}';
    fs::write(&path, &bytes).expect("huge save");
    common::pin_mtime(&path);
    let got = rust(&["build", "--save", "SAVE1"], &root);
    assert_ne!(got.status.code(), Some(0), "a 64 MiB + 1 save is refused");
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert!(!stderr.contains("panicked"), "no panic report: {stderr}");
    assert!(
        stderr.to_lowercase().contains("large") || stderr.to_lowercase().contains("64"),
        "the refusal names the size: {stderr}"
    );
    fs::remove_dir_all(&root).expect("cleanup");
}
