//! `cargo xtask clean`: the manual disk-hygiene command. Removes `target/` and `tests/vectors/` (the dev build tree and
//! the generated full vector set) after printing what they hold. It is NEVER a gate or test step: only a person runs it,
//! because a cold rebuild is minutes and `tests/vectors/` is reproducible but slow to regenerate.
//!
//! Both paths are fixed, below the repository root; nothing a caller passes can reach another directory. A symlink at
//! either path is removed as a LINK (never followed), so a `tests/vectors` that points at an extracted archive elsewhere
//! loses only the link.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{root, Args};

/// Recursively add the byte sizes of the regular files under `path`, following no symlink.
pub fn bytes_under(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return meta.len();
    }
    if meta.is_file() {
        return meta.len();
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| bytes_under(&entry.path()))
        .sum()
}

/// A human size: `1.2 GiB`, `850 MiB`, `12 KiB`, `7 bytes`.
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The two trees this command owns, always directly under the repository root.
fn targets() -> [PathBuf; 2] {
    let root = root();
    [root.join("target"), root.join("tests").join("vectors")]
}

pub fn run(args: &Args) -> i32 {
    if let Err(why) = args.validate("clean", &["dry-run"], &[], 0) {
        eprintln!("clean: {why}");
        return 2;
    }

    let dry_run = args.flag("dry-run");
    let mut removed = 0u64;
    for path in targets() {
        // Between the plan and the removal nothing else may redirect it: `symlink_metadata` is the check, and the
        // removal below unlinks a link instead of descending into it.
        let Ok(meta) = fs::symlink_metadata(&path) else {
            println!("{}: absent, nothing to remove", path.display());
            continue;
        };
        let size = bytes_under(&path);
        let kind = if meta.file_type().is_symlink() {
            "symlink"
        } else {
            "directory"
        };
        println!(
            "{}: {kind}, {}",
            path.display(),
            if size == 0 {
                "empty".to_owned()
            } else {
                human(size)
            }
        );
        if dry_run {
            continue;
        }
        let result = if meta.file_type().is_symlink() || meta.is_file() {
            fs::remove_file(&path)
        } else {
            fs::remove_dir_all(&path)
        };
        match result {
            Ok(()) => removed += size,
            Err(e) => {
                eprintln!("clean: cannot remove {}: {e}", path.display());
                return 1;
            }
        }
    }
    if dry_run {
        println!("clean: dry run, nothing removed");
    } else {
        println!("clean: removed {}", human(removed));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_sizes_read_at_a_glance() {
        assert_eq!(human(0), "0 bytes");
        assert_eq!(human(1023), "1023 bytes");
        assert_eq!(human(1024), "1.0 KiB");
        assert_eq!(human(1024 * 1024), "1.0 MiB");
        assert_eq!(human(5 * 1024 * 1024 * 1024), "5.0 GiB");
    }

    /// The command owns exactly the repository's `target/` and `tests/vectors/`, whatever the working directory is.
    #[test]
    fn the_targets_are_the_repository_trees() {
        let [target, vectors] = targets();
        assert_eq!(target, crate::root().join("target"));
        assert_eq!(vectors, crate::root().join("tests").join("vectors"));
    }

    /// A symlink is counted and removed as a link, never followed into the tree it names.
    #[test]
    fn a_symlink_is_never_followed() {
        let dir = crate::scratch("clean-link");
        let outside = dir.join("outside");
        fs::create_dir_all(&outside).expect("outside dir");
        fs::write(outside.join("big"), vec![0u8; 4096]).expect("outside file");
        let link = dir.join("link");
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");
        assert_eq!(
            bytes_under(&link),
            fs::symlink_metadata(&link).unwrap().len()
        );
        fs::remove_file(&link).expect("unlink the link");
        assert!(outside.join("big").exists(), "the target survives");
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
