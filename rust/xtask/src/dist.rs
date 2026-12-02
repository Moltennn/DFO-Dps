//! `cargo xtask dist`: the `dist:` pin records (`rust/dist-pins/*.json`) and the citations that depend on them.
//!
//! A fact read off a shipped, minified build is cited `dist:<chunk>:<sha16>:<offset>@<version>` and is valid only where
//! a pin record lists that chunk, its sha256 and its version. `rust/dfo-core/tests/ported_dist_pins.rs` enforces the
//! citations; this command maintains the records and repeats the check so a failure names the file without a test run.
//!
//! `--update` copies `vendor/dist-pins/<version>.json` into `rust/dist-pins/` byte for byte — the record is a verbatim
//! copy of the vendor's, never regenerated (see `rust/BUILD-14631.md`). Without `vendor/` the records are final.

use crate::{head_lines, repo_root, rust_dir};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One pin record: its version and `chunk -> sha256`.
struct Record {
    file: PathBuf,
    version: String,
    chunks: BTreeMap<String, String>,
}

fn records() -> Result<Vec<Record>, String> {
    let dir = rust_dir().join("dist-pins");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("{}: not JSON: {e}", path.display()))?;
        let version = value
            .get("version")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("{}: no version", path.display()))?
            .to_owned();
        let mut chunks = BTreeMap::new();
        for chunk in value
            .get("pinnedChunks")
            .and_then(|c| c.as_array())
            .ok_or_else(|| format!("{}: no pinnedChunks", path.display()))?
        {
            let name = chunk
                .get("chunk")
                .and_then(|c| c.as_str())
                .ok_or_else(|| format!("{}: a chunk without a name", path.display()))?;
            let sha = chunk
                .get("sha256")
                .and_then(|c| c.as_str())
                .ok_or_else(|| format!("{}: {name} without a sha256", path.display()))?;
            if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("{}: {name} has a malformed sha256", path.display()));
            }
            chunks.insert(name.to_owned(), sha.to_owned());
        }
        if chunks.is_empty() {
            return Err(format!("{}: no pinned chunks", path.display()));
        }
        out.push(Record {
            file: path,
            version,
            chunks,
        });
    }
    if out.is_empty() {
        return Err(format!("no pin records under {}", dir.display()));
    }
    Ok(out)
}

/// The kinds of tracked file that carry a citation.
fn is_text(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("rs" | "md" | "mjs" | "js" | "json")
    )
}

fn skip(name: &str) -> bool {
    matches!(name, "vendor" | "target" | "node_modules" | ".git" | "dist")
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !skip(&name) {
                collect(&path, out);
            }
        } else if is_text(&path) {
            out.push(path);
        }
    }
}

/// One `dist:<chunk>:<sha16>:<offset>@<version>` citation.
struct Cite {
    file: PathBuf,
    text: String,
    chunk: String,
    sha16: String,
    version: String,
}

fn citations(file: &Path, text: &str) -> Vec<Cite> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(found) = text[i..].find("dist:") {
        let start = i + found;
        if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
            i = start + 5;
            continue;
        }
        let rest = &text[start + 5..];
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '`' | ')' | ',' | '|' | ';' | '*'))
            .unwrap_or(rest.len());
        let cite = &rest[..end];
        i = start + 5 + end;
        let parts: Vec<&str> = cite.split(':').collect();
        if parts.len() != 3 {
            continue;
        }
        let Some((offset, after)) = parts[2].split_once('@') else {
            continue;
        };
        let version: String = after
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if version.is_empty() || offset.is_empty() {
            continue;
        }
        let sha16 = parts[1];
        if sha16.len() != 16 || !sha16.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        if !version.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        out.push(Cite {
            file: file.to_path_buf(),
            text: format!("dist:{}:{}:{}@{}", parts[0], sha16, offset, version),
            chunk: parts[0].to_owned(),
            sha16: sha16.to_owned(),
            version,
        });
    }
    out
}

/// `dist --check`: the records parse, the vendored copy (while `vendor/` exists — it does not in this tree; it went with
/// the JavaScript at `last-js`) is byte-identical, and every citation resolves to a pinned chunk.
pub fn check() -> Result<String, String> {
    let records = records()?;
    let mut bad = Vec::new();
    for record in &records {
        let vendor = repo_root()
            .join("vendor")
            .join("dist-pins")
            .join(record.file.file_name().unwrap_or_default());
        if vendor.exists() {
            let a = fs::read(&record.file).unwrap_or_default();
            let b = fs::read(&vendor).unwrap_or_default();
            if a != b {
                bad.push(format!(
                    "{}: not byte-identical to {}",
                    record.file.display(),
                    vendor.display()
                ));
            }
        }
    }
    let mut files = Vec::new();
    collect(&repo_root(), &mut files);
    let mut cites = Vec::new();
    for file in &files {
        if let Ok(text) = fs::read_to_string(file) {
            cites.extend(citations(file, &text));
        }
    }
    if cites.is_empty() {
        bad.push(
            "found no `dist:` citation at all; the scan is not reading the repository".to_owned(),
        );
    }
    for cite in &cites {
        let Some(record) = records.iter().find(|r| r.version == cite.version) else {
            bad.push(format!(
                "{}: {} carries no pin record for version {}",
                cite.file.display(),
                cite.text,
                cite.version
            ));
            continue;
        };
        match record.chunks.get(&cite.chunk) {
            None => bad.push(format!(
                "{}: {} cites chunk {}, which the {} record does not pin",
                cite.file.display(),
                cite.text,
                cite.chunk,
                cite.version
            )),
            Some(sha) if !sha.starts_with(&cite.sha16) => bad.push(format!(
                "{}: {} sha16 differs from the record",
                cite.file.display(),
                cite.text
            )),
            Some(_) => {}
        }
    }
    if bad.is_empty() {
        Ok(format!(
            "{} pin record(s), {} citation(s), every citation resolves",
            records.len(),
            cites.len()
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// `dist --update`: copy each vendored pin record into `rust/dist-pins/`, byte for byte.
pub fn update() -> Result<String, String> {
    let vendor = repo_root().join("vendor").join("dist-pins");
    if !vendor.exists() {
        return Err(format!(
            "{}: the vendored records are gone; the copies under rust/dist-pins/ are final (see rust/BUILD-14631.md)",
            vendor.display()
        ));
    }
    let target = rust_dir().join("dist-pins");
    fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    let mut copied = 0;
    for entry in fs::read_dir(&vendor)
        .map_err(|e| format!("{}: {e}", vendor.display()))?
        .flatten()
    {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let to = target.join(entry.file_name());
        fs::copy(entry.path(), &to).map_err(|e| format!("{}: {e}", to.display()))?;
        copied += 1;
        println!("copied {}", to.display());
    }
    Ok(format!(
        "{copied} record(s) copied verbatim into {}",
        target.display()
    ))
}

pub fn run(args: &crate::Args) -> i32 {
    let result = if args.flag("update") || args.flag("write") {
        update()
    } else {
        check()
    };
    match result {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(why) => {
            eprintln!("dist: {}", head_lines(&why, 40));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_citation_is_read_the_way_the_test_reads_it() {
        // Built piecewise: a literal `dist:` citation in a scanned source file would itself have to be pinned.
        let text = format!(
            "cited `{}chunk-A.js:9f201d8ae37fa0b8:835@0.1.14631` and {}other.js:0000000000000000:1@0.1.14631",
            "dist:", "dist:"
        );
        let found = citations(Path::new("a.md"), &text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].chunk, "chunk-A.js");
        assert_eq!(found[0].sha16, "9f201d8ae37fa0b8");
        assert_eq!(found[0].version, "0.1.14631");
    }

    #[test]
    fn a_word_boundary_and_a_bad_sha_are_not_citations() {
        let read = |body: &str| citations(Path::new("a.md"), &format!("dist:{body}"));
        assert!(read("a:abc:1@1.0").is_empty());
        assert!(read("a:9f201d8ae37fa0b8:1@").is_empty());
        assert!(citations(
            Path::new("a.md"),
            &format!("x{}a:9f201d8ae37fa0b8:1@1.0", "dist:")
        )
        .is_empty());
    }
}
