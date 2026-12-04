//! `dfo-forge objective`: one build on one named objective, text or `--json` (`src/cli.js:579-634`, with
//! `sampledOptions` at `:565-577` and `printObjective`).
//!
//! The sampled flags are always validated, even for a deterministic objective, because `printObjective` reads the
//! sampling defaults through `sampledOptions`. A failed guard is exit 2 only for the messages `isUsageFailure` names
//! ([`objective_error`]); everything else keeps the JS crash exit 1.

use dfo_core::model_blow::synthetic_weapon;
use dfo_core::objectives::{
    evaluate_objective, MIN_STOCHASTIC_TRIALS, OBJECTIVE_IDS, STOCHASTIC_OBJECTIVE_IDS,
};
use dfo_core::round::js_max;
use dfo_core::value::{string_to_number, Value, Value::*};

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// The CLI's `--trials` flag ceiling: the JS's own 1,000,000 (`src/cli.js:574`), so the usage message stays byte-identical
/// to the JS. The EFFECTIVE sampled-batch ceiling is lower and lives in the core (`simulate_fight::MAX_FIGHT_SEEDS`,
/// 100,000): every trial keeps a full row, so a million-trial batch is many GB. A `--trials` between the two is accepted
/// by the flag check and refused by the core with its own message (`docs/FORGE-API.md` section 9). This split keeps the
/// JS wording for the flag refusal that the CLI differentials pin.
const MAX_STOCHASTIC_TRIALS: f64 = 1_000_000.0;

pub(crate) fn safe_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x && x.abs() <= 9_007_199_254_740_991.0
}

/// `sampledOptions` (`src/cli.js:565-577`): always validated, even for a deterministic objective, because
/// `printObjective` reads the sampling defaults through it.
pub(crate) struct Sampling {
    pub(crate) trials: f64,
    pub(crate) seed: f64,
    pub(crate) max_seconds: f64,
    pub(crate) max_blows: f64,
}

pub(crate) fn sampled_options(values: &Values) -> Result<Sampling, CliError> {
    let trials = values.num("trials", MIN_STOCHASTIC_TRIALS as f64);
    if !safe_integer(trials) {
        return Err(usage("--trials must be an integer"));
    }
    if trials < MIN_STOCHASTIC_TRIALS as f64 {
        return Err(usage(format!(
            "--trials: at least {MIN_STOCHASTIC_TRIALS} trials are required"
        )));
    }
    if trials > MAX_STOCHASTIC_TRIALS {
        return Err(usage(format!(
            "--trials: at most {} trials are allowed",
            dfo_core::enchant_plan::grouped_number_of(MAX_STOCHASTIC_TRIALS)
        )));
    }
    let seed = match &values.seed {
        Some(raw) if raw.trim().is_empty() => {
            return Err(usage("--seed must be a safe integer"));
        }
        Some(raw) => string_to_number(raw.trim()),
        None => 0.0,
    };
    if !safe_integer(seed) {
        return Err(usage("--seed must be a safe integer"));
    }
    let max_seconds = match &values.max_seconds {
        Some(raw) => string_to_number(raw.trim()),
        None => 900.0,
    };
    if !max_seconds.is_finite() || max_seconds <= 0.0 {
        return Err(usage("--max-seconds must be positive"));
    }
    let max_blows = match &values.max_blows {
        Some(raw) => string_to_number(raw.trim()),
        None => 6000.0,
    };
    if !safe_integer(max_blows) || max_blows <= 0.0 {
        return Err(usage("--max-blows must be a positive integer"));
    }
    Ok(Sampling {
        trials,
        seed,
        max_seconds,
        max_blows,
    })
}

/// JS destructuring defaults (`= null`): an absent key prints `null`, not omitted as `undefined` would be.
fn nullish_to_null(v: &Value) -> Value {
    if v.is_nullish() {
        Null
    } else {
        v.clone()
    }
}

/// `isUsageFailure` (`src/usageError.js`): only the library guards it names are bad input (exit 2). Anything else - a
/// ranged build, a Pistolet pair, a fist schedule the sampler refuses - keeps its crash (exit 1 in the JavaScript CLI at `last-js`; the
/// Rust front end prints the message without V8's stack).
fn objective_error(message: String) -> CliError {
    const USAGE: [&str; 5] = [
        "the target is a relay body",
        "the target is not a relay body",
        "a positive target health is required",
        "the build cannot empty the pool",
        "the relay fight does not terminate",
    ];
    // The sampled batch's ceiling (`simulate_fight::MAX_FIGHT_SEEDS`) arrives as a `JsRangeError` PANIC, not a returned
    // `String`, so `main`'s hook answers it (exit 2 under `RANGE_IS_USAGE`); it never reaches here. The `RangeError`
    // class is treated as a usage failure at the hook, which is where `isUsageFailure` decides it for the JS.
    let usage_failure = message.starts_with("evaluateObjective(\"")
        && USAGE.iter().any(|tail| {
            message
                .split_once("\"): ")
                .is_some_and(|(_, rest)| rest.starts_with(tail))
        });
    CliError {
        message,
        code: if usage_failure { 2 } else { 1 },
    }
}

/// `dfo-forge objective` (`src/cli.js:579-634`): one build on one named objective, text or `--json`.
pub(crate) fn objective(values: &Values) -> Result<String, CliError> {
    let name = values.objective.as_deref().unwrap_or("snapshot");
    let known: Vec<&str> = OBJECTIVE_IDS
        .iter()
        .chain(STOCHASTIC_OBJECTIVE_IDS.iter())
        .copied()
        .collect();
    if !known.contains(&name) {
        return Err(usage(format!(
            "unknown objective: {name} (choose {})",
            known.join(", ")
        )));
    }
    let sampling = sampled_options(values)?;
    let seed = sampling.seed;
    let pool = values.nums.get("health").copied();
    if let Some(pool) = pool {
        if !pool.is_finite() || pool <= 0.0 {
            return Err(usage("a positive target pool is required (set --health)"));
        }
    }
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let traits = values.traits.clone();
    // `targetOf(ch, { ...values, health: undefined }, traits)`: the pool is applied after the body exists.
    let mut target = target_of(&ch, values, &traits, None)?;
    if let Some(pool) = pool {
        if target.get("isBoss").truthy() {
            target.set("health", Num(pool));
            target.set("maxHealth", Num(pool));
        }
    }
    if !traits.is_empty() {
        target.set(
            "bossTraits",
            Arr(traits.iter().map(|t| Str(t.clone())).collect()),
        );
    }
    let stochastic = STOCHASTIC_OBJECTIVE_IDS.contains(&name);
    // `simulateFight` supports a plain ordinary foe only: a boss/gate body or boss traits are refused up front.
    if stochastic
        && name != "stochastic-relay"
        && (target.get("isBoss").truthy()
            || !target.get("bossTraits").items().is_empty()
            || target.get("phaseShields").truthy())
    {
        return Err(usage(format!(
            "{name} needs a plain ordinary foe; supported targets: soft, tough, armoured, human (use stochastic-relay for gate or breach)"
        )));
    }
    let health = pool.unwrap_or_else(|| target.get("maxHealth").to_number());
    // JS `!(health > 0)`: NaN and both zeros refuse; an infinity is a positive pool.
    if health.is_nan() || health <= 0.0 {
        return Err(usage("a positive target pool is required (set --health)"));
    }
    let carry = !values.no_carry;
    // `objective === 'stochastic-relay' ? Math.max(1, Number(target.allowance?.players) || 1) : null`
    let relay_players = if name == "stochastic-relay" {
        let players = target.get("allowance").get("players").to_number();
        let players = if players.is_nan() || players == 0.0 {
            1.0
        } else {
            players
        };
        Some(js_max(1.0, players))
    } else {
        None
    };
    let mut scenario = scenario_of(&ch, values, &traits, &target);
    if !values.theory {
        if let Some((tpl, mat)) = values.weapon {
            scenario.set("weapon", synthetic_weapon(&Num(tpl), &Num(mat), values.rri));
        }
    }
    scenario.set("objective", Str(name.to_owned()));
    scenario.set("health", Num(health));
    scenario.set("trials", Num(sampling.trials));
    scenario.set("seed", Num(sampling.seed));
    scenario.set("maxSeconds", Num(sampling.max_seconds));
    scenario.set("maxBlows", Num(sampling.max_blows));
    scenario.set("carry", Bool(carry));
    let row = evaluate_objective(&ch, &scenario, &book).map_err(objective_error)?;

    let metric = match row.get("metric").as_str() {
        Some(metric) => metric.to_owned(),
        None if name == "snapshot" => "snapshot-dps".to_owned(),
        None if name == "relay-ceiling" => "ceiling-dps".to_owned(),
        None => "kill-rate".to_owned(),
    };
    let damage_mode = match row.get("damageMode").as_str() {
        Some(mode) => mode.to_owned(),
        None => {
            if target.get("allowance").truthy() && name != "snapshot" && name != "fight" {
                "relay".to_owned()
            } else {
                "uncapped".to_owned()
            }
        }
    };
    let trial_count = nullish_to_null(row.get("n"));
    let horizon = nullish_to_null(row.get("horizonSeconds"));
    let kill_probability = nullish_to_null(row.get("killProbability"));
    let ci = nullish_to_null(row.get("ci"));
    let assumptions = row.get("assumptions").clone();
    let detail = row.get("detail").clone();
    let value = row.get("value").clone();

    if values.json {
        let detail = if values.samples {
            detail
        } else {
            match &detail {
                Obj(entries) => Obj(entries
                    .iter()
                    .filter(|(k, _)| k.as_str() != "samples" && k.as_str() != "seeds")
                    .cloned()
                    .collect()),
                other => other.clone(),
            }
        };
        let out = obj([
            ("objective", Str(name.to_owned())),
            ("metric", Str(metric)),
            ("unit", row.get("unit").clone()),
            ("value", value),
            ("n", trial_count),
            ("horizonSeconds", horizon),
            ("damageMode", Str(damage_mode)),
            ("carry", Bool(carry)),
            ("seed", Num(seed)),
            ("killProbability", kill_probability),
            ("ci", ci),
            ("assumptions", assumptions),
            ("detail", detail),
        ]);
        return Ok(format!("{}\n", json(&out)));
    }

    let pct = |v: &Value| format!("{}%", fmt2(&Num(v.to_number() * 100.0)));
    let kill_line = if kill_probability.truthy() {
        format!(
            "{} [{}, {}]",
            pct(kill_probability.get("p")),
            pct(kill_probability.get("lo")),
            pct(kill_probability.get("hi"))
        )
    } else {
        "n/a".to_owned()
    };
    let ttk = detail.get("ttk");
    let kills = if detail.get("kills").is_nullish() {
        "n/a".to_owned()
    } else {
        detail.get("kills").to_js_string()
    };
    let ttk_line = if ttk.get("mean").is_nullish() {
        "n/a".to_owned()
    } else {
        let mean = ttk.get("mean").to_number();
        let ci95 = ttk.get("ci95").to_number();
        format!(
            "{} s [{}, {}] from {kills} kills",
            fmt2(&Num(mean)),
            fmt2(&Num(mean - ci95)),
            fmt2(&Num(mean + ci95))
        )
    };
    let censored = if detail.get("censored").is_nullish() {
        "n/a".to_owned()
    } else {
        detail.get("censored").to_js_string()
    };
    let n_line = if trial_count.is_nullish() {
        "n/a".to_owned()
    } else {
        trial_count.to_js_string()
    };
    let horizon_line = if horizon.is_nullish() {
        "n/a".to_owned()
    } else {
        format!("{} s", horizon.to_js_string())
    };
    let pool_label = match relay_players {
        None => format!("Total pool: {}", Num(health).to_js_string()),
        Some(players) => format!(
            "Pool per player (simulated share): {} (total {} / {} players)",
            fmt2(&Num(health / players)),
            Num(health).to_js_string(),
            Num(players).to_js_string()
        ),
    };
    let mut out = String::new();
    out.push_str(&format!(
        "Objective: {name} | Metric: {metric} | Value: {} {}\n",
        fmt2(&value),
        row.get("unit").to_js_string()
    ));
    out.push_str(&format!(
        "n: {n_line} | Kills: {kills} | Censored: {censored}\n"
    ));
    out.push_str(&format!("Kill probability (Wilson 95%): {kill_line}\n"));
    out.push_str(&format!("Mean TTK (95% CI, kills only): {ttk_line}\n"));
    out.push_str(&format!(
        "Horizon: {horizon_line} | Damage mode: {damage_mode} | Carry: {} | Seed: {}\n",
        if stochastic {
            if carry {
                "on"
            } else {
                "off"
            }
        } else {
            "n/a"
        },
        Num(seed).to_js_string()
    ));
    out.push_str(&format!(
        "Target assumptions: {} | {pool_label}\n",
        json_compact(assumptions.get("target"))
    ));
    out.push_str(&format!(
        "Basis: {}\n",
        assumptions.get("basis").to_js_string()
    ));
    Ok(out)
}
