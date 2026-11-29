//! The committed manifests: the generated-table lock, the frozen vector sample and its oracle answers, and the
//! recompute tool for a sample whose generators no longer exist.
//!
//! Formats (unchanged from the JavaScript tools, so the committed files do not move):
//! - `rust/dfo-core/src/generated/MANIFEST`: `<file> <sha256>`, one `.rs` file per row, sorted. Provenance is the
//!   header comment (the source revision and generator).
//! - `rust/tests/frozen/MANIFEST`: `module <name> <gzip-sha256> <raw-sha256> <raw-bytes> <cases>`,
//!   `kind <name> <kind> kept/total <hand-picked|sampled>`, `branch <name> <kind> <field> <values>`.
//! - `rust/tests/frozen/oracle/MANIFEST`: `oracle <name> <script> <gzip-sha256> <raw-sha256> <raw-bytes> <lines>`.
//!
//! `kind ... total` is the full generated set's case count, which no longer exists once the generators are gone: it is
//! kept as history (the sample's provenance), never recomputed. [`update_sample`] rewrites only the fields it can still
//! derive from the committed `.txt.gz` files.

use crate::{gunzip, gzip, hex, rust_dir, sha256, sha256_hex};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// `rust/tests/frozen`.
pub fn frozen_dir() -> PathBuf {
    rust_dir().join("tests").join("frozen")
}

/// `rust/dfo-core/src/generated`.
pub fn generated_dir() -> PathBuf {
    rust_dir().join("dfo-core").join("src").join("generated")
}

/// The generated-table manifest path.
pub fn generated_manifest() -> PathBuf {
    generated_dir().join("MANIFEST")
}

/// The generated files as `name -> sha256`: every `.rs` file in `dir`, sorted, excluding the manifest.
pub fn generated_rows(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut rows = BTreeMap::new();
    walk_files(dir, dir, &mut rows)?;
    Ok(rows)
}

/// Every file under `dir` except `MANIFEST` itself, at any depth and of ANY extension, keyed by its `/`-separated
/// relative path (item 15: a subdirectory or a non-`.rs` file is generated output too, and an unhashed one is a hole in
/// the lock).
fn walk_files(root: &Path, dir: &Path, rows: &mut BTreeMap<String, String>) -> Result<(), String> {
    for entry in fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            walk_files(root, &path, rows)?;
            continue;
        }
        if path == root.join("MANIFEST") {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or(name.clone());
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        rows.insert(rel, sha256_hex(&bytes));
    }
    Ok(())
}

/// The manifest's `file sha256` rows.
pub fn parse_generated(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut rows = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split(' ').collect();
        let [file, sha] = fields.as_slice() else {
            return Err(format!(
                "MANIFEST:{}: expected `file sha256`, got `{line}`",
                i + 1
            ));
        };
        rows.insert((*file).to_owned(), (*sha).to_owned());
    }
    Ok(rows)
}

/// The generated lock's provenance: the revision the tables were generated from, in the manifest header.
pub const GENERATED_HEADER: &str = "# dfo-core generated tables | written by `cargo xtask data --lock`, checked by `cargo xtask gate` and `cargo test -p dfo-core --test generated_lock`\n# source: the repository revision and the generator below; the digests are over the committed bytes\n";

/// Check the generated tables against their manifest: a missing, extra or edited `.rs` file fails.
pub fn check_generated() -> Result<String, String> {
    let dir = generated_dir();
    let manifest = generated_manifest();
    let text = fs::read_to_string(&manifest).map_err(|e| {
        format!(
            "{}: {e}. Run `cargo xtask data --lock` to write it.",
            manifest.display()
        )
    })?;
    let want = parse_generated(&text)?;
    let got = generated_rows(&dir)?;
    let mut bad = Vec::new();
    for (name, sha) in &want {
        match got.get(name) {
            None => bad.push(format!("{name}: in MANIFEST, not on disk")),
            Some(actual) if actual != sha => {
                bad.push(format!("{name}: sha256 {actual}, MANIFEST {sha}"))
            }
            Some(_) => {}
        }
    }
    for name in got.keys() {
        if !want.contains_key(name) {
            bad.push(format!("{name}: on disk, not in MANIFEST"));
        }
    }
    if bad.is_empty() {
        Ok(format!(
            "{} generated files match their MANIFEST (provenance: {})",
            got.len(),
            generated_source(&text).unwrap_or("unrecorded")
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// The provenance header line (`# source revision <rev>` or `# hand-edited: ...`), if the manifest has one.
fn generated_source(text: &str) -> Option<&str> {
    text.lines().find_map(|l| {
        l.strip_prefix("# source revision ")
            .or_else(|| l.strip_prefix("# hand-edited: "))
            .or_else(|| l.strip_prefix("# regenerated: "))
            .map(str::trim)
    })
}

/// Write the generated lock. `provenance` is one header line, written verbatim: a revision only when the tables were
/// generated FROM that revision, otherwise `hand-edited: <why>` (item 15 — a hand edit must not borrow HEAD).
pub fn write_generated(provenance: &str) -> Result<String, String> {
    let dir = generated_dir();
    let rows = generated_rows(&dir)?;
    let mut out = String::from(GENERATED_HEADER);
    let header = if provenance.starts_with("source revision ")
        || provenance.starts_with("hand-edited: ")
        || provenance.starts_with("regenerated: ")
    {
        provenance.to_owned()
    } else {
        format!("hand-edited: {provenance}")
    };
    out.push_str(&format!(
        "# {header}\n# generator: tools/rust-data.mjs (the output this was generated from)\n"
    ));
    for (name, sha) in &rows {
        out.push_str(&format!("{name} {sha}\n"));
    }
    let manifest = generated_manifest();
    fs::write(&manifest, &out).map_err(|e| format!("{}: {e}", manifest.display()))?;
    Ok(format!(
        "{} rows written to {}",
        rows.len(),
        manifest.display()
    ))
}

/// One `module` row of a frozen vector MANIFEST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRow {
    pub name: String,
    pub gzip_sha: String,
    pub raw_sha: String,
    pub bytes: u64,
    pub cases: usize,
}

/// The result of [`read_sample`]: every module row, and the non-empty lines that are not module rows.
pub struct SampleManifest {
    pub modules: Vec<ModuleRow>,
    /// The `kind` and `branch` lines, in file order.
    pub others: Vec<String>,
}

/// Read and parse `<dir>/MANIFEST`.
pub fn read_sample(dir: &Path) -> Result<SampleManifest, String> {
    let path = dir.join("MANIFEST");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut modules = Vec::new();
    let mut others = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split(' ').collect();
        match f.as_slice() {
            ["module", name, gzip_sha, raw_sha, bytes, cases] => modules.push(ModuleRow {
                name: (*name).to_owned(),
                gzip_sha: (*gzip_sha).to_owned(),
                raw_sha: (*raw_sha).to_owned(),
                bytes: bytes
                    .parse()
                    .map_err(|_| format!("{}:{}: bad byte count", path.display(), i + 1))?,
                cases: cases
                    .parse()
                    .map_err(|_| format!("{}:{}: bad case count", path.display(), i + 1))?,
            }),
            _ => others.push(line.to_owned()),
        }
    }
    if modules.is_empty() {
        return Err(format!("{} names no module", path.display()));
    }
    Ok(SampleManifest { modules, others })
}

/// Verify a frozen vector sample against its own MANIFEST: gzip sha, decoded sha, decoded size, case count, and the
/// module set both ways (a file with no row, a row with no file). Also checks the `kind`/`branch` lock when committed.
pub fn verify_sample(dir: &Path) -> Result<String, String> {
    let manifest = read_sample(dir)?;
    let mut bad = Vec::new();
    if let Err(why) = check_kind_branch(dir) {
        bad.push(why);
    }
    for row in &manifest.modules {
        let path = dir.join(format!("{}.txt.gz", row.name));
        let packed = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                bad.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if sha256_hex(&packed) != row.gzip_sha {
            bad.push(format!("{}: gzip sha256 differs from MANIFEST", row.name));
        }
        let raw = match gunzip(&packed) {
            Ok(raw) => raw,
            Err(e) => {
                bad.push(format!("{}: not readable gzip: {e}", row.name));
                continue;
            }
        };
        if sha256_hex(&raw) != row.raw_sha {
            bad.push(format!(
                "{}: decoded sha256 differs from MANIFEST",
                row.name
            ));
        }
        if raw.len() as u64 != row.bytes {
            bad.push(format!(
                "{}: {} decoded bytes, MANIFEST {}",
                row.name,
                raw.len(),
                row.bytes
            ));
        }
        let cases = raw
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty() && l[0] != b'#')
            .count();
        if cases != row.cases {
            bad.push(format!(
                "{}: {cases} cases, MANIFEST {}",
                row.name, row.cases
            ));
        }
    }
    let on_disk: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".txt.gz").map(str::to_owned)
        })
        .collect();
    let recorded: Vec<String> = manifest.modules.iter().map(|m| m.name.clone()).collect();
    for name in &recorded {
        if !on_disk.contains(name) {
            bad.push(format!("{name}: MANIFEST row, no .txt.gz"));
        }
    }
    for name in &on_disk {
        if !recorded.contains(name) {
            bad.push(format!("{name}.txt.gz: no MANIFEST row"));
        }
    }
    if bad.is_empty() {
        let cases: usize = manifest.modules.iter().map(|m| m.cases).sum();
        Ok(format!(
            "{} modules, {cases} cases, every sha256 and count matches MANIFEST",
            manifest.modules.len()
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// One oracle answer's MANIFEST row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleRow {
    pub name: String,
    pub script: String,
    pub gzip_sha: String,
    pub raw_sha: String,
    pub bytes: u64,
    pub lines: usize,
}

/// Read `<dir>/MANIFEST` of a frozen oracle directory.
pub fn read_oracle(dir: &Path) -> Result<(Vec<OracleRow>, Vec<String>), String> {
    let path = dir.join("MANIFEST");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    let mut header = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            header.push(line.to_owned());
            continue;
        }
        let f: Vec<&str> = line.split(' ').collect();
        let ["oracle", name, script, gzip_sha, raw_sha, bytes, lines] = f.as_slice() else {
            return Err(format!(
                "{}:{}: malformed oracle line",
                path.display(),
                i + 1
            ));
        };
        rows.push(OracleRow {
            name: (*name).to_owned(),
            script: (*script).to_owned(),
            gzip_sha: (*gzip_sha).to_owned(),
            raw_sha: (*raw_sha).to_owned(),
            bytes: bytes
                .parse()
                .map_err(|_| format!("{}:{}: bad byte count", path.display(), i + 1))?,
            lines: lines
                .parse()
                .map_err(|_| format!("{}:{}: bad line count", path.display(), i + 1))?,
        });
    }
    if rows.is_empty() {
        return Err(format!("{} names no oracle", path.display()));
    }
    Ok((rows, header))
}

/// Verify a frozen oracle directory against its MANIFEST: gzip sha, decoded sha, decoded size, non-empty line count, and
/// the name set both ways.
pub fn verify_oracle(dir: &Path) -> Result<String, String> {
    let (rows, _) = read_oracle(dir)?;
    let mut bad = Vec::new();
    for row in &rows {
        let path = dir.join(format!("{}.txt.gz", row.name));
        let packed = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                bad.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if sha256_hex(&packed) != row.gzip_sha {
            bad.push(format!("{}: gzip sha256 differs from MANIFEST", row.name));
        }
        let raw = match gunzip(&packed) {
            Ok(raw) => raw,
            Err(e) => {
                bad.push(format!("{}: not readable gzip: {e}", row.name));
                continue;
            }
        };
        if sha256_hex(&raw) != row.raw_sha {
            bad.push(format!(
                "{}: decoded sha256 differs from MANIFEST",
                row.name
            ));
        }
        if raw.len() as u64 != row.bytes {
            bad.push(format!(
                "{}: {} decoded bytes, MANIFEST {}",
                row.name,
                raw.len(),
                row.bytes
            ));
        }
        let lines = raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count();
        if lines != row.lines {
            bad.push(format!(
                "{}: {lines} non-empty lines, MANIFEST {}",
                row.name, row.lines
            ));
        }
    }
    let on_disk: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".txt.gz").map(str::to_owned)
        })
        .collect();
    let recorded: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    for name in &recorded {
        if !on_disk.contains(name) {
            bad.push(format!("{name}: MANIFEST row, no .txt.gz"));
        }
    }
    for name in &on_disk {
        if !recorded.contains(name) {
            bad.push(format!("{name}.txt.gz: no MANIFEST row"));
        }
    }
    if bad.is_empty() {
        let lines: usize = rows.iter().map(|r| r.lines).sum();
        Ok(format!(
            "{} answers, {lines} lines, every sha256 and count matches MANIFEST",
            rows.len()
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// Recompute the `module` row fields from the committed `.txt.gz` files and check that nothing else moved, optionally
/// writing the manifest back. `kind ... total` and `branch` are left exactly as they are: they describe the full
/// generated set, which no longer exists.
///
/// Item 15: an update names its reason (kept as a `# moved` header line), and a module that lost cases is refused unless
/// `allow_fewer` is set — a silently shortened sample would pass every vector test with fewer answers.
pub fn update_sample(
    dir: &Path,
    write: bool,
    reason: &str,
    allow_fewer: bool,
) -> Result<String, String> {
    let path = dir.join("MANIFEST");
    let original = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest = read_sample(dir)?;
    let mut rows = Vec::new();
    for row in &manifest.modules {
        let file = dir.join(format!("{}.txt.gz", row.name));
        let packed = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let raw = gunzip(&packed).map_err(|e| format!("{}: {e}", file.display()))?;
        let cases = raw
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty() && l[0] != b'#')
            .count();
        if cases < row.cases && !allow_fewer {
            return Err(format!(
                "{}: {} cases now, {} recorded; a shortened sample needs the explicit `--allow-fewer` (and a reason)",
                row.name, cases, row.cases
            ));
        }
        rows.push(ModuleRow {
            name: row.name.clone(),
            gzip_sha: sha256_hex(&packed),
            raw_sha: sha256_hex(&raw),
            bytes: raw.len() as u64,
            cases,
        });
    }
    // The module set must still be the committed one: a stray file is a mistake, not a new module.
    let on_disk: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".txt.gz").map(str::to_owned)
        })
        .collect();
    for name in &on_disk {
        if !rows.iter().any(|r| &r.name == name) {
            return Err(format!(
                "{name}.txt.gz has no MANIFEST row: add one by hand"
            ));
        }
    }
    // Rewrite each `module` row in place: the `kind`/`branch` lines keep their exact position and text (they describe
    // the full set, which no longer exists to recompute).
    let order: Vec<String> = manifest.modules.iter().map(|m| m.name.clone()).collect();
    let by_name: BTreeMap<&str, &ModuleRow> = rows.iter().map(|r| (r.name.as_str(), r)).collect();
    let mut seen = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for line in original.lines() {
        if let Some(rest) = line.strip_prefix("module ") {
            let name = rest.split(' ').next().unwrap_or("");
            let Some(row) = by_name.get(name) else {
                return Err(format!(
                    "MANIFEST names module `{name}`, which has no .txt.gz"
                ));
            };
            lines.push(format!(
                "module {} {} {} {} {}",
                row.name, row.gzip_sha, row.raw_sha, row.bytes, row.cases
            ));
            seen.push(name.to_owned());
        } else {
            lines.push(line.to_owned());
        }
    }
    for name in &order {
        if !seen.contains(name) {
            return Err(format!("{name}: MANIFEST has no module row to rewrite"));
        }
    }
    let text = format!("{}\n", lines.join("\n"));
    let changed = text != original;
    if write {
        if changed {
            // The reason is the record of WHY the sample moved: a `# moved` header line above the first module row.
            let moved = format!("# moved {reason}: module rows recomputed");
            let mut ordered: Vec<String> = Vec::new();
            let mut inserted = false;
            for line in text.lines() {
                if !inserted && line.starts_with("module ") {
                    ordered.push(moved.clone());
                    inserted = true;
                }
                ordered.push(line.to_owned());
            }
            if !inserted {
                ordered.push(moved);
            }
            fs::write(&path, format!("{}\n", ordered.join("\n")))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(if changed {
            format!(
                "{}: module rows rewritten from the committed files",
                path.display()
            )
        } else {
            format!("{}: already current", path.display())
        })
    } else if changed {
        let first = text
            .lines()
            .zip(original.lines())
            .find(|(a, b)| a != b)
            .map(|(a, _)| a.to_owned())
            .unwrap_or_default();
        Err(format!(
            "{}: module rows differ from the committed files (run `cargo xtask frozen --update` to rewrite them)\n  now: {first}",
            path.display()
        ))
    } else {
        Ok(format!(
            "{}: module rows match the committed files",
            path.display()
        ))
    }
}

/// Recompute the oracle rows from the committed `.txt.gz` answers.
pub fn update_oracle(dir: &Path, reason: &str, allow_fewer: bool) -> Result<String, String> {
    let path = dir.join("MANIFEST");
    let original = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (rows, header) = read_oracle(dir)?;
    let mut lines: Vec<String> = header.clone();
    for row in &rows {
        let file = dir.join(format!("{}.txt.gz", row.name));
        let packed = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let raw = gunzip(&packed).map_err(|e| format!("{}: {e}", file.display()))?;
        let count = raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count();
        if count < row.lines && !allow_fewer {
            return Err(format!(
                "{}: {count} lines now, {} recorded; a shorter answer needs the explicit `--allow-fewer` (and a reason)",
                row.name, row.lines
            ));
        }
        lines.push(format!(
            "oracle {} {} {} {} {} {}",
            row.name,
            row.script,
            sha256_hex(&packed),
            sha256_hex(&raw),
            raw.len(),
            count
        ));
    }
    let text = format!("{}\n", lines.join("\n"));
    let changed = text != original;
    if changed {
        let moved = format!("# moved {reason}: oracle rows recomputed");
        let mut ordered: Vec<String> = Vec::new();
        let mut inserted = false;
        for line in text.lines() {
            if !inserted && line.starts_with("oracle ") {
                ordered.push(moved.clone());
                inserted = true;
            }
            ordered.push(line.to_owned());
        }
        if !inserted {
            ordered.push(moved);
        }
        fs::write(&path, format!("{}\n", ordered.join("\n")))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(format!(
            "{}: rows rewritten from the committed answers",
            path.display()
        ))
    } else {
        Ok(format!("{}: already current", path.display()))
    }
}

/// The `kind`/`branch` lines of a sample MANIFEST, verbatim: item 15's second hash lock. A hand edit to a `kind ...
/// kept/total` or `branch` row is a change to the record, and `--update` must not be able to hide it by re-deriving the
/// `module` rows around it. Returns the `# moved` and record lines as one string, so a test can pin it.
pub fn kind_branch_record(dir: &Path) -> Result<String, String> {
    let path = dir.join("MANIFEST");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let record: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("kind ") || l.starts_with("branch "))
        .collect();
    if record.is_empty() {
        return Err(format!("{}: no kind or branch lines", path.display()));
    }
    Ok(format!("{}\n", record.join("\n")))
}

/// A stable digest of [`kind_branch_record`], for a lock file and its check.
pub fn kind_branch_lock(dir: &Path) -> Result<String, String> {
    Ok(sha256_hex(kind_branch_record(dir)?.as_bytes()))
}

/// The committed lock beside the sample: `rust/tests/frozen/KIND-BRANCH.lock`, one hex digest of every `kind`/`branch`
/// line. `None` when the file does not exist, so a sample without a lock still verifies.
pub fn check_kind_branch(dir: &Path) -> Result<Option<String>, String> {
    let path = dir.join("KIND-BRANCH.lock");
    let Ok(want) = fs::read_to_string(&path) else {
        return Ok(None);
    };
    let want = want.trim();
    let got = kind_branch_lock(dir)?;
    if want != got {
        return Err(format!(
            "{}: the kind/branch record moved (sha256 {got}, lock {want}). Those lines are the frozen sample's history: \
             if the edit is intended, run `cargo xtask frozen --update --reason ID` and then `cargo xtask frozen --lock`",
            path.display()
        ));
    }
    Ok(Some(got))
}

/// Write the `kind`/`branch` lock beside the sample.
pub fn write_kind_branch(dir: &Path) -> Result<String, String> {
    let path = dir.join("KIND-BRANCH.lock");
    let digest = kind_branch_lock(dir)?;
    fs::write(&path, format!("{digest}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("{}: {digest}", path.display()))
}

/// Write one gzipped sample module and return the fields of its new `module` row. The helper a sample change uses when
/// the generators are gone: replace `<module>.txt.gz`, then `cargo xtask frozen --update`.
pub fn repack_module(dir: &Path, module: &str, raw: &[u8]) -> Result<String, String> {
    let packed = gzip(raw);
    let path = dir.join(format!("{module}.txt.gz"));
    fs::write(&path, &packed).map_err(|e| format!("{}: {e}", path.display()))?;
    let cases = raw
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty() && l[0] != b'#')
        .count();
    Ok(format!(
        "module {module} {} {} {} {cases}",
        hex(&sha256(&packed)),
        hex(&sha256(raw)),
        raw.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(label: &str) -> PathBuf {
        crate::scratch(label)
    }

    #[test]
    fn a_whitespace_edit_fails_the_generated_lock() {
        let dir = temp("genlock");
        fs::write(dir.join("a.rs"), "pub fn a() {}\n").unwrap();
        fs::write(dir.join("b.rs"), "pub const B: u8 = 1;\n").unwrap();
        let rows = generated_rows(&dir).unwrap();
        assert_eq!(rows.len(), 2);
        let mut text = String::new();
        for (name, sha) in &rows {
            text.push_str(&format!("{name} {sha}\n"));
        }
        let want = parse_generated(&text).unwrap();
        let got = generated_rows(&dir).unwrap();
        assert_eq!(want, got);
        // One added space is a different digest.
        fs::write(dir.join("a.rs"), "pub fn a() { }\n").unwrap();
        let got = generated_rows(&dir).unwrap();
        assert_ne!(want["a.rs"], got["a.rs"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_sample_module_round_trips_and_a_flipped_byte_fails_verify() {
        let dir = temp("sample");
        let raw = b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\n"
            .to_vec();
        let row = repack_module(&dir, "demo", &raw).unwrap();
        assert!(row.starts_with("module demo "), "{row}");
        fs::write(
            dir.join("MANIFEST"),
            format!("# header\n{row}\nkind demo a 1/2 sampled\n"),
        )
        .unwrap();
        assert!(verify_sample(&dir).is_ok());
        // Update is a no-op on unchanged bytes and does not touch `kind ... total`.
        let before = fs::read_to_string(dir.join("MANIFEST")).unwrap();
        assert!(update_sample(&dir, true, "demo", false).is_ok());
        assert_eq!(fs::read_to_string(dir.join("MANIFEST")).unwrap(), before);
        // A flipped byte behind the MANIFEST fails, and `--update` recomputes it.
        let mut flipped = raw.clone();
        flipped[4] = b'X';
        fs::write(dir.join("demo.txt.gz"), gzip(&flipped)).unwrap();
        let err = verify_sample(&dir).unwrap_err();
        assert!(err.contains("differs"), "{err}");
        update_sample(&dir, true, "demo", false).unwrap();
        assert!(verify_sample(&dir).is_ok());
        let after = fs::read_to_string(dir.join("MANIFEST")).unwrap();
        assert!(after.contains("kind demo a 1/2 sampled"));
        // Item 15: the reason is recorded as a header line.
        assert!(
            after.contains("# moved demo: module rows recomputed"),
            "{after}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Item 15: a module that lost cases is refused unless `--allow-fewer` is explicit.
    #[test]
    fn a_shortened_sample_needs_the_explicit_flag() {
        let dir = temp("sample-shorter");
        let raw = b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\nkind b 4 5 6\n"
            .to_vec();
        let row = repack_module(&dir, "demo", &raw).unwrap();
        fs::write(
            dir.join("MANIFEST"),
            format!("{row}\nkind demo a 2/2 sampled\n"),
        )
        .unwrap();
        // Two cases recorded, one now committed.
        let shorter =
            b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\n"
                .to_vec();
        fs::write(dir.join("demo.txt.gz"), gzip(&shorter)).unwrap();
        let err = update_sample(&dir, true, "short", false).unwrap_err();
        assert!(err.contains("--allow-fewer"), "{err}");
        assert!(update_sample(&dir, true, "short", true).is_ok());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Item 15: the `kind`/`branch` record has its own lock, so a hand edit of the history is a digest change.
    #[test]
    fn the_kind_and_branch_record_has_its_own_digest() {
        let dir = temp("sample-lock");
        let raw = b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\n"
            .to_vec();
        let row = repack_module(&dir, "demo", &raw).unwrap();
        fs::write(
            dir.join("MANIFEST"),
            format!("{row}\nkind demo a 1/99 sampled\nbranch demo a build 14512\n"),
        )
        .unwrap();
        let locked = kind_branch_lock(&dir).unwrap();
        let record = kind_branch_record(&dir).unwrap();
        assert!(record.contains("kind demo a 1/99 sampled"));
        assert!(record.contains("branch demo a build 14512"));
        // A hand edit to the total moves the digest; the module row does not.
        fs::write(
            dir.join("MANIFEST"),
            format!("{row}\nkind demo a 2/99 sampled\nbranch demo a build 14512\n"),
        )
        .unwrap();
        assert_ne!(kind_branch_lock(&dir).unwrap(), locked);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_update_never_rewrites_the_historical_total_or_branch_lines() {
        let dir = temp("sample-history");
        let raw = b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\n"
            .to_vec();
        let row = repack_module(&dir, "demo", &raw).unwrap();
        // `kind ... total` is 99 and a `branch` line follows: both describe the full set and must survive verbatim.
        let original =
            format!("# header\n{row}\nkind demo a 1/99 sampled\nbranch demo a build 14512,14631\n");
        fs::write(dir.join("MANIFEST"), &original).unwrap();
        update_sample(&dir, true, "same", false).unwrap();
        let after = fs::read_to_string(dir.join("MANIFEST")).unwrap();
        assert_eq!(after, original, "an unchanged module must not move a byte");
        assert!(after.contains("kind demo a 1/99 sampled"));
        assert!(after.contains("branch demo a build 14512,14631"));

        // A changed module: only its `module` row moves, the history stays.
        let mut flipped = raw.clone();
        flipped[4] = b'X';
        fs::write(dir.join("demo.txt.gz"), gzip(&flipped)).unwrap();
        update_sample(&dir, true, "demo", false).unwrap();
        let after = fs::read_to_string(dir.join("MANIFEST")).unwrap();
        assert!(after.contains("kind demo a 1/99 sampled"), "{after}");
        assert!(after.contains("branch demo a build 14512,14631"), "{after}");
        assert_ne!(
            after.lines().find(|l| l.starts_with("module ")),
            original.lines().find(|l| l.starts_with("module ")),
            "the module row is the one line that moves"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Item 15: a generated-table lock covers a subdirectory and a non-`.rs` file too.
    #[test]
    fn the_generated_lock_covers_subdirectories_and_non_rust_files() {
        let dir = temp("genlock-deep");
        fs::create_dir_all(dir.join("nested")).unwrap();
        fs::write(dir.join("nested/data.json"), "{\"a\":1}\n").unwrap();
        fs::write(dir.join("table.rs"), "pub const T: u8 = 1;\n").unwrap();
        let rows = generated_rows(&dir).unwrap();
        assert!(rows.contains_key("nested/data.json"), "{rows:?}");
        assert!(rows.contains_key("table.rs"), "{rows:?}");
        // A change in the non-Rust file is a digest change.
        let before = rows["nested/data.json"].clone();
        fs::write(dir.join("nested/data.json"), "{\"a\":2}\n").unwrap();
        assert_ne!(generated_rows(&dir).unwrap()["nested/data.json"], before);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Item 15: `data --lock` writes the provenance it is given, and a hand-edited lock says so.
    #[test]
    fn the_generated_header_records_the_provenance_it_is_given() {
        let dir = temp("genlock-header");
        fs::write(dir.join("a.rs"), "pub fn a() {}\n").unwrap();
        let text = format!(
            "{}{}",
            GENERATED_HEADER,
            "# hand-edited: a fixed 14512 row\n# generator: tools/rust-data.mjs\n"
        );
        fs::write(dir.join("MANIFEST"), text).unwrap();
        let read = fs::read_to_string(dir.join("MANIFEST")).unwrap();
        assert_eq!(
            generated_source(&read),
            Some("a fixed 14512 row"),
            "a hand-edited header must not claim a revision"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_or_extra_module_fails_verify() {
        let dir = temp("sample-set");
        let raw = b"# dfo-core golden vectors | generator: tools/rust-vectors.mjs\nkind a 1 2 3\n"
            .to_vec();
        let row = repack_module(&dir, "one", &raw).unwrap();
        fs::write(dir.join("MANIFEST"), format!("{row}\n")).unwrap();
        fs::write(dir.join("two.txt.gz"), gzip(&raw)).unwrap();
        let err = verify_sample(&dir).unwrap_err();
        assert!(err.contains("no MANIFEST row"), "{err}");
        fs::remove_file(dir.join("two.txt.gz")).unwrap();
        assert!(verify_sample(&dir).is_ok());
        fs::remove_file(dir.join("one.txt.gz")).unwrap();
        let err = verify_sample(&dir).unwrap_err();
        assert!(err.contains("no .txt.gz"), "{err}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_oracle_answer_round_trips_and_a_short_answer_fails() {
        let dir = temp("oracle");
        let raw = b"line one\nline two\n\n".to_vec();
        let packed = gzip(&raw);
        fs::write(dir.join("demo.txt.gz"), &packed).unwrap();
        let row = format!(
            "oracle demo scripts/demo.mjs {} {} {} 2",
            sha256_hex(&packed),
            sha256_hex(&raw),
            raw.len()
        );
        fs::write(dir.join("MANIFEST"), format!("# header\n{row}\n")).unwrap();
        assert!(verify_oracle(&dir).is_ok());
        assert!(update_oracle(&dir, "same", false).is_ok());
        fs::write(dir.join("demo.txt.gz"), gzip(b"line one\n")).unwrap();
        assert!(verify_oracle(&dir).is_err());
        // Item 15: a shorter answer needs the explicit flag.
        assert!(update_oracle(&dir, "short", false).is_err());
        assert!(update_oracle(&dir, "short", true).is_ok());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn gzip_round_trips_through_the_committed_form() {
        let raw = b"the payload\n".to_vec();
        let packed = gzip(&raw);
        assert_eq!(packed[..2], [0x1f, 0x8b]);
        assert_eq!(gunzip(&packed).unwrap(), raw);
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(b"x").unwrap();
        encoder.finish().unwrap();
    }
}
