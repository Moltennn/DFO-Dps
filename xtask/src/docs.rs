//! `cargo xtask docs`: the tier a documentation-only change runs. Four checks, nothing else: the `dist:` citations in
//! every Markdown file, the two tests that read documentation, and every relative link target in the Markdown.
//!
//! It is what the pre-push hook and CI run when every changed file is in `xtask/docs-only.paths`, so it must stay
//! seconds on a warm build. A docs edit can still break the pin records, the waivers, the notices or a link; it cannot
//! move a number, so no other suite is needed.

use crate::{dist, head_lines, root, run_in};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The directories no Markdown file of ours lives in (the same skip list as the `dist:` scan).
fn skip(name: &str) -> bool {
    matches!(name, "vendor" | "target" | "node_modules" | ".git" | "dist")
}

fn markdown(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !skip(&name) {
                markdown(&path, out);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
            out.push(path);
        }
    }
}

/// Every link target in `text` (`[text](target)` and `![alt](target)`) outside a code fence. Fenced code is skipped:
/// an example link there is not a link.
fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut i = 0;
        while let Some(found) = line[i..].find("](") {
            let start = i + found + 2;
            let rest = &line[start..];
            let end = rest.find(')').unwrap_or(rest.len());
            out.push(rest[..end].trim().to_owned());
            i = start + end;
        }
    }
    out
}

/// A target with a scheme (`https:`, `mailto:`, `data:`) points outside the checkout.
fn has_scheme(target: &str) -> bool {
    match target.split_once(':') {
        Some((scheme, _)) => {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        None => false,
    }
}

/// The links in the repository's Markdown: `count` relative ones, and every one whose target is missing.
fn link_problems(dir: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    markdown(dir, &mut files);
    files.sort();
    let mut bad = Vec::new();
    let mut count = 0;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for target in links(&text) {
            let path = target
                .split(['#', '?'])
                .next()
                .unwrap_or_default()
                .trim_matches(|c| c == '<' || c == '>');
            if path.is_empty() || has_scheme(path) {
                continue;
            }
            count += 1;
            let base = file.parent().unwrap_or(dir);
            let full = match path.strip_prefix('/') {
                Some(rest) => dir.join(rest),
                None => base.join(path),
            };
            if !full.exists() {
                bad.push(format!(
                    "{}: {target} does not exist",
                    file.strip_prefix(dir).unwrap_or(file).display()
                ));
            }
        }
    }
    if bad.is_empty() {
        Ok(format!(
            "{count} relative link(s) in {} Markdown file(s), every target exists",
            files.len()
        ))
    } else {
        Err(bad.join("\n"))
    }
}

/// The patterns in `xtask/docs-only.paths`, comments and blank lines dropped.
pub fn documentation_paths(dir: &Path) -> Result<Vec<String>, String> {
    let path = dir.join("xtask/docs-only.paths");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let patterns: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect();
    if patterns.is_empty() {
        return Err(format!("{}: no patterns", path.display()));
    }
    Ok(patterns)
}

/// Shell `case` semantics for one pattern: `*` matches any run (including `/`), `?` one character, everything else is
/// literal. The hook and CI match with shell `case` itself; this is the same rule in Rust, for the tests.
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some(b'*') => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            Some(b'?') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some(c) => n.first() == Some(c) && go(&p[1..], &n[1..]),
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

/// Is `name` (a repository-relative path) documentation only under `patterns`?
pub fn is_documentation_path(patterns: &[String], name: &str) -> bool {
    patterns.iter().any(|pattern| matches(pattern, name))
}

fn step(name: &str, ok: bool, summary: &str, detail: &str) -> bool {
    println!("[{}] {name}: {summary}", if ok { " ok " } else { "FAIL" });
    if !ok && !detail.is_empty() {
        for line in head_lines(detail, 25).lines() {
            println!("       {line}");
        }
    }
    ok
}

pub fn run(args: &crate::Args) -> i32 {
    if let Err(why) = args.validate("docs", &[], &[], 0) {
        eprintln!("docs: {why}");
        return 2;
    }
    let started = Instant::now();
    println!("docs tier: dist citations, the documentation tests and the Markdown links");
    let mut failed = false;

    // 1. The `dist:` pin records and every citation in the repository.
    match dist::check() {
        Ok(text) => failed |= !step("dist citations", true, &text, ""),
        Err(why) => failed |= !step("dist citations", false, "a citation does not resolve", &why),
    };

    // 2. The two tests that read documentation: the waivers and the third-party notices. They do not need the gate's
    //    hermetic PATH (no external process is spawned), so a plain `cargo test` in this process's environment is right.
    for (krate, target) in [
        ("dfo-core", "ported_waivers"),
        ("dfo-forge", "third_party_notices"),
    ] {
        let args: Vec<String> = ["test", "--locked", "--quiet", "-p", krate, "--test", target]
            .iter()
            .map(|w| (*w).to_owned())
            .collect();
        let r = run_in(
            "cargo",
            &args,
            &root(),
            &[],
            Some(Duration::from_secs(1800)),
        );
        failed |= !step(
            &format!("test {target}"),
            r.ok(),
            &if r.ok() {
                format!("passed ({:.1}s)", r.secs)
            } else {
                format!("exit {}", r.status.unwrap_or(-1))
            },
            &r.out,
        );
    }

    // 3. Every relative link target in the Markdown exists.
    match link_problems(&root()) {
        Ok(text) => failed |= !step("Markdown links", true, &text, ""),
        Err(why) => {
            failed |= !step(
                "Markdown links",
                false,
                "a relative link target is missing",
                &why,
            )
        }
    };

    println!(
        "docs tier {} in {:.1}s",
        if failed { "FAILED" } else { "passed" },
        started.elapsed().as_secs_f64()
    );
    if failed {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_read_outside_code_fences_only() {
        let text = "```\n[fake](missing.md)\n```\n[real](LICENSE) ![svg](docs/badge.svg) [anchor](#x) [web](https://x)";
        assert_eq!(
            links(text),
            vec![
                "LICENSE".to_owned(),
                "docs/badge.svg".to_owned(),
                "#x".to_owned(),
                "https://x".to_owned(),
            ]
        );
    }

    #[test]
    fn a_scheme_is_not_a_path_and_an_anchor_names_nothing() {
        assert!(has_scheme("https://example.invalid/a.md"));
        assert!(has_scheme("mailto:x@example.invalid"));
        assert!(!has_scheme("docs/ARCHITECTURE.md"));
        assert!(!has_scheme("../NOTICE"));
    }

    #[test]
    fn every_relative_link_in_this_repository_exists() {
        // The repo's own Markdown: one broken link is a docs-tier failure, and this is that check without cargo.
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let dir = dir.canonicalize().unwrap_or(dir);
        if let Err(why) = link_problems(&dir) {
            panic!("{why}");
        }
    }

    #[test]
    fn a_missing_link_target_is_caught() {
        // A negative control: the check is not a no-op. A scratch tree with one good and one broken link.
        let dir = crate::scratch("docs-links");
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join("NOTICE"), "notice\n").unwrap();
        std::fs::write(
            dir.join("docs/a.md"),
            "See [notice](../NOTICE) and [gone](missing.md).\n",
        )
        .unwrap();
        let why = link_problems(&dir).expect_err("a missing target is a failure");
        assert!(
            why.contains("docs/a.md: missing.md does not exist"),
            "{why}"
        );
        std::fs::write(
            dir.join("docs/a.md"),
            "See [notice](../NOTICE) and [gone](../LICENSE).\n",
        )
        .unwrap();
        std::fs::write(dir.join("LICENSE"), "licence\n").unwrap();
        assert!(link_problems(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
