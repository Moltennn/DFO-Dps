//! The CLI differential helpers and the committed-answer store.
//!
//! Every CLI test asked the reference CLI the same way: one locale, one `HOME`, and `DAGGER_USER_DATA` when the case
//! reads or writes a user-data tree. Those calls live here, once, so a test file keeps only its own `same*()`
//! assertions and the arguments it runs.
//!
//! With `DFO_ORACLE` unset (or `snapshot`) the committed snapshots (`snapshot.rs`) answer every call and nothing spawns,
//! so the suite runs on the frozen answers. `record-rust` runs THIS binary and stores its answers through the same
//! store; `record` is the store's own generic recording mode, which `tests/snapshot_replay.rs` drives with a shell
//! oracle. The reference CLI and the tier that ran it are gone (`last-js`), so no mode spawns Node.
//!
//! With `DFO_ORACLE_STATS` set, every replayed call appends one line there; the gate reads those lines for its coverage
//! step.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

/// The repository root: this crate lives at `<repo>/rust/dfo-cli`.
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// A fresh, uniquely labelled temp root (`<temp>/dfo-cli-<label>-<pid>-<n>`), with an empty `Saves` folder. A theory
/// case reads none; a save-backed case writes its own tiny fixture there.
pub fn temp_root(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("dfo-cli-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("Saves")).expect("temp fixture root");
    root
}

/// An empty user-data root shared by the theory cases that take no `--save`: pinned, so the CLI can never read the host
/// launcher config or the player's saves, and one process creates it once.
pub fn pinned_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("dfo-cli-pinned-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Saves")).expect("pinned fixture root");
        root
    })
}

/// A fixture file's mtime is part of the snapshot identity, and one fresher than [`PINNED_MTIME`] makes every call that
/// reads it uncacheable. A case that writes a save, a config or a capture pins it here: any old, fixed stamp is stable,
/// and only a case whose assertion depends on file order (`listSaves` newest first) needs distinct values.
pub fn pin_mtime(path: &Path) {
    pin_mtime_at(path, 1_700_000_000);
}

/// [`pin_mtime`] at an explicit epoch second, for a case whose assertion depends on which of two files is newer.
pub fn pin_mtime_at(path: &Path, secs: u64) {
    fs::File::options()
        .write(true)
        .open(path)
        .expect("fixture file opens")
        .set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .expect("fixture mtime");
}

/// An empty, process-wide `HOME`, pinned for every child so `os.homedir()` discovery can never read the host. A case
/// that needs a home of its own passes `HOME` explicitly.
pub fn home_root() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = std::env::temp_dir().join(format!("dfo-cli-home-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let _ = fs::create_dir_all(&home);
        home
    })
}

/// The page's bytes after a run, then the file is removed so the next CLI can write the same path.
///
/// The product name is normalised here (see [`product_name`]): a page's only name-dependent text is the report footer,
/// and both answers still fail on every other byte.
pub fn take_page(path: &Path) -> Vec<u8> {
    let bytes = fs::read(path).expect("the CLI wrote its page");
    fs::remove_file(path).expect("cleanup the page");
    product_name_bytes(&bytes)
}

/// The ONE text the two CLIs print differently by design: the product name. DFO Forge's CLI says `dfo-forge`; the
/// recorded reference, which is not renamed, says `dfo-dps`. Tests rewrite that exact token in BOTH answers to one
/// canonical marker so a comparison still catches every other byte. Only the program-name positions are rewritten - the
/// `doctor` pin line and the report footer - never a path such as `dfo-dps-report.html` (both CLIs still write that
/// name).
///
/// `the_program_name_normalisation_cannot_hide_another_difference` in `tests/doctor.rs` proves a difference elsewhere
/// still fails.
pub fn product_name(text: &str) -> String {
    text.replace("dfo-dps  |  model ", "PROGRAM  |  model ")
        .replace("dfo-forge  |  model ", "PROGRAM  |  model ")
        .replace("dfo-dps - model from ", "PROGRAM - model from ")
        .replace("dfo-forge - model from ", "PROGRAM - model from ")
}

/// [`product_name`] over a page's bytes; a non-UTF-8 page is returned untouched (no page is, but lossy decoding would
/// hide a real difference).
pub fn product_name_bytes(bytes: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(bytes) {
        Ok(text) => product_name(text).into_bytes(),
        Err(_) => bytes.to_vec(),
    }
}

/// A reference call at the repository root with a fixture root as `DAGGER_USER_DATA`.
pub fn js(args: &[&str], root: &Path) -> Output {
    js_at(
        &repo_root(),
        args,
        Some(root),
        &[("DAGGER_USER_DATA", root.as_os_str())],
        None,
    )
}

/// A reference call at the repository root with the pinned empty user-data root (a `--theory` case).
pub fn js_pinned(args: &[&str]) -> Output {
    js(args, pinned_root())
}

/// A reference call with the fixture root as both cwd and `DAGGER_USER_DATA` (a case that writes its page relative to it).
pub fn js_root(args: &[&str], root: &Path) -> Output {
    js_at(
        root,
        args,
        Some(root),
        &[("DAGGER_USER_DATA", root.as_os_str())],
        None,
    )
}

/// A reference call at the repository root with `DAGGER_USER_DATA`, then `--out <page>`.
pub fn js_page(args: &[&str], page: &Path, root: &Path) -> Output {
    let mut argv: Vec<&str> = args.to_vec();
    argv.push("--out");
    argv.push(page.to_str().expect("utf-8 page path"));
    js(&argv, root)
}

/// A reference call in `cwd`, whose own tree is the fixture root (an explicit capture path is passed in `args`).
pub fn js_cwd(args: &[&str], cwd: &Path) -> Output {
    js_at(cwd, args, Some(cwd), &[], None)
}

/// A reference call in `cwd` with the caller's own env; `root` is the fixture tree the call reads (for the identity).
///
/// The answer comes from the committed store, and `record-rust` runs THIS binary: the reference CLI is gone, so there is
/// no live JavaScript to spawn.
pub fn js_at(
    cwd: &Path,
    args: &[&str],
    root: Option<&Path>,
    env: &[(&str, &OsStr)],
    stdin: Option<&[u8]>,
) -> Output {
    let live = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dfo-forge"));
        command.args(args).current_dir(cwd);
        apply_env(&mut command, env);
        finish(command, stdin)
    };
    run_js(cwd, root, args, env, stdin, &live)
}

/// True when the environment asks the store to record the RUST binary's answers (`DFO_ORACLE=record-rust`).
pub fn recording_rust() -> bool {
    std::env::var("DFO_ORACLE").ok().as_deref() == Some("record-rust")
}

/// A batch call: the store's answer for a program-shaped oracle whose input arrives on stdin, with no fixture root.
///
/// This was a `node -e` program; there is no Rust binary that answers it, so a Rust recording run refuses it by name
/// instead of storing a wrong answer. A replay is all that is possible.
pub fn js_batch(args: &[&str], stdin: &[u8]) -> Output {
    if recording_rust() {
        panic!(
            "DFO_ORACLE=record-rust: this oracle was a `node -e` program with no Rust equivalent; \
             it cannot be re-recorded from the Rust binary"
        );
    }
    let cwd = repo_root();
    let live =
        || panic!("this batch oracle has no live program: its committed answer is the only one");
    run_js(&cwd, None, args, &[], Some(stdin), &live)
}

/// The Rust CLI at the repository root with a fixture root as `DAGGER_USER_DATA`.
pub fn rust(args: &[&str], root: &Path) -> Output {
    rust_at(
        &repo_root(),
        args,
        &[("DAGGER_USER_DATA", root.as_os_str())],
    )
}

/// The Rust CLI at the repository root with the pinned empty user-data root (a `--theory` case).
pub fn rust_pinned(args: &[&str]) -> Output {
    rust(args, pinned_root())
}

/// The Rust CLI with the fixture root as cwd and `DAGGER_USER_DATA`.
pub fn rust_root(args: &[&str], root: &Path) -> Output {
    rust_at(root, args, &[("DAGGER_USER_DATA", root.as_os_str())])
}

/// The Rust CLI in `cwd` with no extra child env.
pub fn rust_cwd(args: &[&str], cwd: &Path) -> Output {
    rust_at(cwd, args, &[])
}

/// The Rust CLI in `cwd` with the caller's own env.
pub fn rust_at(cwd: &Path, args: &[&str], env: &[(&str, &OsStr)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dfo-forge"));
    command.args(args).current_dir(cwd);
    apply_env(&mut command, env);
    command.output().expect("the Rust CLI binary runs")
}

/// One locale for every child: the host's `LC_*` set is dropped and `LC_ALL`/`LANG` pinned, so number grouping cannot
/// move with the host. `HOME` is pinned for the same reason (home discovery, probe).
fn apply_env(command: &mut Command, env: &[(&str, &OsStr)]) {
    for name in LC_VARS {
        command.env_remove(name);
    }
    command
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANG", "en_US.UTF-8")
        .env("HOME", home_root());
    for (name, value) in env {
        command.env(name, value);
    }
}

const LC_VARS: [&str; 14] = [
    "LC_ALL",
    "LC_CTYPE",
    "LC_NUMERIC",
    "LC_TIME",
    "LC_COLLATE",
    "LC_MONETARY",
    "LC_MESSAGES",
    "LC_PAPER",
    "LC_NAME",
    "LC_ADDRESS",
    "LC_TELEPHONE",
    "LC_MEASUREMENT",
    "LC_IDENTIFICATION",
    "LANGUAGE",
];

fn finish(mut command: Command, stdin: Option<&[u8]>) -> Output {
    match stdin {
        None => command.output().expect("the CLI runs"),
        Some(bytes) => {
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut child = command.spawn().expect("the CLI runs");
            child
                .stdin
                .as_mut()
                .expect("piped stdin")
                .write_all(bytes)
                .expect("the call list is written");
            child.wait_with_output().expect("the CLI finishes")
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The store modes, and one line per replayed call for the gate's coverage step.

/// What the environment asks of the store. With `DFO_ORACLE` unset the committed snapshots answer every call.
/// `snapshot` forces the store; `record` writes a part file from whatever the caller's `live` closure runs (a `/bin/sh`
/// oracle in `tests/snapshot_replay.rs`); `record-rust` writes one from the Rust binary.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CacheMode {
    Snapshot,
    Record,
    RecordRust,
}

fn cache_mode() -> CacheMode {
    match std::env::var("DFO_ORACLE").ok().as_deref() {
        Some("snapshot") => CacheMode::Snapshot,
        Some("record") => CacheMode::Record,
        Some("record-rust") => CacheMode::RecordRust,
        Some(other) => panic!("DFO_ORACLE={other:?}: expected snapshot, record or record-rust"),
        None => CacheMode::Snapshot,
    }
}

/// One line per call, appended to `DFO_ORACLE_STATS`; the gate's coverage step reads the file.
pub(super) fn stats(line: &str) {
    let Some(path) = std::env::var_os("DFO_ORACLE_STATS") else {
        return;
    };
    static FILE_LOCK: Mutex<()> = Mutex::new(());
    let _guard = FILE_LOCK.lock();
    if let Ok(mut out) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(PathBuf::from(path))
    {
        // One `write_all` per line: O_APPEND keeps concurrent test binaries' lines whole.
        let _ = out.write_all(format!("{line}\n").as_bytes());
    }
}

/// A reference call the helpers above do not cover (a shell pipeline, an unusual env): `args` and `env` are its identity
/// for the snapshot, and `live` is what a recording run stores. The tests pass the Rust equivalent as `live`, so the
/// Rust binary is the only recorder.
pub fn js_custom(
    cwd: &Path,
    root: &Path,
    args: &[&str],
    env: &[(&str, &OsStr)],
    live: &dyn Fn() -> Output,
) -> Output {
    run_js(cwd, Some(root), args, env, None, live)
}

/// The store's three modes: replay the committed answer, or record a fresh one through `live`.
fn run_js(
    cwd: &Path,
    root: Option<&Path>,
    args: &[&str],
    env: &[(&str, &OsStr)],
    stdin: Option<&[u8]>,
    live: &dyn Fn() -> Output,
) -> Output {
    let call = super::snapshot::Call {
        cwd,
        root,
        args,
        env,
        stdin,
    };
    match cache_mode() {
        CacheMode::Record | CacheMode::RecordRust => super::snapshot::record(&call, live),
        CacheMode::Snapshot => super::snapshot::replay(&call),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4): 60 lines beat a new dependency for the test harness; the first call pins it to two published
// vectors.

fn sha256(data: &[u8]) -> [u8; 32] {
    self_check();
    sha256_raw(data)
}

fn sha256_raw(data: &[u8]) -> [u8; 32] {
    const H0: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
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
    let mut state = H0;
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_be_bytes());
    for chunk in message.chunks(64) {
        let mut words = [0u32; 64];
        for (i, word) in words.iter_mut().take(16).enumerate() {
            let at = 4 * i;
            *word = u32::from_be_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]]);
        }
        for i in 16..64 {
            let s0 = words[i - 15].rotate_right(7)
                ^ words[i - 15].rotate_right(18)
                ^ (words[i - 15] >> 3);
            let s1 = words[i - 2].rotate_right(17)
                ^ words[i - 2].rotate_right(19)
                ^ (words[i - 2] >> 10);
            words[i] = words[i - 16]
                .wrapping_add(s0)
                .wrapping_add(words[i - 7])
                .wrapping_add(s1);
        }
        let mut w = state;
        for i in 0..64 {
            let s1 = w[4].rotate_right(6) ^ w[4].rotate_right(11) ^ w[4].rotate_right(25);
            let ch = (w[4] & w[5]) ^ (!w[4] & w[6]);
            let t1 = w[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(words[i]);
            let s0 = w[0].rotate_right(2) ^ w[0].rotate_right(13) ^ w[0].rotate_right(22);
            let maj = (w[0] & w[1]) ^ (w[0] & w[2]) ^ (w[1] & w[2]);
            let t2 = s0.wrapping_add(maj);
            w[7] = w[6];
            w[6] = w[5];
            w[5] = w[4];
            w[4] = w[3].wrapping_add(t1);
            w[3] = w[2];
            w[2] = w[1];
            w[1] = w[0];
            w[0] = t1.wrapping_add(t2);
        }
        for i in 0..8 {
            state[i] = state[i].wrapping_add(w[i]);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn self_check() {
    static CHECKED: OnceLock<()> = OnceLock::new();
    CHECKED.get_or_init(|| {
        assert_eq!(
            hex(&sha256_raw(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256_raw(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    });
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&sha256(data))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
