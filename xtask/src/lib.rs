//! The Rust replacement for the surviving JavaScript tooling: the gate, the committed snapshot recorder, the generated
//! table lock, the frozen-manifest tools, the dist pin records and the mutation tool.
//!
//! Everything here needs `cargo`, the Rust test binaries and the committed files. Nothing spawns `node`, and no
//! external cargo subcommand is used.
#![deny(unsafe_code)]

pub mod cap;
pub mod clean;
pub mod dist;
pub mod docs;
pub mod gate;
pub mod manifests;
pub mod mutate;
pub mod snapshots;

use std::path::{Component, Path, PathBuf};

/// The repository root (= the workspace root): this tool lives at `<root>/xtask`.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .expect("the repository root exists")
}

/// A fresh scratch directory under the system temp dir, removed by the caller.
pub fn scratch(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("dfo-xtask-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// The gzip -9 bytes of `raw` (the committed form of a snapshot, sample module or oracle answer).
pub fn gzip(raw: &[u8]) -> Vec<u8> {
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut encoder = GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(raw).expect("gzip writes to memory");
    encoder.finish().expect("gzip finishes")
}

/// The decoded bytes of a committed file: gunzipped when it carries the gzip magic, else as they are.
pub fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    use std::io::Read;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut raw)?;
        Ok(raw)
    } else {
        Ok(bytes.to_vec())
    }
}

/// SHA-256 (FIPS 180-4). One routine for every manifest this tool reads or writes, so a digest cannot disagree with
/// itself between commands. `dfo-core`'s tests carry their own copy for the plain-`cargo test` lock check.
pub fn sha256(data: &[u8]) -> [u8; 32] {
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
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_be_bytes());
    let mut state = H0;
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
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(words[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// [`sha256`] as lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// [`sha256`] as lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    hex(&sha256(data))
}

/// The command line after the subcommand: `--name value` options and bare flags.
///
/// [`Args::validate`] is how every command refuses a flag it does not implement: an unknown option fails loudly instead
/// of being silently dropped (a `--live` that changed nothing is the bug this prevents).
pub struct Args {
    argv: Vec<String>,
}

impl Args {
    pub fn new(argv: &[String]) -> Args {
        Args {
            argv: argv.to_vec(),
        }
    }

    /// The raw words, for a command that must look at them itself.
    pub fn words(&self) -> &[String] {
        &self.argv
    }

    /// Check the command line against what this command implements. `flags` are the value-less options, `opts` the
    /// value-taking ones, and `positionals` how many bare words are allowed.
    pub fn validate(
        &self,
        command: &str,
        flags: &[&str],
        opts: &[&str],
        positionals: usize,
    ) -> Result<(), String> {
        let mut bare = 0;
        let mut i = 0;
        while i < self.argv.len() {
            let word = &self.argv[i];
            let Some(name) = word.strip_prefix("--") else {
                bare += 1;
                i += 1;
                continue;
            };
            if flags.contains(&name) {
                i += 1;
                continue;
            }
            if opts.contains(&name) {
                match self.argv.get(i + 1) {
                    Some(value) if !value.starts_with("--") => i += 2,
                    _ => return Err(format!("--{name} needs a value")),
                }
                continue;
            }
            return Err(format!(
                "unknown option --{name} for `{command}`; known flags: {}; known options: {}",
                flags
                    .iter()
                    .map(|f| format!("--{f}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                opts.iter()
                    .map(|o| format!("--{o} <value>"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if bare > positionals {
            return Err(format!(
                "`{command}` takes {positionals} positional argument(s), got {bare}"
            ));
        }
        Ok(())
    }

    pub fn flag(&self, name: &str) -> bool {
        self.argv.iter().any(|a| a == &format!("--{name}"))
    }

    /// The word after `--name`, unless it is missing or another flag.
    pub fn opt(&self, name: &str) -> Option<String> {
        let at = self.argv.iter().position(|a| a == &format!("--{name}"))?;
        let value = self.argv.get(at + 1)?;
        if value.starts_with("--") {
            None
        } else {
            Some(value.clone())
        }
    }

    /// A comma-separated list option, empty words dropped.
    pub fn list(&self, name: &str) -> Vec<String> {
        self.opt(name)
            .map(|text| {
                text.split(',')
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The first positional word, skipping option values. A word right after an `--option` is that option's value and is
    /// never the positional, which is how `rust-mutate.mjs` found `<file>` in `<file> --tests a,b`.
    pub fn positional(&self) -> Option<String> {
        let mut i = 0;
        while i < self.argv.len() {
            let a = &self.argv[i];
            if a.starts_with("--") {
                i += 1;
                // Every long option here takes a value; a value is consumed either way, so a flag whose value is
                // omitted simply leaves the next word for the option, not for the positional.
                if self.argv.get(i).is_some_and(|v| !v.starts_with("--")) {
                    i += 1;
                }
                continue;
            }
            return Some(a.clone());
        }
        None
    }
}

/// A path under `base` from a user-supplied relative name: no absolute path, no `..`, no `.`, no root or prefix. The
/// returned path is inside `base` by construction, so a name can never reach outside it.
pub fn inside(base: &Path, name: &str) -> Result<PathBuf, String> {
    let candidate = Path::new(name);
    if candidate.is_absolute() {
        return Err(format!(
            "{name:?} is absolute; give a path relative to {}",
            base.display()
        ));
    }
    let mut out = base.to_path_buf();
    for component in candidate.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {
                return Err(format!("{name:?} contains `.`; give a plain relative path"))
            }
            Component::ParentDir => {
                return Err(format!(
                    "{name:?} climbs out of {}; give a path inside it",
                    base.display()
                ))
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("{name:?} is not a relative path"))
            }
        }
    }
    if out == base {
        return Err(format!("{name:?} names nothing"));
    }
    Ok(out)
}

/// One finished child: its status, signal and combined output, and how long it ran.
#[derive(Debug)]
pub struct Finished {
    pub status: Option<i32>,
    pub signal: Option<i32>,
    pub out: String,
    pub secs: f64,
    pub timed_out: bool,
}

impl Finished {
    pub fn ok(&self) -> bool {
        self.status == Some(0) && !self.timed_out
    }
}

/// The live children, so a signal can kill every process group: `signal.rs` reads this table from the handler.
pub mod live {
    use std::sync::atomic::{AtomicI32, Ordering};

    /// More concurrent groups than any command here starts; a slot is claimed at spawn and released at exit.
    pub const MAX: usize = 128;
    static PIDS: [AtomicI32; MAX] = [const { AtomicI32::new(0) }; MAX];

    /// Claim a slot for process group `pgid`.
    pub fn add(pgid: u32) -> Option<usize> {
        for (slot, cell) in PIDS.iter().enumerate() {
            if cell
                .compare_exchange(0, pgid as i32, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                return Some(slot);
            }
        }
        None
    }

    /// Release a slot claimed by [`add`].
    pub fn remove(slot: usize) {
        PIDS[slot].store(0, Ordering::SeqCst);
    }

    /// The process groups alive right now.
    pub fn groups() -> Vec<i32> {
        PIDS.iter()
            .map(|cell| cell.load(Ordering::SeqCst))
            .filter(|pid| *pid != 0)
            .collect()
    }
}

/// SIGKILL one process group, by `kill(2)` (never a `kill` program: the gate's PATH has none). Shared by the timeout and
/// the signal handler, so there is one way a group dies.
#[allow(unsafe_code)]
fn kill_group(pgid: u32) {
    // `kill(2)` is async-signal-safe and needs no program on PATH.
    unsafe {
        libc::kill(-(pgid as libc::pid_t), libc::SIGKILL);
    }
}

/// SIGINT/SIGTERM: kill every live child process group, then exit 130. A handler is the only way to reap children the
/// moment the user interrupts, so the comment on [`run_in`] ("the caller's signal handler reaps its children too") is
/// true rather than aspirational.
#[allow(unsafe_code)]
mod signal {
    use std::sync::Once;

    extern "C" fn handle(sig: i32) {
        // `kill(2)` is async-signal-safe; nothing here allocates or locks.
        for pgid in super::live::groups() {
            super::kill_group(pgid as u32);
        }
        unsafe { libc::_exit(128 + sig) }
    }

    /// Install the handler once per process.
    pub fn install() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| unsafe {
            libc::signal(libc::SIGINT, handle as *const () as libc::sighandler_t);
            libc::signal(libc::SIGTERM, handle as *const () as libc::sighandler_t);
        });
    }
}

/// Run `cmd args` with `env` added to this process's environment, in `cwd`, killing the whole process group after
/// `timeout`. Every child is its own process group, and a SIGINT/SIGTERM handler kills them all, so neither a timeout nor
/// an interrupt can leave a runaway mutant behind.
///
/// stdout and stderr are drained by their own threads as the child writes, so a child that prints more than a pipe
/// buffer cannot block (and a build log is never mistaken for a hang).
pub fn run_in(
    cmd: &str,
    args: &[String],
    cwd: &std::path::Path,
    env: &[(&str, &std::ffi::OsStr)],
    timeout: Option<std::time::Duration>,
) -> Finished {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    signal::install();
    let started = std::time::Instant::now();
    let mut command = Command::new(cmd);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    for (name, value) in env {
        command.env(name, value);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            return Finished {
                status: None,
                signal: None,
                out: format!("{cmd}: {e}"),
                secs: started.elapsed().as_secs_f64(),
                timed_out: false,
            }
        }
    };
    let pgid = child.id();
    let slot = live::add(pgid);
    // Each reader sends every chunk it reads back over a channel, so the wait can be bounded without losing bytes: a
    // grandchild that called `setsid`/`setpgid` leaves the group, keeps the pipe open, and would block a plain `join()`
    // forever. Chunks already read are delivered before the grace expires; only the tail written after it is lost, and the
    // output then carries a truncation marker. The threads are detached (a detached thread does not stop the process from
    // exiting), so a bound costs nothing else.
    let (tx, rx) = std::sync::mpsc::channel();
    let mut readers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    let mut streams: Vec<&'static str> = Vec::new();
    let mut take = |name: &'static str, pipe: Option<Box<dyn Read + Send>>| {
        if let Some(mut pipe) = pipe {
            let tx = tx.clone();
            streams.push(name);
            readers.push(std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match pipe.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.send((name, buf[..n].to_vec())).is_err() {
                                return;
                            }
                        }
                    }
                }
                let _ = tx.send((name, Vec::new()));
            }));
        }
    };
    take(
        "stdout",
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    take(
        "stderr",
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let mut timed_out = false;
    let deadline = timeout.map(|t| started + t);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if deadline.is_some_and(|deadline| std::time::Instant::now() >= deadline) {
                    timed_out = true;
                    // Kill BEFORE waiting: `wait()` on a live group leader never returns.
                    kill_group(pgid);
                    let _ = child.kill();
                    break child.wait().ok();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => break None,
        }
    };
    // Kill the group on EVERY path, not only on a timeout: a grandchild that outlived a leader which exited normally
    // still holds this process's stdout/stderr pipes, and a plain `join()` would wait for an EOF nobody sends.
    // `kill(2)` needs no program (the gate's PATH has no `kill`); ESRCH is fine, the group is already gone.
    kill_group(pgid);
    let _ = child.kill();
    drop(tx);
    // Bounded join: wait a short grace after the kill (enough for the group's pipes to drain), accumulating each
    // reader's chunks as they arrive. A stream whose reader is still blocked at the deadline gets the truncation marker,
    // so a short output can never be mistaken for a complete one.
    let mut parts: std::collections::BTreeMap<&'static str, Vec<u8>> =
        streams.iter().map(|name| (*name, Vec::new())).collect();
    let mut done: std::collections::BTreeSet<&'static str> = std::collections::BTreeSet::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while done.len() < streams.len() {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left) {
            Ok((name, bytes)) if bytes.is_empty() => {
                done.insert(name);
            }
            Ok((name, bytes)) => parts.entry(name).or_default().extend_from_slice(&bytes),
            Err(_) => break,
        }
    }
    for name in streams.iter().filter(|n| !done.contains(*n)) {
        let buf = parts.entry(*name).or_default();
        buf.extend_from_slice(b"\n[output truncated: reader still open]\n");
    }
    // A reader still blocked here belongs to a process that left the group; detaching its thread is the only safe stop.
    // shortcut: a `setsid` grandchild escapes the group kill, so its reader thread stays blocked until that process exits
    // (one leaked thread per escaped process). Its bytes up to the deadline are kept; later output is lost and marked.
    drop(readers);
    if let Some(slot) = slot {
        live::remove(slot);
    }
    use std::os::unix::process::ExitStatusExt;
    let stdout = parts.remove("stdout").unwrap_or_default();
    let stderr = parts.remove("stderr").unwrap_or_default();
    Finished {
        status: status.and_then(|s| s.code()),
        signal: status.and_then(|s| s.signal()),
        out: format!(
            "{}{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        ),
        secs: started.elapsed().as_secs_f64(),
        timed_out,
    }
}

/// [`run_in`] in [`root`] with this process's environment.
pub fn run(cmd: &str, args: &[String], timeout: Option<std::time::Duration>) -> Finished {
    run_in(cmd, args, &root(), &[], timeout)
}

/// The first `n` non-blank lines of `text`, with ANSI colour removed.
pub fn head_lines(text: &str, n: usize) -> String {
    let stripped = strip_ansi(text);
    stripped
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(n)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Drop ANSI SGR sequences, so a failure excerpt is readable and comparable.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The physical memory in bytes, from `/proc/meminfo`.
pub fn total_memory() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.strip_prefix("MemTotal:"))
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|kb| kb.parse::<u64>().ok())
                .map(|kb| kb * 1024)
        })
        .unwrap_or(0)
}

/// A process's live children as `(cmdline, pid)`, for a test or a message. Read from `/proc`; no dependency.
pub fn processes_matching(needle: &str) -> Vec<u32> {
    let self_pid = std::process::id();
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        if pid == self_pid {
            continue;
        }
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let text = String::from_utf8_lossy(&cmdline).replace('\0', " ");
        if text.contains(needle) {
            out.push(pid);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name that would escape the base is refused, and a plain nested relative name resolves inside it.
    #[test]
    fn a_user_path_cannot_leave_its_base() {
        let base = Path::new("/repo/dfo-core/src");
        assert_eq!(inside(base, "round.rs").unwrap(), base.join("round.rs"));
        assert_eq!(
            inside(base, "generated/allowance.rs").unwrap(),
            base.join("generated").join("allowance.rs")
        );
        // The BLOCKER case: an absolute path REPLACES the base in `Path::join`, so it must be refused by the absolute
        // check itself, before any component walk.
        let err = inside(base, "/etc/passwd").unwrap_err();
        assert!(err.contains("absolute"), "{err}");
        for bad in [
            "../dfo-forge/src/main.rs",
            "../../Cargo.toml",
            "./round.rs",
            "generated/../../round.rs",
            "",
            ".",
        ] {
            assert!(inside(base, bad).is_err(), "{bad:?} must be refused");
        }
    }

    /// A child that writes far more than one pipe buffer must not block, and its whole output is kept.
    #[test]
    fn a_child_that_floods_a_pipe_does_not_hang() {
        let flood = "i=0; while [ $i -lt 20000 ]; do echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa; i=$((i+1)); done";
        let finished = run(
            "sh",
            &["-c".to_owned(), flood.to_owned()],
            Some(std::time::Duration::from_secs(60)),
        );
        assert!(finished.ok(), "{:?}", finished);
        // 20,000 lines of 40 characters is ~800 KiB: four times the usual 64 KiB pipe buffer.
        assert!(
            finished.out.len() > 700_000,
            "only {} bytes came back",
            finished.out.len()
        );
    }

    /// RED-FIRST (gate-hang, 2026-12-02): a grandchild that outlives a leader which exited NORMALLY still holds the
    /// pipes, so the reader threads would block forever on `join()` waiting for an EOF nobody sends. The kill must run on
    /// every exit path, not only on a timeout. `sh` leaves a background `while :` loop in the SAME process group; the
    /// function must return in about a second, and the loop must be dead afterwards.
    ///
    /// The loop writes a readiness file first, so the test cannot pass vacuously when the leader outruns the background
    /// child (the escaped test's CI failure: an unstarted grandchild holds nothing and the kill proves nothing).
    #[test]
    fn a_background_grandchild_is_killed_when_the_leader_exits() {
        let marker = format!("xtask-bg-{}", std::process::id());
        let dir = scratch("background");
        let ready = dir.join("started");
        let ready = ready.to_str().expect("a UTF-8 scratch path");
        let started = std::time::Instant::now();
        let finished = run(
            "sh",
            &[
                "-c".to_owned(),
                format!(
                    "( : > \"$1\"; while :; do :; done ) & \
                     i=0; while [ ! -e \"$1\" ]; do i=$((i+1)); [ \"$i\" -lt 5000000 ] || exit 3; done; \
                     echo {marker}; exit 0"
                ),
                "sh".to_owned(),
                ready.to_owned(),
            ],
            Some(std::time::Duration::from_secs(30)),
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(15),
            "the reader must not wait on a background grandchild's pipe: took {:?}",
            started.elapsed()
        );
        assert!(finished.out.contains(&marker), "{finished:?}");
        // Nothing of this run's group may be left spinning. `ps` is not on the gate's PATH, so read /proc ourselves.
        let mut alive = Vec::new();
        for entry in std::fs::read_dir("/proc").expect("/proc") {
            let Ok(entry) = entry else { continue };
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
                continue;
            };
            let text = String::from_utf8_lossy(&cmdline);
            if text.contains(&marker) {
                alive.push(pid);
            }
        }
        assert!(
            alive.is_empty(),
            "a background grandchild survived: {alive:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A grandchild that `setsid`s out of the group cannot be killed with it, so its reader may still be blocked when the
    /// grace expires. The bytes it already wrote must survive and the output must SAY it was cut short: a silent short
    /// output would be indistinguishable from a complete one.
    ///
    /// The leader waits for a readiness file the escaped shell writes only AFTER `setsid(2)` returned. Timing alone is not
    /// enough: `( setsid … & )` only escapes once `setsid` has exec'd, and a fast leader that exits first gets the whole
    /// group killed while the background child is still in it, so no process holds the pipe and there is nothing to mark
    /// (the CI failure: `secs: 0.003`, plain `early`). Waiting for the marker makes the escape provable, not racy.
    #[test]
    fn an_escaped_grandchild_marks_its_output_as_truncated() {
        let path = std::ffi::OsStr::new("/usr/bin:/bin");
        let dir = scratch("escaped");
        let ready = dir.join("started");
        let ready = ready.to_str().expect("a UTF-8 scratch path");
        // `started` proves the escaped shell holds stdout; the inner `sleep 2` outlives the 1 s grace. The leader
        // spins on the marker with builtins only (the gate's replay PATH has no `sleep`).
        let script = "setsid sh -c 'echo started; : > \"$1\"; sleep 2; echo late' sh \"$1\" & \
                      i=0; while [ ! -e \"$1\" ]; do i=$((i+1)); [ \"$i\" -lt 5000000 ] || exit 3; done; \
                      echo early; exit 0";
        let started = std::time::Instant::now();
        let finished = run_in(
            "sh",
            &[
                "-c".to_owned(),
                script.to_owned(),
                "sh".to_owned(),
                ready.to_owned(),
            ],
            &crate::root(),
            &[("PATH", path)],
            Some(std::time::Duration::from_secs(30)),
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the 1 s grace, not the 30 s timeout, must end the run: took {:?}",
            started.elapsed()
        );
        assert!(finished.out.contains("started"), "{finished:?}");
        assert!(finished.out.contains("early"), "{finished:?}");
        assert!(
            finished
                .out
                .contains("[output truncated: reader still open]"),
            "an escaped grandchild's pipe must be marked: {finished:?}"
        );
        assert!(
            !finished.out.contains("late"),
            "the tail must not appear: {finished:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A timeout still fires on a child that keeps its pipes open. `sh` + builtins only: the gate's replay PATH
    /// carries no coreutils, so the test must not need `sleep`.
    ///
    /// RED-FIRST (gate-hang, 2026-12-02): this must pass when the WHOLE xtask process runs with a restricted PATH. The
    /// timeout used to shell out to `kill(1)`, so under the gate's replay PATH (only `sh` and `head`) the kill was
    /// ENOENT, its error was discarded, and `child.wait()` blocked forever: this test's loop burned a core for hours.
    /// The kill is now `libc::kill(-pgid, SIGKILL)`, which needs no program. A per-call `PATH` cannot reproduce that
    /// hazard (the external `kill` would inherit this process's PATH, not the child's), so the red run is the whole
    /// gate under a PATH with no `kill`. This `sh` runs the loop in its own process (no grandchild), so the SIGKILL
    /// below only shows the leader was killed; `a_background_grandchild_is_killed_when_the_leader_exits` is the test
    /// that a grandchild in the group dies too.
    #[test]
    fn a_timeout_kills_the_group() {
        let started = std::time::Instant::now();
        let finished = run(
            "sh",
            &["-c".to_owned(), "while :; do :; done".to_owned()],
            Some(std::time::Duration::from_millis(300)),
        );
        assert!(finished.timed_out, "{finished:?}");
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        assert_eq!(finished.signal, Some(libc::SIGKILL), "{finished:?}");
    }

    /// An unknown flag, a missing value and an extra positional are all refused, by name.
    #[test]
    fn strict_flags_refuse_unknown_names_and_missing_values() {
        let ok = Args::new(&["--quick".to_owned(), "--lines".to_owned(), "5".to_owned()]);
        assert!(ok.validate("gate", &["quick"], &["lines"], 0).is_ok());
        let unknown = Args::new(&["--live".to_owned()]);
        let err = unknown
            .validate("gate", &["quick"], &["lines"], 0)
            .unwrap_err();
        assert!(err.contains("unknown option --live"), "{err}");
        let missing = Args::new(&["--lines".to_owned()]);
        assert!(missing
            .validate("gate", &[], &["lines"], 0)
            .unwrap_err()
            .contains("needs a value"));
        let extra = Args::new(&["a.rs".to_owned(), "b.rs".to_owned()]);
        assert!(extra.validate("mutate", &[], &[], 1).is_err());
    }
}
