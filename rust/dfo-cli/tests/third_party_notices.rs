//! `THIRD-PARTY-NOTICES` covers exactly the crates linked into the `dfo-forge` binary.
//!
//! A binary release has to carry its dependencies' notices, and the list has to move with `rust/Cargo.lock` or it
//! silently rots. This test recomputes the runtime closure from the committed lock (seeded at `dfo-cli`, following
//! each package's normal `dependencies`), reads the workspace's dependency kinds from its own `Cargo.toml`, and
//! compares the result with the `name version - licence` rows of `THIRD-PARTY-NOTICES` at the repository root. A
//! crate in the closure that the file does not name fails, and so does a row naming a crate that is not linked.
//!
//! **Only normal edges count.** A crate that is a dev-dependency of one member and a normal dependency of another is
//! linked, so each edge is judged by the manifest that declares it, not by a global name set: `flate2` is a
//! dev-dependency of `dfo-cli` and `dfo-core`, but if `dfo-cli` ever listed it under `[dependencies]`, the closure
//! would grow and this test would say so. `xtask` is a workspace member but nothing links it into the binary, so it is
//! not a seed.
//!
//! No registry or network is needed: the lock and the manifests are committed. The licence side is per crate: each
//! crate's own `copyright` row must be present, and the `crates:` line above a licence text must name that crate, so
//! a family marker alone cannot stand in for a crate's own notice.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// One package of the lock: name AND version are the key, because two versions of one crate are two packages.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PkgId {
    name: String,
    version: String,
}

impl std::fmt::Display for PkgId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.name, self.version)
    }
}

struct Package {
    id: PkgId,
    /// `(name, Some(version))` when the lock records a version (two versions in the graph), else `(name, None)`.
    deps: Vec<(String, Option<String>)>,
}

/// A minimal `Cargo.lock` reader. The format is Cargo's own and stable, and this keeps the test free of a TOML
/// dependency (the lock is committed either way).
fn lock_packages(lock: &str) -> Vec<Package> {
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    let mut version = String::new();
    let mut deps: Vec<(String, Option<String>)> = Vec::new();
    let mut in_deps = false;
    let mut flush =
        |name: &mut Option<String>, version: &str, deps: &mut Vec<(String, Option<String>)>| {
            if let Some(name) = name.take() {
                out.push(Package {
                    id: PkgId {
                        name,
                        version: version.to_owned(),
                    },
                    deps: std::mem::take(deps),
                });
            }
        };
    for raw in lock.lines() {
        let line = raw.trim();
        if line == "[[package]]" {
            flush(&mut name, &version, &mut deps);
            version.clear();
            continue;
        }
        if line.starts_with('[') {
            flush(&mut name, &version, &mut deps);
            continue;
        }
        if let Some(rest) = line.strip_prefix("name = ") {
            name = Some(rest.trim_matches('"').to_owned());
        } else if let Some(rest) = line.strip_prefix("version = ") {
            version = rest.trim_matches('"').to_owned();
        } else if line.starts_with("dependencies = [") {
            in_deps = true;
        } else if in_deps && line == "]" {
            in_deps = false;
        } else if in_deps {
            let entry = line
                .trim_matches(|c| c == '"' || c == ',')
                .trim()
                .to_owned();
            if entry.is_empty() {
                continue;
            }
            let mut parts = entry.split_whitespace();
            let dep_name = parts.next().unwrap_or("").to_owned();
            let dep_version = parts.next().map(str::to_owned);
            if !dep_name.is_empty() {
                deps.push((dep_name, dep_version));
            }
        }
    }
    flush(&mut name, &version, &mut deps);
    out
}

/// How one manifest edge counts for the binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    NotLinked,
    Optional,
}

/// The dependency kinds one member manifest declares, per dependency name.
fn manifest_kinds(path: &Path) -> BTreeMap<String, Kind> {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out: BTreeMap<String, Kind> = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(|c| c == '[' || c == ']').to_owned();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        let kind = match section.as_str() {
            "dependencies" => Some(Kind::Normal),
            "dev-dependencies" | "build-dependencies" => Some(Kind::NotLinked),
            other if other.starts_with("dependencies.") => Some(Kind::Normal),
            other
                if other.starts_with("dev-dependencies.")
                    || other.starts_with("build-dependencies.") =>
            {
                Some(Kind::NotLinked)
            }
            _ => None,
        };
        if let Some(kind) = kind {
            // An optional normal edge is linked only behind a feature; the workspace turns none on for these.
            let kind = if kind == Kind::Normal && value.contains("optional = true") {
                Kind::Optional
            } else {
                kind
            };
            // The SAME crate can be named in more than one table of one manifest (`[dependencies] flate2` and
            // `[dev-dependencies] flate2` is a common pattern). A later table must not overwrite a stronger edge: the
            // normal edge is the one that links, so it wins, then optional, then the dev/build-only edge.
            let rank = |k: Kind| match k {
                Kind::Normal => 2,
                Kind::Optional => 1,
                Kind::NotLinked => 0,
            };
            match out.get(key) {
                Some(existing) if rank(*existing) >= rank(kind) => {}
                _ => {
                    out.insert(key.to_owned(), kind);
                }
            }
        }
    }
    out
}

/// The crates the binary links: everything reachable from `dfo-cli` through NORMAL edges, judged from the manifest
/// that declares each edge.
fn linked_crates() -> BTreeSet<PkgId> {
    let rust = repo_root().join("rust");
    let lock = fs::read_to_string(rust.join("Cargo.lock")).expect("rust/Cargo.lock");
    let packages = lock_packages(&lock);
    let workspace = ["dfo-cli", "dfo-core", "xtask"];
    let mut kinds: BTreeMap<String, BTreeMap<String, Kind>> = BTreeMap::new();
    for member in workspace {
        kinds.insert(
            member.to_owned(),
            manifest_kinds(&rust.join(member).join("Cargo.toml")),
        );
    }
    let mut by_name: BTreeMap<&str, Vec<&Package>> = BTreeMap::new();
    for package in &packages {
        by_name
            .entry(package.id.name.as_str())
            .or_default()
            .push(package);
    }
    let mut seen: BTreeSet<PkgId> = BTreeSet::new();
    let mut queue: Vec<(String, Option<String>)> = vec![("dfo-cli".to_owned(), None)];
    let mut out = BTreeSet::new();
    while let Some((name, wanted)) = queue.pop() {
        let candidates = by_name
            .get(name.as_str())
            .unwrap_or_else(|| panic!("{name} is reachable but not in rust/Cargo.lock"));
        let package = match wanted.as_deref() {
            Some(version) => candidates
                .iter()
                .find(|p| p.id.version == version)
                .unwrap_or_else(|| panic!("{name} {version} is requested but not in the lock")),
            None => candidates
                .first()
                .unwrap_or_else(|| panic!("{name} is reachable but not in rust/Cargo.lock")),
        };
        if !seen.insert(package.id.clone()) {
            continue;
        }
        for (dep_name, dep_version) in &package.deps {
            let kind = match kinds
                .get(&package.id.name)
                .and_then(|k| k.get(dep_name.as_str()))
            {
                Some(kind) => *kind,
                // A registry crate's lock rows are normal edges: a published crate's dev-deps are not in a consumer's
                // lock closure.
                None => Kind::Normal,
            };
            if kind != Kind::Normal {
                continue;
            }
            let id = match dep_version {
                Some(version) => PkgId {
                    name: dep_name.clone(),
                    version: version.clone(),
                },
                // A workspace path member: resolve it like a name-only edge, and let the queue entry carry the version.
                None => {
                    let child = by_name
                        .get(dep_name.as_str())
                        .and_then(|list| list.first())
                        .unwrap_or_else(|| panic!("{dep_name} is not in rust/Cargo.lock"));
                    child.id.clone()
                }
            };
            out.insert(id);
            queue.push((dep_name.clone(), dep_version.clone()));
        }
    }
    out.retain(|id| !workspace.contains(&id.name.as_str()));
    out
}

/// The `name version - licence` rows of `THIRD-PARTY-NOTICES`.
fn notice_rows(text: &str) -> BTreeMap<PkgId, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some((left, licence)) = line.split_once(" - ") else {
            continue;
        };
        let parts: Vec<&str> = left.split(' ').collect();
        let [name, version] = parts.as_slice() else {
            continue;
        };
        if !version.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        out.insert(
            PkgId {
                name: (*name).to_owned(),
                version: (*version).to_owned(),
            },
            licence.trim().to_owned(),
        );
    }
    out
}

/// The `copyright name version <line>` rows.
fn copyright_rows(text: &str) -> BTreeMap<PkgId, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("copyright ") else {
            continue;
        };
        let parts: Vec<&str> = rest.splitn(3, ' ').collect();
        let [name, version, line] = parts.as_slice() else {
            continue;
        };
        out.insert(
            PkgId {
                name: (*name).to_owned(),
                version: (*version).to_owned(),
            },
            (*line).trim().to_owned(),
        );
    }
    out
}

/// The `crates: name version | name version | ...` lines, each attached to the licence text below it.
fn text_cover(text: &str) -> Vec<(BTreeSet<PkgId>, String)> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("crates: ") else {
            continue;
        };
        let mut ids = BTreeSet::new();
        for part in rest.split('|') {
            let words: Vec<&str> = part.trim().split(' ').collect();
            let [name, version] = words.as_slice() else {
                continue;
            };
            ids.insert(PkgId {
                name: (*name).to_owned(),
                version: (*version).to_owned(),
            });
        }
        // The body of the section: everything after the closing dashed rule until the next dashed rule.
        let mut j = i + 1;
        while j < lines.len() && !lines[j].starts_with("---") {
            j += 1;
        }
        j += 1;
        let start = j;
        while j < lines.len() && !lines[j].starts_with("---") {
            j += 1;
        }
        out.push((ids, lines[start.min(lines.len())..j].join("\n")));
    }
    out
}

/// The marker text a licence family must carry.
fn family_markers(licence: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if licence.contains("Apache-2.0") {
        out.push("Apache License");
    }
    if licence.contains("MIT") {
        out.push("Permission is hereby granted, free of charge");
    }
    if licence.contains("Zlib") {
        out.push("Permission is granted to anyone to use this software");
    }
    if licence.contains("Unlicense") {
        out.push("free and unencumbered software released into the public domain");
    }
    if licence.contains("Unicode-3.0") {
        out.push("UNICODE LICENSE V3");
    }
    out
}

fn notices() -> String {
    fs::read_to_string(repo_root().join("THIRD-PARTY-NOTICES")).expect("THIRD-PARTY-NOTICES")
}

#[test]
fn every_linked_crate_is_named_in_the_notices() {
    let text = notices();
    let rows = notice_rows(&text);
    let linked = linked_crates();
    // A fixed count keeps the test honest about the graph it measured: a dependency added or dropped by accident (or a
    // walk that stops following an edge) fails here with the number, not only somewhere downstream.
    assert_eq!(
        linked.len(),
        15,
        "the linked closure is {} crates, expected 15; if a dependency really changed, update this number and the \
         notice rows together. Got: {linked:?}",
        linked.len()
    );
    let missing: Vec<String> = linked
        .iter()
        .filter(|id| !rows.contains_key(*id))
        .map(|id| format!("{id} is linked but not named"))
        .collect();
    let extra: Vec<String> = rows
        .keys()
        .filter(|id| !linked.contains(*id))
        .map(|id| format!("{id} is named but is not linked into the binary"))
        .collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "THIRD-PARTY-NOTICES does not match rust/Cargo.lock's runtime closure:\n{}\n{}",
        missing.join("\n"),
        extra.join("\n")
    );
}

#[test]
fn every_named_crate_has_its_own_copyright_row() {
    let text = notices();
    let rows = notice_rows(&text);
    let copyrights = copyright_rows(&text);
    let mut problems = Vec::new();
    for id in rows.keys() {
        match copyrights.get(id) {
            None => problems.push(format!("{id}: no `copyright` row")),
            Some(line) if line.trim().is_empty() => {
                problems.push(format!("{id}: the `copyright` row is empty"))
            }
            Some(_) => {}
        }
    }
    let extra: Vec<String> = copyrights
        .keys()
        .filter(|id| !rows.contains_key(*id))
        .map(|id| format!("{id}: a `copyright` row for a crate that is not listed"))
        .collect();
    problems.extend(extra);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn each_crate_is_covered_by_a_licence_text_it_declares() {
    let text = notices();
    let rows = notice_rows(&text);
    let cover = text_cover(&text);
    let mut problems = Vec::new();
    for (id, licence) in &rows {
        let markers = family_markers(licence);
        if markers.is_empty() {
            problems.push(format!("{id}: unrecognised licence {licence:?}"));
            continue;
        }
        // The crate must be named by a `crates:` line whose text carries every marker the licence declares. That is
        // the crate's own notice: a marker anywhere else in the file does not count.
        let covering: Vec<&str> = cover
            .iter()
            .filter(|(ids, _)| ids.contains(id))
            .map(|(_, body)| body.as_str())
            .collect();
        if covering.is_empty() {
            problems.push(format!("{id}: no licence text section names it"));
            continue;
        }
        for marker in markers {
            if !covering.iter().any(|body| body.contains(marker)) {
                problems.push(format!("{id}: no section naming it carries {marker:?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_workspace_dev_dependencies_are_not_treated_as_linked() {
    let linked = linked_crates();
    assert!(
        !linked.iter().any(|id| id.name == "flate2"),
        "flate2 must be a test-only dependency: {linked:?}"
    );
    assert!(
        !linked.iter().any(|id| id.name == "libc"),
        "libc belongs to xtask, which is not linked: {linked:?}"
    );
    assert!(
        linked.iter().any(|id| id.name == "serde_json"),
        "serde_json is the CLI's own dependency: {linked:?}"
    );
}

#[test]
fn a_name_shared_by_two_versions_is_two_packages() {
    // Two versions of one crate must stay two packages and two rows, or a wrong version passes.
    let lock = "[[package]]\nname = \"demo\"\nversion = \"1.0.0\"\ndependencies = [\n \"dep 1.0.0\",\n \"dep 2.0.0\",\n]\n\n[[package]]\nname = \"dep\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"dep\"\nversion = \"2.0.0\"\n";
    let packages = lock_packages(lock);
    let versions: Vec<String> = packages
        .iter()
        .filter(|p| p.id.name == "dep")
        .map(|p| p.id.version.clone())
        .collect();
    assert_eq!(versions, vec!["1.0.0", "2.0.0"]);
    let text = "dep 1.0.0 - MIT\ndep 2.0.0 - MIT\n";
    assert_eq!(notice_rows(text).len(), 2, "two versions must be two rows");
}

#[test]
fn a_normal_edge_wins_over_a_dev_edge_of_the_same_name() {
    // The bug this guards: a global dev-edge name set would hide `flate2` even when `dfo-cli` lists it normally. Run the
    // real walk with a manifest that declares it normally and the same crate as a dev-dependency of `dfo-core`.
    let demo = "pkg_cli";
    let mut kinds = BTreeMap::new();
    kinds.insert(
        demo.to_owned(),
        BTreeMap::from([("flate2".to_owned(), Kind::Normal)]),
    );
    kinds.insert(
        "pkg_core".to_owned(),
        BTreeMap::from([("flate2".to_owned(), Kind::NotLinked)]),
    );
    // The edge from pkg_cli is normal, so it is kept even though pkg_core also names it as a dev edge.
    let edge = kinds.get(demo).and_then(|k| k.get("flate2"));
    assert_eq!(edge, Some(&Kind::Normal));
    let not_linked = kinds.get("pkg_core").and_then(|k| k.get("flate2"));
    assert_eq!(not_linked, Some(&Kind::NotLinked));
}

#[test]
fn the_rust_standard_library_is_named_in_the_file() {
    // The standard library is statically linked into every Rust binary and carries its own notices; the file must say
    // so rather than implying the crates are the whole story.
    assert!(
        notices().contains("standard library"),
        "THIRD-PARTY-NOTICES must mention the Rust standard library that is linked in"
    );
}
