//! `cargo xtask <command>`: the DFO Forge gates and tooling, in Rust.
//!
//! ```
//! cargo xtask gate [--quick]           fmt, clippy, generated lock, frozen sample/oracle, snapshots, tests, coverage
//! cargo xtask docs                     the docs tier: dist citations, the documentation tests, the Markdown links
//! cargo xtask test <suite> [filter]    the dev loop: build and run one tests/<suite>.rs (the gate's replay env, no gate)
//! cargo xtask bless [--only a,b] [--moved a,b::test --reason ID]   re-record the CLI snapshots from the Rust binary
//! cargo xtask snapshots [verify|record|check] [--only a,b] [--moved a,b::test --reason ID]
//! cargo xtask data [--check|--lock --reason ID]   the generated table manifest (sha256 per file, provenance)
//! cargo xtask dist                     the dist pin records (chunk, sha256, version) and the citations that use them
//! cargo xtask frozen [--check|--update --reason ID] [--oracle] [--allow-fewer] [--lock]
//! cargo xtask mutate <file> --tests a,b [--count N] [--seed S] [--lines a-b,c] [--jobs J] [--timeout S] [--max-mem SIZE]
//! cargo xtask clean [--dry-run]      remove target/ and tests/vectors/ after printing their sizes (manual only, no gate)
//! cargo xtask --help
//! ```
//!
//! Every child process is spawned without a shell. Nothing here runs `node`: the tests replay the committed answers, and
//! the replay PATH holds only `sh` and `head`, so a stray spawn fails instead of passing.
//!
//! Every command validates its own command line (`Args::validate`) and refuses an option it does not implement, so a
//! removed option such as `--live` fails loudly instead of changing nothing.

use xtask::{clean, dist, docs, gate, manifests, mutate, snapshots, Args};

const HELP: &str = "usage: cargo xtask <gate|docs|test|bless|snapshots|data|dist|frozen|mutate|clean> [options]   (see xtask/src/main.rs)";

/// The `data` command: a lock is written by hand or from a generator run, and provenance says which.
const DATA_FLAGS: [&str; 3] = ["check", "lock", "hand-edited"];
const DATA_OPTS: [&str; 1] = ["reason"];
const FROZEN_FLAGS: [&str; 5] = ["check", "update", "oracle", "allow-fewer", "lock"];
const FROZEN_OPTS: [&str; 1] = ["reason"];

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // The memory-cap probe: this process is the one the kernel capped, so it prints its own limits and exits.
    if argv.first().map(String::as_str) == Some("--print-limits") {
        println!("{}", xtask::cap::Limits::of_this_process().to_json());
        return;
    }
    let Some(command) = argv.first().cloned() else {
        eprintln!("{HELP}");
        std::process::exit(2);
    };
    if command == "--help" || command == "-h" {
        println!("{HELP}");
        return;
    }
    let args = Args::new(&argv[1..]);
    let code = match command.as_str() {
        "gate" => gate::run_gate(&args),
        // `docs`: the tier a documentation-only change runs. Four cheap checks, never the whole suite.
        "docs" => docs::run(&args),
        // `test`: the dev loop, one suite with the gate's replay environment and none of its whole-tree steps.
        "test" => gate::run_test_loop(&args),
        // `bless`: re-record the CLI snapshots. Never a gate step, never a normal test: it writes.
        "bless" => snapshots::record(&args, false),
        "snapshots" => snapshots_command(&args),
        "data" => data_command(&args),
        "dist" => {
            if let Err(why) = args.validate("dist", &[], &[], 0) {
                eprintln!("dist: {why}");
                2
            } else {
                report(dist::check())
            }
        }
        "frozen" => frozen_command(&args),
        "mutate" => mutate::run(&args),
        "clean" => clean::run(&args),
        other => {
            eprintln!("unknown command \"{other}\"\n{HELP}");
            2
        }
    };
    std::process::exit(code);
}

fn report(result: Result<String, String>) -> i32 {
    match result {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    }
}

fn snapshots_command(args: &Args) -> i32 {
    // The subcommand is the first bare word; `verify`/`check`/`record` are all this command has.
    match args.positional().as_deref() {
        Some("record" | "bless") => snapshots::record(args, false),
        Some("check") => snapshots::check(args),
        Some("verify") | None => {
            // `verify` itself is the positional; validate confirms at most that one word.
            if let Err(why) = args.validate("snapshots verify", &[], &[], 1) {
                eprintln!("snapshots: {why}");
                return 2;
            }
            match snapshots::verify() {
                Ok(text) => {
                    println!("snapshots: {text}");
                    0
                }
                Err(why) => {
                    eprintln!("snapshots: {why}");
                    1
                }
            }
        }
        Some(other) => {
            eprintln!(
                "unknown snapshots command \"{other}\"\nusage: cargo xtask snapshots <verify|record|check>"
            );
            2
        }
    }
}

fn data_command(args: &Args) -> i32 {
    if let Err(why) = args.validate("data", &DATA_FLAGS, &DATA_OPTS, 0) {
        eprintln!("data: {why}");
        return 2;
    }
    if args.flag("lock") {
        // A lock records the revision only when it was generated FROM that revision. A hand edit says so.
        let reason = args.opt("reason");
        let provenance = if args.flag("hand-edited") {
            match reason {
                Some(reason) if !reason.starts_with("--") => {
                    format!("hand-edited: {reason}")
                }
                _ => {
                    eprintln!("data: --hand-edited needs --reason <why the generated tables were edited by hand>");
                    return 2;
                }
            }
        } else {
            match reason {
                Some(reason) if !reason.starts_with("--") => format!("regenerated: {reason}"),
                Some(_) => {
                    eprintln!("data: --reason needs a value");
                    return 2;
                }
                None => match git_revision() {
                    Some(rev) => format!("source revision {rev}"),
                    None => {
                        eprintln!("data: --lock outside a checkout and without --hand-edited/--reason is ambiguous");
                        return 2;
                    }
                },
            }
        };
        report(manifests::write_generated(&provenance))
    } else {
        report(manifests::check_generated())
    }
}

fn frozen_command(args: &Args) -> i32 {
    if let Err(why) = args.validate("frozen", &FROZEN_FLAGS, &FROZEN_OPTS, 0) {
        eprintln!("frozen: {why}");
        return 2;
    }
    let oracle = args.flag("oracle");
    let update = args.flag("update") || args.flag("write");
    let dir = if oracle {
        manifests::frozen_dir().join("oracle")
    } else {
        manifests::frozen_dir()
    };
    if args.flag("lock") {
        if oracle {
            eprintln!("frozen: --lock is for the sample's kind/branch record, not oracle/");
            return 2;
        }
        return report(manifests::write_kind_branch(&dir));
    }
    if update {
        // An update declares why, and a case-count drop needs a second explicit flag.
        let reason = match args.opt("reason") {
            Some(reason) if !reason.starts_with("--") => reason,
            _ => {
                eprintln!("frozen: --update needs --reason <changelog id> (the manifest is a committed record)");
                return 2;
            }
        };
        let allow_fewer = args.flag("allow-fewer");
        return report(if oracle {
            manifests::update_oracle(&dir, &reason, allow_fewer)
        } else {
            manifests::update_sample(&dir, true, &reason, allow_fewer)
        });
    }
    report(if oracle {
        manifests::verify_oracle(&dir)
    } else {
        manifests::verify_sample(&dir)
    })
}

/// `git rev-parse HEAD`, when this is a checkout.
fn git_revision() -> Option<String> {
    std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(xtask::root())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|rev| !rev.is_empty())
}
