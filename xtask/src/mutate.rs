//! `cargo xtask mutate`: a small mutation gate for the Rust port, ported from `tools/rust-mutate.mjs`.
//!
//! A vector test that always passes proves nothing until a wrong implementation fails it. This applies ONE mutation at a
//! time to a Rust source file (a numeric literal +1, a comparison flipped, `&&`<->`||`, `+`<->`-`), runs the integration
//! tests that should cover it, and reports every mutant the tests did NOT catch.
//!
//! Safety, all of it kept from the JavaScript tool:
//! - every cargo run is under a memory cap, and the tool refuses to run without one (there is no bypass flag);
//! - each worker owns a PRIVATE COPY of the crate, so the real source tree is never written and a killed run needs no
//!   restore (the real file is re-read at exit and must be unchanged);
//! - every run has a timeout and its whole process group is killed when it fires;
//! - the unmutated file runs first: a failing baseline stops before a single mutant.

use crate::cap::{self, Mech};
use crate::{root, run_in, total_memory, Args};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One mutation: 0-based line, BYTE column, replaced bytes, replacement and the human-readable change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    pub line: usize,
    pub col: usize,
    pub len: usize,
    pub repl: String,
    pub what: String,
}

/// Blank out string literals and trailing comments so no mutation lands in them. The result is the same BYTE length as
/// the input (every masked byte becomes one space), so a column found in it indexes the original line's bytes even when
/// the line carries non-ASCII text.
fn code(line: &str) -> Vec<u8> {
    let bytes = line.as_bytes();
    let mut out = bytes.to_vec();
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            out[i] = b' ';
            if c == b'\\' {
                if i + 1 < bytes.len() {
                    out[i + 1] = b' ';
                }
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            out[i] = b' ';
            i += 1;
            continue;
        }
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            for byte in out.iter_mut().skip(i) {
                *byte = b' ';
            }
            break;
        }
        i += 1;
    }
    out
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// ` - ` matches only before a word character or `(` (the JS `(?=[\w(])`).
fn before_word(b: u8) -> bool {
    word(b) || b == b'('
}

/// Numeric-literal candidates on one blanked line, as `(byte col, len, text)` in scan order (the JS `matchAll`).
fn numbers(line: &[u8]) -> Vec<(usize, usize, String)> {
    let b = line;
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let digit = b[i].is_ascii_digit();
        // `(?<![\w.])`: the previous character must not be a word character or a dot.
        let free = i == 0 || !(word(b[i - 1]) || b[i - 1] == b'.');
        if !digit || !free {
            i += 1;
            continue;
        }
        let mut end = i;
        while end < b.len() && b[end].is_ascii_digit() {
            end += 1;
        }
        // `\d+\.\d+` first, then `\d+`: both need `(?![\w.])` after the match.
        let mut found = None;
        if end + 1 < b.len() && b[end] == b'.' && b[end + 1].is_ascii_digit() {
            let mut after = end + 1;
            while after < b.len() && b[after].is_ascii_digit() {
                after += 1;
            }
            if after == b.len() || !(word(b[after]) || b[after] == b'.') {
                found = Some(after);
            }
        }
        if found.is_none() && (end == b.len() || !(word(b[end]) || b[end] == b'.')) {
            found = Some(end);
        }
        match found {
            Some(at) => {
                let text = std::str::from_utf8(&line[i..at])
                    .expect("a numeric literal is ASCII")
                    .to_owned();
                out.push((i, at - i, text));
                i = at;
            }
            None => i += 1,
        }
    }
    out
}

/// `String(Number(v) + 1)`, with the JS tool's trailing `.0` for a float that lands on an integer: the label and the
/// replacement text, exactly as `tools/rust-mutate.mjs` prints and writes them.
fn bump(text: &str) -> (String, String) {
    if text.contains('.') {
        let value: f64 = text.parse().unwrap_or(0.0) + 1.0;
        let label = format!("{value}");
        let repl = if value.fract() == 0.0 {
            format!("{value:.1}")
        } else {
            label.clone()
        };
        (label, repl)
    } else {
        let label = match text.parse::<i64>() {
            Ok(n) => (n + 1).to_string(),
            Err(_) => format!("{}", text.parse::<f64>().unwrap_or(0.0) + 1.0),
        };
        (label.clone(), label)
    }
}

fn find_all(hay: &[u8], needle: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = hay[at..]
        .windows(needle.len())
        .position(|w| w == needle.as_bytes())
    {
        out.push(at + found);
        at += found + needle.len();
    }
    out
}

/// Every candidate mutant of `source`, in the JS tool's order (numbers, then each operator group).
pub fn candidates(source: &str, lines_only: &[(usize, usize)]) -> Vec<Mutant> {
    let lines: Vec<&str> = source.split('\n').collect();
    let limit = lines
        .iter()
        .position(|l| l.starts_with("#[cfg(test)]"))
        .unwrap_or(lines.len());
    let scoped =
        |n: usize| lines_only.is_empty() || lines_only.iter().any(|(a, b)| n + 1 >= *a && n < *b);
    let mut mutants = Vec::new();
    for (n, raw) in lines.iter().enumerate().take(limit) {
        let trimmed = raw.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("#[") || trimmed.starts_with("#!") {
            continue;
        }
        if !lines_only.is_empty() && !scoped(n) {
            continue;
        }
        let c = code(raw);
        let mut add = |col: usize, len: usize, repl: &str, what: String| {
            mutants.push(Mutant {
                line: n,
                col,
                len,
                repl: repl.to_owned(),
                what,
            })
        };
        for (col, len, text) in numbers(&c) {
            let (label, repl) = bump(&text);
            add(col, len, &repl, format!("{text} -> {label}"));
        }
        for (needle, repl) in [
            (" >= ", " > "),
            (" <= ", " < "),
            (" == ", " != "),
            (" != ", " == "),
            (" && ", " || "),
            (" || ", " && "),
        ] {
            for at in find_all(&c, needle) {
                add(
                    at,
                    needle.len(),
                    repl,
                    format!("'{}' -> '{}'", needle.trim(), repl.trim()),
                );
            }
        }
        for at in find_all(&c, " > ") {
            if c.get(at + 3) != Some(&b'=') {
                add(at, 3, " >= ", "'>' -> '>='".to_owned());
            }
        }
        for at in find_all(&c, " < ") {
            if c.get(at + 3) != Some(&b'=') {
                add(at, 3, " <= ", "'<' -> '<='".to_owned());
            }
        }
        for at in find_all(&c, " + ") {
            add(at, 3, " - ", "'+' -> '-'".to_owned());
        }
        for at in find_all(&c, " - ") {
            if c.get(at + 3).is_some_and(|b| before_word(*b)) {
                add(at, 3, " + ", "'-' -> '+'".to_owned());
            }
        }
    }
    mutants
}

/// The seeded mulberry32 the JS tool uses, reproduced exactly (32-bit wrapping math).
struct Mulberry32(u32);

impl Mulberry32 {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
}

/// The seeded shuffle: a reproducible order for the candidate list.
pub fn shuffle(mutants: &mut [Mutant], seed: u32) {
    let mut rnd = Mulberry32(seed);
    for i in (1..mutants.len()).rev() {
        let j = (rnd.next() * (i + 1) as f64) as usize;
        mutants.swap(i, j.min(i));
    }
}

/// `--lines a-b`: 1-based inclusive ranges. Malformed input is an error, never a silently empty scope.
fn line_ranges(args: &Args) -> Result<Vec<(usize, usize)>, String> {
    let mut out = Vec::new();
    for raw in args.list("lines") {
        let fields: Vec<&str> = raw.split('-').collect();
        let parse = |text: &str| -> Result<usize, String> {
            text.parse::<usize>()
                .map_err(|_| format!("--lines {raw:?}: `{text}` is not a 1-based line number"))
        };
        let range = match fields.as_slice() {
            [a] => {
                let a = parse(a)?;
                (a, a)
            }
            [a, b] => {
                let (a, b) = (parse(a)?, parse(b)?);
                if b < a {
                    return Err(format!("--lines {raw:?}: want a <= b"));
                }
                (a, b)
            }
            _ => return Err(format!("--lines {raw:?}: want `a` or `a-b`")),
        };
        if range.0 == 0 {
            return Err(format!("--lines {raw:?}: line numbers are 1-based"));
        }
        out.push(range);
    }
    Ok(out)
}

fn applied(source: &str, m: &Mutant) -> String {
    let mut lines: Vec<String> = source.split('\n').map(str::to_owned).collect();
    let line = &lines[m.line];
    lines[m.line] = format!("{}{}{}", &line[..m.col], m.repl, &line[m.col + m.len..]);
    lines.join("\n")
}

/// The private crate copy a worker owns, prepared the way the JS tool prepares it (own workspace, own target dir, the
/// sample symlinked so the tests read the committed answers). `target/` is kept between runs: only the sources are
/// refreshed, so the warm build makes every mutant's timeout measure the mutant, not rustc.
///
/// `mutated` names the crate whose source is under test (`dfo-core` or `dfo-forge`); `dfo-core` is always copied because
/// `dfo-forge` depends on it.
fn prepare(root: &Path, w: usize, mutated: &str) -> Result<PathBuf, String> {
    let workspace = crate::root();
    let dir = root.join(format!("w{w}")).join("ws");
    fs::create_dir_all(dir.join("dfo-core")).map_err(|e| format!("{}: {e}", dir.display()))?;
    fs::copy(workspace.join("Cargo.lock"), dir.join("Cargo.lock"))
        .map_err(|e| format!("Cargo.lock: {e}"))?;
    // Keep the workspace manifest's comments and profile, narrow its members: a copied crate the worker is not sweeping
    // would make cargo build targets nobody needs (and `xtask` has no copy at all).
    let manifest =
        fs::read_to_string(workspace.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let members = if mutated == "dfo-core" {
        "members = [\"dfo-core\"]\n"
    } else {
        "members = [\"dfo-core\", \"dfo-forge\"]\n"
    };
    let mut out = String::new();
    let mut replaced = false;
    for line in manifest.lines() {
        if line.trim_start().starts_with("members") && line.contains('[') {
            out.push_str(members);
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        return Err("could not narrow the workspace members".to_owned());
    }
    fs::write(dir.join("Cargo.toml"), out).map_err(|e| format!("Cargo.toml: {e}"))?;
    let crates: &[&str] = if mutated == "dfo-core" {
        &["dfo-core"]
    } else {
        &["dfo-core", "dfo-forge"]
    };
    for krate in crates {
        fs::create_dir_all(dir.join(krate)).map_err(|e| format!("{}: {e}", dir.display()))?;
        fs::copy(
            workspace.join(krate).join("Cargo.toml"),
            dir.join(krate).join("Cargo.toml"),
        )
        .map_err(|e| format!("{krate}/Cargo.toml: {e}"))?;
        for d in ["src", "tests"] {
            let to = dir.join(krate).join(d);
            let _ = fs::remove_dir_all(&to);
            copy_tree(&workspace.join(krate).join(d), &to)?;
        }
    }
    // A stray file at the copy root (from an older layout) must not linger: only the expected entries are kept.
    for entry in fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kept = name == "Cargo.toml"
            || name == "Cargo.lock"
            || name == "tests"
            || name == "target"
            || crates.contains(&name.as_str());
        if !kept {
            let path = entry.path();
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
        }
    }
    let tests = dir.join("tests");
    fs::create_dir_all(&tests).map_err(|e| format!("{}: {e}", tests.display()))?;
    // The committed sample the tests read by default. The full generated set is only relevant when `DFO_VECTORS_DIR`
    // names an extracted archive; a link to a missing `tests/vectors` would be a dangling symlink in every copy.
    let frozen = workspace.join("tests").join("frozen");
    let link = tests.join("frozen");
    let _ = fs::remove_dir_all(&link);
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&frozen, &link).map_err(|e| format!("{}: {e}", link.display()))?;
    let vectors = workspace.join("tests").join("vectors");
    if std::env::var_os("DFO_VECTORS_DIR").is_none() && vectors.exists() {
        // Present locally but not the tier in force: still link it, so a test that reads it directly is not a dangling
        // path in this copy. `DFO_VECTORS_DIR` is set in the environment when the full tier is what runs.
        let link = tests.join("vectors");
        let _ = fs::remove_dir_all(&link);
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&vectors, &link)
            .map_err(|e| format!("{}: {e}", link.display()))?;
    }
    Ok(dir)
}

/// Copy a directory tree by hand: `fs::copy` is per file, and a symlink inside is followed (the tests carry none).
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .flatten()
    {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// One mutant's cargo run.
struct Outcome {
    hung: bool,
    status: Option<i32>,
    signal: Option<i32>,
    out: String,
}

/// True when a run died at the memory cap: a SIGKILL (the scope's OOM killer reports the signal) or a Rust allocation
/// failure under `prlimit`. A hang is never a cap death.
fn hit_cap(mech: Mech, r: &Outcome, cap_bytes: u64) -> bool {
    mech != Mech::None
        && !r.hung
        && r.status != Some(0)
        && (r.signal == Some(9)
            || r.out.contains("signal: 9, SIGKILL")
            || r.out.contains("memory allocation of")
            || r.out.contains("cannot allocate memory"))
        && cap_bytes > 0
}

/// The flags and options `mutate` implements. `--no-mem-cap` is deliberately absent: it must fail loudly, not run.
const MUTATE_FLAGS: [&str; 1] = ["list"];
const MUTATE_OPTS: [&str; 7] = [
    "tests", "count", "seed", "lines", "jobs", "timeout", "max-mem",
];

pub fn run(args: &Args) -> i32 {
    if let Err(why) = args.validate("mutate", &MUTATE_FLAGS, &MUTATE_OPTS, 1) {
        eprintln!("mutate: {why}");
        return 2;
    }
    let Some(file) = args.positional() else {
        eprintln!(
            "usage: cargo xtask mutate <file under dfo-core/src or dfo-forge/src> --tests a,b [--count N] [--seed S] [--lines a-b,c] [--jobs J] [--timeout S] [--max-mem SIZE] [--list]"
        );
        return 2;
    };
    // The name is a path INSIDE a crate's `src`. `Path::join` replaces its base on an absolute path, so an unchecked name
    // would let `--file /etc/passwd` (or `../../xtask/src/main.rs`) read — and a mutant write — a real file outside the
    // crate. `inside` accepts only normal relative components, and the base is a directory below the repository root, so
    // the result is confined no matter what the name says.
    //
    // `dfo-core/src/<name>` and `dfo-forge/src/<name>` are the only two spellings: the crate and the `src/` segment are
    // part of the argument so a bare `probe.rs` can never silently pick one.
    let (crate_name, rel_name) = match file.split_once('/') {
        Some((krate @ ("dfo-core" | "dfo-forge"), rest)) => match rest.strip_prefix("src/") {
            Some(name) => (krate.to_owned(), name.to_owned()),
            None => {
                eprintln!(
                    "mutate: {file} must name a file as dfo-core/src/<file> or dfo-forge/src/<file>"
                );
                return 2;
            }
        },
        _ => {
            eprintln!(
                "mutate: {file} must name a file as dfo-core/src/<file> or dfo-forge/src/<file>"
            );
            return 2;
        }
    };
    let src = root().join(&crate_name).join("src");
    let path = match crate::inside(&src, &rel_name) {
        Ok(path) => path,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };
    let Ok(original) = fs::read_to_string(&path) else {
        eprintln!(
            "mutate: {} is not a readable file under {crate_name}/src",
            path.display()
        );
        return 2;
    };
    // `path` resolved inside `src`; the write target is the same suffix under the copy's `<crate>/src`.
    let rel = Path::new(&crate_name).join("src").join(
        path.strip_prefix(&src)
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|_| PathBuf::from(&rel_name)),
    );
    let tests = args.list("tests");
    // `--list` prints the candidates and exits: it needs no tests. A sweep without tests would run `cargo test --lib`
    // alone and report kills it never made, so that is refused.
    if tests.is_empty() && !args.flag("list") {
        eprintln!("mutate: --tests is required (the integration targets that cover the file)");
        return 2;
    }
    let count = match number(args, "count", 40usize) {
        Ok(n) => n,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };
    let seed = match number(args, "seed", 1u32) {
        Ok(n) => n,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };
    let timeout = match number(args, "timeout", 180u64) {
        Ok(n) => n,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };
    let ranges = match line_ranges(args) {
        Ok(ranges) => ranges,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };

    // The tier comes from the environment alone: the committed sample, or `DFO_VECTORS_DIR` pointing at an extracted
    // archive. An inherited `DFO_FROZEN_DIR` must not silently decide it.
    std::env::remove_var("DFO_FROZEN_DIR");
    std::env::remove_var("DFO_FROZEN_OUT");
    let vectors = std::env::var_os("DFO_VECTORS_DIR");
    println!(
        "vectors: {}",
        match &vectors {
            Some(dir) => format!("full generated set ({})", Path::new(dir).display()),
            None => "committed frozen sample (tests/frozen)".to_owned(),
        }
    );

    let mut mutants = candidates(&original, &ranges);
    if ranges.is_empty() {
        shuffle(&mut mutants, seed);
    }
    if args.flag("list") {
        println!("{} candidate mutants in {file}", mutants.len());
        // `line:col:len:repl:what`, 1-based line and byte column: the fields the JavaScript tool lists, so the two can be
        // diffed on the same file and seed.
        for m in &mutants {
            println!("{}:{}:{}:{}:{}", m.line + 1, m.col, m.len, m.repl, m.what);
        }
        return 0;
    }
    if mutants.is_empty() && ranges.is_empty() {
        eprintln!("mutate: {file} has no candidate mutants");
        return 2;
    }

    // ---- memory: every cargo run below is capped, and the refusal comes before any work ----
    let total = total_memory();
    if total == 0 {
        eprintln!("mutate: cannot read /proc/meminfo, so no memory budget can be planned; refusing to run uncapped");
        return 2;
    }
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let jobs_opt = match args.opt("jobs").map(|j| {
        j.parse::<usize>()
            .map_err(|_| format!("--jobs: want a positive integer, got {j:?}"))
    }) {
        Some(Ok(jobs)) => Some(jobs),
        Some(Err(why)) => {
            eprintln!("mutate: {why}");
            return 2;
        }
        None => None,
    };
    let max_mem_opt = match args.opt("max-mem").map(|text| cap::parse_size(&text)) {
        Some(Ok(size)) => Some(size),
        Some(Err(why)) => {
            eprintln!("mutate: {why}");
            return 2;
        }
        None => None,
    };
    // A cap larger than the machine's RAM is a planning mistake, not a bigger box.
    if let Some(size) = max_mem_opt {
        if size > total {
            eprintln!(
                "mutate: --max-mem {} is above this machine's {} MiB of RAM",
                cap::fmt_mib(size),
                total / (1 << 20)
            );
            return 2;
        }
    }
    let plan = match cap::plan_memory(total, cores, jobs_opt, max_mem_opt) {
        Ok(plan) => plan,
        Err(e) => {
            eprintln!("mutate: {e}");
            return 2;
        }
    };
    let Some(cap_bytes) = plan.cap else {
        eprintln!("mutate: the memory plan produced no cap");
        return 2;
    };
    let mech = cap::probe_mechanism(cap_bytes);
    if mech == Mech::None {
        eprintln!(
            "mutate: no memory cap mechanism works here (neither a systemd user scope with MemoryMax nor prlimit --data).\n\
             Refusing to run uncapped: a runaway mutant can take the session down (a 22 GB test binary once did)."
        );
        return 2;
    }
    let cap_text = format!(
        "{} cap {} per worker",
        mech_name(mech),
        cap::fmt_mib(cap_bytes)
    );
    println!(
        "memory: {cap_text}; {} worker(s); budget {} (half of RAM)",
        plan.jobs,
        cap::fmt_mib(plan.budget)
    );

    // ---- private copies, under a lock so two sweeps cannot share `~/.cache/dfo-mut` ----
    let root = cache_root();
    let lock = match CacheLock::acquire(&root) {
        Ok(lock) => lock,
        Err(why) => {
            eprintln!("mutate: {why}");
            return 2;
        }
    };
    let dirs: Vec<PathBuf> = match (0..plan.jobs)
        .map(|w| prepare(&root, w, &crate_name))
        .collect::<Result<_, _>>()
    {
        Ok(dirs) => dirs,
        Err(e) => {
            let _ = lock; // released on drop
            eprintln!("mutate: {e}");
            return 2;
        }
    };
    // Each worker's own target directory, so a mutant's timeout never pays for (or is spent on) another worker's
    // build, and an inherited `CARGO_TARGET_DIR` cannot point every worker at the same tree.
    let target_dirs: Vec<PathBuf> = dirs.iter().map(|dir| dir.join("target")).collect();
    // `--lib` runs a crate's unit tests: `dfo-core` has a library, `dfo-forge` does not (its tests are all under
    // `tests/`), and cargo refuses `--lib` when no selected package has one. `-p` pins the swept crate: both crates have
    // a `probe`/`firmament` target, and a bare `--test probe` would be ambiguous.
    let cargo_args: Vec<String> = ["test", "-q", "-p", crate_name.as_str()]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(tests.iter().flat_map(|t| ["--test".to_owned(), t.clone()]))
        .chain((crate_name == "dfo-core").then(|| "--lib".to_owned()))
        .collect();
    let run_mutant = |dir: &Path, target: &Path, timeout_s: u64| -> Outcome {
        let (cmd, args) = cap::wrap(mech, Some(cap_bytes), "cargo", &cargo_args);
        let mut env: Vec<(String, String)> = vec![
            ("CARGO_PROFILE_DEV_OPT_LEVEL".to_owned(), "2".to_owned()),
            ("CARGO_PROFILE_DEV_DEBUG".to_owned(), "0".to_owned()),
            (
                "CARGO_TARGET_DIR".to_owned(),
                target.to_string_lossy().into_owned(),
            ),
        ];
        if let Some(dir) = &vectors {
            env.push((
                "DFO_VECTORS_DIR".to_owned(),
                dir.to_string_lossy().into_owned(),
            ));
        }
        let env_refs: Vec<(&str, &std::ffi::OsStr)> = env
            .iter()
            .map(|(n, v)| (n.as_str(), std::ffi::OsStr::new(v)))
            .collect();
        let finished = run_in(
            &cmd,
            &args,
            dir,
            &env_refs,
            Some(Duration::from_secs(timeout_s)),
        );
        Outcome {
            hung: finished.timed_out,
            status: finished.status,
            signal: finished.signal,
            out: finished.out,
        }
    };

    // ---- baseline first: a mutated file proves nothing if the unmutated one does not pass ----
    // Every worker's private copy is built here, with the 900 s build budget: the first build of a copy is cold, and a
    // cold build must never count against a mutant's (shorter) timeout. A warm cache makes this a no-op recompile.
    for (w, (dir, target)) in dirs.iter().zip(&target_dirs).enumerate() {
        let base = run_mutant(dir, target, 900);
        if base.hung || base.status != Some(0) {
            let mut why = String::new();
            if hit_cap(mech, &base, cap_bytes) {
                why = format!(
                    " It hit the memory cap ({} per worker): raise --max-mem, or lower --jobs.",
                    cap::fmt_mib(cap_bytes)
                );
            }
            let tail: Vec<&str> = base.out.lines().rev().take(40).collect();
            eprintln!(
                "the unmutated file does not pass on worker {w} (cargo {}).{why}\n{}",
                cargo_args.join(" "),
                tail.into_iter().rev().collect::<Vec<_>>().join("\n")
            );
            return 1;
        }
    }

    let picked: Vec<Mutant> = if ranges.is_empty() {
        mutants.iter().take(count).cloned().collect()
    } else {
        mutants.clone()
    };
    let verdicts = std::sync::Mutex::new(vec![String::new(); picked.len()]);
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let finished = std::sync::atomic::AtomicUsize::new(0);
    let total_picked = picked.len();
    std::thread::scope(|scope| {
        for (dir, target) in dirs.iter().zip(&target_dirs) {
            let verdicts = &verdicts;
            let failures = &failures;
            let next = &next;
            let finished = &finished;
            let run_mutant = &run_mutant;
            let picked = &picked;
            let original = &original;
            let rel = &rel;
            let file = &file;
            scope.spawn(move || loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= picked.len() {
                    return;
                }
                let m = &picked[i];
                let mutated = applied(original, m);
                let copy = dir.join(rel);
                // A write that fails is a failed mutant, never a silent skip that leaves an empty verdict.
                if let Err(e) = fs::write(&copy, &mutated) {
                    failures.lock().unwrap().push(format!(
                        "{}:{}: write {copy:?}: {e}",
                        file,
                        m.line + 1
                    ));
                    return;
                }
                let outcome = run_mutant(dir, target, timeout);
                let verdict = if outcome.hung {
                    format!("killed (hang > {timeout}s)")
                } else if hit_cap(mech, &outcome, cap_bytes) {
                    format!("killed (memory cap {})", cap::fmt_mib(cap_bytes))
                } else if outcome.status == Some(0) {
                    "SURVIVED".to_owned()
                } else if outcome.out.contains("could not compile") {
                    "invalid (does not compile)".to_owned()
                } else if outcome.status.is_none() {
                    "invalid (no exit status)".to_owned()
                } else {
                    "killed".to_owned()
                };
                let n = finished.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                println!(
                    "[{n}/{total_picked}] {file}:{} {} -> {verdict}",
                    m.line + 1,
                    m.what
                );
                verdicts.lock().unwrap()[i] = verdict;
            });
        }
    });

    let verdicts = verdicts.into_inner().unwrap();
    let failures = failures.into_inner().unwrap();
    // One verdict per queued mutant, and none empty: a short list is a broken run, not a pass.
    let blank: Vec<String> = picked
        .iter()
        .zip(&verdicts)
        .filter(|(_, v)| v.is_empty())
        .map(|(m, _)| format!("{}:{}", file, m.line + 1))
        .collect();
    if !failures.is_empty() || !blank.is_empty() {
        for line in failures.iter().take(10) {
            eprintln!("mutate: {line}");
        }
        if !blank.is_empty() {
            eprintln!(
                "mutate: {} of {} mutants produced no verdict: {}",
                blank.len(),
                picked.len(),
                blank.join(", ")
            );
        }
        return 1;
    }
    let survivors: Vec<&Mutant> = picked
        .iter()
        .zip(&verdicts)
        .filter(|(_, v)| v.as_str() == "SURVIVED")
        .map(|(m, _)| m)
        .collect();
    let killed = verdicts.iter().filter(|v| v.starts_with("killed")).count();
    let invalid = verdicts.iter().filter(|v| v.starts_with("invalid")).count();
    let cap_kills = verdicts.iter().filter(|v| v.contains("memory cap")).count();
    let same = fs::read_to_string(&path)
        .map(|now| now == original)
        .unwrap_or(false);
    println!(
        "\n{file}: {} mutants (of {} candidates): {killed} killed ({cap_kills} at the memory cap), {} survived, {invalid} invalid; file unchanged: {same}  [{} workers, {cap_text}]",
        picked.len(),
        mutants.len(),
        survivors.len(),
        plan.jobs
    );
    let mut sorted = survivors;
    sorted.sort_by_key(|m| m.line);
    for m in sorted {
        // The survivor keeps the mutation description as well as the source line.
        let text = original.split('\n').nth(m.line).unwrap_or("").trim();
        println!("  SURVIVOR {file}:{}  {}\n      {text}", m.line + 1, m.what);
    }
    drop(lock);
    if !same {
        eprintln!("mutate: the real source file changed during the run");
        return 3;
    }
    0
}

/// A positive integer option (`--count`, `--seed`, `--timeout`), or its default.
fn number<T: std::str::FromStr>(args: &Args, name: &str, default: T) -> Result<T, String> {
    match args.opt(name) {
        None => Ok(default),
        Some(text) => text
            .parse()
            .map_err(|_| format!("--{name}: want a positive integer, got {text:?}")),
    }
}

/// `~/.cache/dfo-mut`, locked for the run so two sweeps cannot share worker copies. The lock is an exclusive `flock` on
/// a file beside the copies; it is released by the kernel when this process dies, so a killed run leaves nothing stale.
struct CacheLock {
    _file: fs::File,
}

impl CacheLock {
    fn acquire(root: &Path) -> Result<CacheLock, String> {
        use std::os::unix::io::AsRawFd;
        fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
        let path = root.join(".lock");
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        // Non-blocking: a second sweep must fail at once and say so, not hang behind an invisible one.
        #[allow(unsafe_code)]
        let taken = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if taken != 0 {
            return Err(format!(
                "{} is locked by another mutation run; wait for it to finish (the lock is released when it exits)",
                path.display()
            ));
        }
        Ok(CacheLock { _file: file })
    }
}

fn mech_name(mech: Mech) -> &'static str {
    match mech {
        Mech::Systemd => "systemd",
        Mech::Prlimit => "prlimit",
        Mech::None => "none",
    }
}

/// `~/.cache/dfo-mut`: the private worker copies, kept between runs so a cold build is not counted against a mutant.
fn cache_root() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".cache").join("dfo-mut")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_bumped_and_floats_keep_a_decimal() {
        let victims = candidates("let a = 3;\nlet b = 1.5;\nlet c = 2.0;\n", &[]);
        let whats: Vec<String> = victims.iter().map(|m| m.what.clone()).collect();
        assert_eq!(whats, ["3 -> 4", "1.5 -> 2.5", "2.0 -> 3"]);
        // The replacement text keeps the `.0` the JS tool writes for a float that lands on an integer.
        assert_eq!(victims[2].repl, "3.0");
        assert_eq!(victims[1].repl, "2.5");
    }

    #[test]
    fn each_operator_pair_is_a_candidate() {
        let source = "let a = x >= y;\nlet b = x <= y;\nlet c = x == y;\nlet d = x != y;\nlet e = p && q;\nlet f = p || q;\nlet g = x > y;\nlet h = x < y;\nlet i = x + y;\nlet j = x - y;\n";
        let mutants = candidates(source, &[]);
        let whats: Vec<&str> = mutants.iter().map(|m| m.what.as_str()).collect();
        for want in [
            "'>=' -> '>'",
            "'<=' -> '<'",
            "'==' -> '!='",
            "'!=' -> '=='",
            "'&&' -> '||'",
            "'||' -> '&&'",
            "'>' -> '>='",
            "'<' -> '<='",
            "'+' -> '-'",
            "'-' -> '+'",
        ] {
            assert!(whats.contains(&want), "missing {want} in {whats:?}");
        }
    }

    #[test]
    fn nothing_is_mutated_in_comments_strings_attributes_or_tests() {
        let source = "// a comment with 3 and x == y\n/// a doc comment 4\n#[cfg(test)]\nmod tests { fn t() { assert_eq!(1 + 2, 3); } }\n";
        assert!(
            candidates(source, &[]).is_empty(),
            "{:?}",
            candidates(source, &[])
        );
        let source = "let s = \"a string with 5 and x == y\";\n";
        let mutants = candidates(source, &[]);
        assert!(mutants.is_empty(), "{mutants:?}");
        let source = "let s = \"x\"; let a = 1;\n";
        let mutants = candidates(source, &[]);
        assert_eq!(mutants.len(), 1);
        assert_eq!(mutants[0].what, "1 -> 2");
    }

    #[test]
    fn the_seeded_shuffle_is_reproducible() {
        let source = "let a = 1 + 2 - 3;\nlet b = 4;\nlet c = 5;\n";
        let mut once = candidates(source, &[]);
        let mut twice = candidates(source, &[]);
        shuffle(&mut once, 7);
        shuffle(&mut twice, 7);
        assert_eq!(once, twice);
        let mut other = candidates(source, &[]);
        shuffle(&mut other, 8);
        assert_ne!(once, other, "the seed selects the order");
    }

    #[test]
    fn an_applied_mutant_changes_exactly_the_selected_span() {
        let source = "let a = 3;\nlet b = 1.5;\n";
        let mutants = candidates(source, &[]);
        assert_eq!(applied(source, &mutants[0]), "let a = 4;\nlet b = 1.5;\n");
        assert_eq!(applied(source, &mutants[1]), "let a = 3;\nlet b = 2.5;\n");
    }

    /// The worker's write target: `<crate>/src/<relative>` under the copy, never `<relative>` at the copy root (a bug
    /// that left the real source unchanged and every mutant "SURVIVED").
    #[test]
    fn the_write_target_is_the_crate_relative_source_path() {
        let src = std::path::Path::new("/repo/dfo-core/src");
        let path = crate::inside(src, "round.rs").unwrap();
        let rel = std::path::Path::new("dfo-core")
            .join("src")
            .join(path.strip_prefix(src).unwrap());
        assert_eq!(rel, std::path::Path::new("dfo-core/src/round.rs"));
        let nested = crate::inside(src, "generated/allowance.rs").unwrap();
        let rel = std::path::Path::new("dfo-core")
            .join("src")
            .join(nested.strip_prefix(src).unwrap());
        assert_eq!(
            rel,
            std::path::Path::new("dfo-core/src/generated/allowance.rs")
        );
    }

    /// The accepted argument spelling: exactly `dfo-core/src/<name>` or `dfo-forge/src/<name>`, and the resolved path is
    /// the same suffix under that crate. Anything else (`probe.rs`, a third crate, an absolute path, a `..` climb) is
    /// refused before a file is read, so a mutant can never reach `xtask/` or a real file outside a crate's `src`.
    #[test]
    fn only_the_two_crate_source_roots_are_accepted() {
        for good in ["dfo-core/src/round.rs", "dfo-forge/src/probe.rs"] {
            let (krate, rest) = good.split_once('/').expect("a crate prefix");
            assert!(matches!(krate, "dfo-core" | "dfo-forge"), "{good}");
            let name = rest.strip_prefix("src/").expect("the src/ segment");
            let base = std::path::Path::new("/repo").join(krate).join("src");
            assert!(crate::inside(&base, name).is_ok(), "{good}");
        }
        for bad in [
            "probe.rs",
            "src/probe.rs",
            "xtask/src/main.rs",
            "round.rs",
            "dfo-forge",
            "dfo-core/round.rs",
            "dfo-core/src/../../dfo-forge/src/probe.rs",
            "/etc/passwd",
            "dfo-core/src/../../../xtask/src/lib.rs",
        ] {
            let accepted = match bad.split_once('/') {
                Some((krate @ ("dfo-core" | "dfo-forge"), rest)) => match rest.strip_prefix("src/")
                {
                    Some(name) => {
                        let base = std::path::Path::new("/repo").join(krate).join("src");
                        crate::inside(&base, name).is_ok()
                    }
                    None => false,
                },
                _ => false,
            };
            assert!(!accepted, "{bad} must be refused");
        }
    }

    #[test]
    fn line_ranges_scope_the_candidates() {
        let source = "let a = 1;\nlet b = 2;\nlet c = 3;\n";
        assert_eq!(candidates(source, &[(2, 2)]).len(), 1);
        let args = Args::new(&["a-b".to_owned(), "--lines".to_owned(), "1-2,3".to_owned()]);
        assert_eq!(line_ranges(&args).unwrap(), [(1, 2), (3, 3)]);
    }

    /// Malformed `--lines` is refused, never silently an empty scope.
    #[test]
    fn a_malformed_lines_option_is_refused() {
        for bad in ["x", "1-", "-2", "0", "3-1", "1-2-3", "1.5"] {
            let args = Args::new(&["round.rs".to_owned(), "--lines".to_owned(), bad.to_owned()]);
            assert!(line_ranges(&args).is_err(), "{bad:?} must be refused");
        }
        let ok = Args::new(&["--lines".to_owned(), "7,9-11".to_owned()]);
        assert_eq!(line_ranges(&ok).unwrap(), [(7, 7), (9, 11)]);
    }

    /// A non-ASCII character before the literal must not shift the byte column, or `applied` would corrupt the
    /// line (it slices bytes).
    #[test]
    fn a_non_ascii_line_keeps_its_byte_columns() {
        let source = "let s = \"é\"; let n = 3;\n";
        let mutants = candidates(source, &[]);
        assert_eq!(mutants.len(), 1, "{mutants:?}");
        // The literal is ASCII and the prefix is not, so the byte column is past the two-byte `é`.
        assert_eq!(mutants[0].col, source.find("3").unwrap());
        assert_eq!(applied(source, &mutants[0]), "let s = \"é\"; let n = 4;\n");
    }
}
