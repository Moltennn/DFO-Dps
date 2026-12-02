//! A hard memory cap for child programs, ported from `tools/mem-cap.mjs`.
//!
//! Why: a mutant can make a test binary allocate without bound. When RAM runs out the kernel's OOM killer picks a
//! victim across the whole session (a 22 GB test binary once took the desktop down). A cap holds the runaway inside a
//! box of its own, with the parent and everything else outside it.
//!
//! Mechanisms, chosen by [`probe_mechanism`] from what the child really sees, never by assumption:
//! - `systemd`: a transient cgroup v2 scope (`MemoryMax`, `MemorySwapMax=0`, `OOMPolicy=continue`), the preferred
//!   mechanism: the kernel kills only inside the scope;
//! - `prlimit`: `RLIMIT_DATA`, an allocation past the cap fails inside the process (no cgroup, so the cap only holds
//!   while the workers together fit in RAM, which [`plan_memory`] enforces);
//! - none: both failed. The mutation tool refuses to run.

/// 2^20.
pub const MIB: u64 = 1 << 20;
/// 2^30.
pub const GIB: u64 = 1 << 30;
/// The smallest default cap per worker: below it a `rustc` build of `dfo-core` is the wrong size, so the default
/// worker count drops instead.
pub const MIN_CAP: u64 = GIB;

/// `2G`, `512M`, `1.5GiB`, `300` (a bare number is MiB).
pub fn parse_size(text: &str) -> Result<u64, String> {
    let text = text.trim();
    let digits_end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits_end);
    let unit = unit.trim();
    let value: f64 = number
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)
        .ok_or_else(|| {
            format!("--max-mem: want a size such as 2G, 512M or 300 (MiB), got {text:?}")
        })?;
    let unit = unit.to_ascii_uppercase();
    let factor = match unit.as_str() {
        "" | "M" | "MB" | "MIB" => MIB,
        "K" | "KB" | "KIB" => 1024,
        "G" | "GB" | "GIB" => GIB,
        _ => {
            return Err(format!(
                "--max-mem: want a size such as 2G, 512M or 300 (MiB), got {text:?}"
            ))
        }
    };
    Ok((value * factor as f64) as u64)
}

/// `1234 MiB`.
pub fn fmt_mib(bytes: u64) -> String {
    format!("{} MiB", bytes / MIB)
}

fn floor_mib(bytes: u64) -> u64 {
    bytes / MIB * MIB
}

/// A [`plan_memory`] result: half of RAM, the per-worker cap and the worker count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub budget: u64,
    pub cap: Option<u64>,
    pub jobs: usize,
}

/// How many workers run at once and how much each may use, so the workers together stay within half of RAM.
///
/// The default reduces the worker count until each share is at least [`MIN_CAP`]. An explicit `jobs` or `max_mem` is
/// never silently changed: a pair that does not fit the budget is refused. There is no uncapped plan: a caller that
/// cannot cap refuses to run (see `mutate`).
pub fn plan_memory(
    total_bytes: u64,
    cores: usize,
    jobs_opt: Option<usize>,
    max_mem_opt: Option<u64>,
) -> Result<Plan, String> {
    let budget = total_bytes / 2;
    let default_jobs = (cores / 2).clamp(1, 8);
    if jobs_opt == Some(0) {
        return Err("--jobs: want a positive integer, got 0".to_owned());
    }
    if let Some(cap) = max_mem_opt {
        if let Some(jobs) = jobs_opt {
            if cap.saturating_mul(jobs as u64) > budget {
                return Err(format!(
                    "--jobs {jobs} x --max-mem {} = {} exceeds half of RAM ({}); lower one of them",
                    fmt_mib(cap),
                    fmt_mib(cap * jobs as u64),
                    fmt_mib(budget)
                ));
            }
        }
        let fit = (budget / cap).max(1) as usize;
        return Ok(Plan {
            budget,
            cap: Some(cap),
            jobs: jobs_opt.unwrap_or(default_jobs.min(fit)),
        });
    }
    if let Some(jobs) = jobs_opt {
        let cap = floor_mib(budget / jobs as u64);
        if cap < MIN_CAP {
            return Err(format!(
                "--jobs {jobs}: each worker would get {} of the {} budget (under {}); lower --jobs or pass --max-mem",
                fmt_mib(cap),
                fmt_mib(budget),
                fmt_mib(MIN_CAP)
            ));
        }
        return Ok(Plan {
            budget,
            cap: Some(cap),
            jobs,
        });
    }
    let mut jobs = default_jobs;
    while jobs > 1 && floor_mib(budget / jobs as u64) < MIN_CAP {
        jobs -= 1;
    }
    Ok(Plan {
        budget,
        cap: Some(floor_mib(budget / jobs as u64)),
        jobs,
    })
}

/// The cap mechanisms, in preference order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mech {
    Systemd,
    Prlimit,
    None,
}

/// The program and arguments that run `cmd args` under the mechanism; `none` (or no cap) runs them unchanged.
pub fn wrap(mech: Mech, cap: Option<u64>, cmd: &str, args: &[String]) -> (String, Vec<String>) {
    match (mech, cap) {
        (Mech::Systemd, Some(cap)) => {
            let mut all: Vec<String> = [
                "--user",
                "--scope",
                "--quiet",
                "--expand-environment=no",
                "-p",
                &format!("MemoryMax={cap}"),
                "-p",
                "MemorySwapMax=0",
                "-p",
                "OOMPolicy=continue",
                cmd,
            ]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
            all.extend_from_slice(args);
            ("systemd-run".to_owned(), all)
        }
        (Mech::Prlimit, Some(cap)) => {
            let mut all = vec![format!("--data={cap}"), cmd.to_owned()];
            all.extend_from_slice(args);
            ("prlimit".to_owned(), all)
        }
        _ => (cmd.to_owned(), args.to_vec()),
    }
}

/// The limits the kernel holds for this very process, as `--print-limits` prints them (the cap probe's read-back).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Limits {
    pub memory_max: Option<String>,
    pub swap_max: Option<String>,
    pub data_soft: Option<String>,
}

impl Limits {
    /// Read `/proc/self/limits` and this process's own cgroup.
    pub fn of_this_process() -> Limits {
        let cgroup = std::fs::read_to_string("/proc/self/cgroup")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|l| l.strip_prefix("0::").map(str::to_owned))
            });
        let read = |file: &str| -> Option<String> {
            let dir = cgroup.as_deref()?;
            std::fs::read_to_string(format!("/sys/fs/cgroup{dir}/{file}"))
                .ok()
                .map(|v| v.trim().to_owned())
        };
        let data_soft = std::fs::read_to_string("/proc/self/limits")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|l| l.starts_with("Max data size"))
                    .and_then(|l| l.split_whitespace().nth(3).map(str::to_owned))
            });
        Limits {
            memory_max: read("memory.max"),
            swap_max: read("memory.swap.max"),
            data_soft,
        }
    }

    /// The one-line JSON the probe parses back.
    pub fn to_json(&self) -> String {
        let opt = |v: &Option<String>| match v {
            Some(s) => serde_json::Value::String(s.clone()),
            None => serde_json::Value::Null,
        };
        serde_json::json!({
            "memoryMax": opt(&self.memory_max),
            "swapMax": opt(&self.swap_max),
            "dataSoft": opt(&self.data_soft),
        })
        .to_string()
    }

    /// Parse [`Limits::to_json`].
    pub fn from_json(text: &str) -> Option<Limits> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let field = |name: &str| value.get(name).and_then(|v| v.as_str()).map(str::to_owned);
        Some(Limits {
            memory_max: field("memoryMax"),
            swap_max: field("swapMax"),
            data_soft: field("dataSoft"),
        })
    }
}

/// Runs the wrapper with `--print-limits` and reads the cap back. A wrapper that exits 0 without a cap (systemd can
/// warn and carry on when a controller is not delegated) does not count.
fn ask(mech: Mech, cap: u64) -> Option<Limits> {
    let exe = std::env::current_exe().ok()?;
    let (cmd, args) = wrap(
        mech,
        Some(cap),
        &exe.to_string_lossy(),
        &["--print-limits".to_owned()],
    );
    let out = std::process::Command::new(cmd).args(&args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Limits::from_json(text.lines().last()?)
}

/// Picks the first mechanism whose wrapper really applies the cap.
pub fn probe_mechanism(cap: u64) -> Mech {
    if let Some(limits) = ask(Mech::Systemd, cap) {
        let max = limits
            .memory_max
            .as_deref()
            .and_then(|v| v.parse::<u64>().ok());
        // `memory.max` may be rounded up to the page size; within 4 KiB and no swap is a real match.
        if let Some(max) = max {
            if max <= cap && cap - max < 4096 && limits.swap_max.as_deref() == Some("0") {
                return Mech::Systemd;
            }
        }
    }
    if let Some(limits) = ask(Mech::Prlimit, cap) {
        if limits.data_soft.as_deref() == Some(cap.to_string().as_str()) {
            return Mech::Prlimit;
        }
    }
    Mech::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_size_reads_g_m_k_and_bare_mib() {
        assert_eq!(parse_size("2G").unwrap(), 2 * GIB);
        assert_eq!(parse_size("512M").unwrap(), 512 * MIB);
        assert_eq!(parse_size("1.5GiB").unwrap(), GIB + GIB / 2);
        assert_eq!(parse_size("300").unwrap(), 300 * MIB);
        assert_eq!(parse_size("64K").unwrap(), 64 * 1024);
        assert!(parse_size("lots").is_err());
        assert!(parse_size("2 X").is_err());
        assert!(parse_size("0").is_err());
    }

    #[test]
    fn default_split_is_eight_workers_of_two_gib_on_32_gib() {
        let plan = plan_memory(32 * GIB, 16, None, None).unwrap();
        assert_eq!(plan.budget, 16 * GIB);
        assert_eq!(plan.jobs, 8);
        assert_eq!(plan.cap, Some(2 * GIB));
        assert!(plan.jobs as u64 * plan.cap.unwrap() <= plan.budget);
    }

    #[test]
    fn default_drops_workers_until_each_share_is_min_cap() {
        let plan = plan_memory(8 * GIB, 16, None, None).unwrap();
        assert_eq!(plan.jobs, 4);
        assert_eq!(plan.cap, Some(MIN_CAP));
    }

    #[test]
    fn workers_times_cap_never_exceeds_half_of_ram() {
        for gib in [2u64, 4, 8, 16, 32, 64, 128] {
            for cores in [1usize, 2, 4, 8, 16, 32] {
                let plan = plan_memory(gib * GIB, cores, None, None).unwrap();
                assert!(plan.jobs >= 1, "{gib} GiB / {cores} cores");
                assert!(
                    plan.jobs as u64 * plan.cap.unwrap() <= plan.budget,
                    "{gib} GiB / {cores} cores"
                );
                if plan.jobs > 1 {
                    assert!(plan.cap.unwrap() >= MIN_CAP, "{gib} GiB / {cores} cores");
                }
            }
        }
    }

    #[test]
    fn explicit_max_mem_sets_the_cap_and_fits_the_workers() {
        let plan = plan_memory(32 * GIB, 16, None, Some(4 * GIB)).unwrap();
        assert_eq!(plan.cap, Some(4 * GIB));
        assert_eq!(plan.jobs, 4);
    }

    #[test]
    fn a_budget_breaking_jobs_and_max_mem_are_refused_not_changed() {
        let err = plan_memory(32 * GIB, 16, Some(8), Some(4 * GIB)).unwrap_err();
        assert!(err.contains("exceeds half of RAM"), "{err}");
    }

    #[test]
    fn an_explicit_jobs_under_min_cap_is_refused_unless_max_mem_is_given() {
        let err = plan_memory(8 * GIB, 16, Some(8), None).unwrap_err();
        assert!(err.contains("lower --jobs"), "{err}");
        let plan = plan_memory(8 * GIB, 16, Some(2), None).unwrap();
        assert_eq!(plan.cap, Some(2 * GIB));
    }

    #[test]
    fn there_is_no_uncapped_plan() {
        // The JavaScript tool's `--no-mem-cap` is deliberately not ported: the mutation tool refuses to run uncapped.
        assert!(plan_memory(2 * GIB, 16, None, None).unwrap().cap.unwrap() >= MIN_CAP);
    }

    #[test]
    fn wrap_sets_the_scope_limits_and_passes_the_command_through() {
        let (cmd, args) = wrap(
            Mech::Systemd,
            Some(2 * GIB),
            "cargo",
            &["test".to_owned(), "-q".to_owned()],
        );
        assert_eq!(cmd, "systemd-run");
        assert!(args.iter().any(|a| a == &format!("MemoryMax={}", 2 * GIB)));
        assert!(args.iter().any(|a| a == "MemorySwapMax=0"));
        assert!(args.iter().any(|a| a == "--expand-environment=no"));
        assert!(args.iter().any(|a| a == "OOMPolicy=continue"));
        assert!(!args.iter().any(|a| a.starts_with("OOMScoreAdjust")));
        assert_eq!(&args[args.len() - 3..], ["cargo", "test", "-q"]);
    }

    #[test]
    fn wrap_prlimit_is_rlimit_data_and_none_is_a_no_op() {
        let (cmd, args) = wrap(
            Mech::Prlimit,
            Some(300 * MIB),
            "cargo",
            &["test".to_owned()],
        );
        assert_eq!(cmd, "prlimit");
        assert_eq!(
            args,
            [
                format!("--data={}", 300 * MIB),
                "cargo".to_owned(),
                "test".to_owned()
            ]
        );
        let (cmd, args) = wrap(Mech::None, None, "cargo", &["test".to_owned()]);
        assert_eq!((cmd.as_str(), args.len()), ("cargo", 1));
    }

    #[test]
    fn the_limit_record_round_trips_through_json() {
        let limits = Limits {
            memory_max: Some("4096".to_owned()),
            swap_max: Some("0".to_owned()),
            data_soft: None,
        };
        assert_eq!(Limits::from_json(&limits.to_json()), Some(limits));
    }
}
