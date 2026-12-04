//! `dfo-forge build`: the `summary()` object with `--json`, `printBuild` otherwise (`src/cli.js:2306-2314`, the
//! card at `:739-821`), and the card helpers only it reads.

use dfo_core::analyze::{analyze, marginals, rank_affixes, rank_weapons};
use dfo_core::generated::data::RACE_NAMES;
use dfo_core::model_blow::synthetic_weapon;
use dfo_core::save::{character_label, live_stat, skill_value};
use dfo_core::spells::Spellbook;
use dfo_core::value::obj_table_get;

use crate::scenario::{character, scenario_of, target_of};
use crate::*;

/// `dfo-forge build` (`src/cli.js:2306-2314`): the `summary()` object with `--json`, `printBuild` otherwise.
pub(crate) fn build(values: &Values) -> Result<String, CliError> {
    // `standardSpells()` (`src/spells.js:82-93`): the launcher's `SPELLS.STD`, empty when absent.
    let book = saves::load_spellbook();
    let ch = character(values, &book)?;
    let target = target_of(
        &ch,
        values,
        &values.traits,
        values.nums.get("health").copied(),
    )?;
    let mut scenario = scenario_of(&ch, values, &values.traits, &target);
    // `scenarioOf` (`src/cli.js:559`): `weapon: values.theory ? undefined : weaponOverride(values)`. For the theory
    // character `--weapon` was already applied when the character was built, so only a save takes the override here.
    if !values.theory {
        if let Some((tpl, mat)) = values.weapon {
            scenario.set("weapon", synthetic_weapon(&Num(tpl), &Num(mat), values.rri));
        }
    }
    let r = analyze(&ch, &scenario, &book);
    if values.json {
        let summary = build_summary(&ch, &r, values, &scenario, &book);
        return Ok(format!("{}\n", json(&summary)));
    }
    // `printBuild(ch, r, values.theory && values.target === 'armoured' ? 'gate' : values.target, values)`: the preset
    // text stays as typed, even when `armoured` was analysed as the gate.
    let preset = if values.theory && values.target == "armoured" {
        "gate"
    } else {
        values.target.as_str()
    };
    Ok(format!("{}\n", print_build(&ch, &r, preset, values, &book)))
}

/// JS `summary()` (`src/cli.js:671-720`): the character, weapon, ruleset, target and result, then the caller's
/// `preset`, `marginals` and `topWeapons`. The JS `--json` branch asks for `top: n(values.top, 10)`, which resolves to
/// `--top`'s default 20 because `optsSpec` declares one; this uses the same default.
fn build_summary(
    ch: &Value,
    r: &dfo_core::analyze::Analysis,
    values: &Values,
    scenario: &Value,
    book: &Spellbook,
) -> Value {
    let card = r.to_value();
    let target = card.get("target");
    let hit = card.get("hit");
    let damage = card.get("damage");
    let cadence = card.get("cadence");
    let weapon = card.get("weapon");
    let live = |name: &str| Num(live_stat(ch, name));
    let race = match obj_table_get(RACE_NAMES, ch.get("raceId")) {
        Some(name) => Str(name.to_owned()),
        None => ch.get("race").clone(),
    };
    let career_name = ch.get("career").get("name");
    obj([
        (
            "character",
            obj([
                ("name", ch.get("name").clone()),
                ("level", ch.get("level").clone()),
                ("race", race),
                (
                    "career",
                    if career_name.truthy() {
                        career_name.clone()
                    } else {
                        Null
                    },
                ),
                ("path", ch.get("martialPath").clone()),
                ("online", ch.get("online").clone()),
                (
                    "stats",
                    obj([
                        ("strength", live("strength")),
                        ("agility", live("agility")),
                        ("speed", live("speed")),
                        ("luck", live("luck")),
                        ("endurance", live("endurance")),
                        ("willpower", live("willpower")),
                    ]),
                ),
                (
                    "skills",
                    obj([
                        (
                            "weapon",
                            Num(skill_value(
                                ch,
                                &match weapon.get("skillId") {
                                    Undefined | Null => Num(30.0),
                                    id => id.clone(),
                                },
                            )),
                        ),
                        ("critical", Num(skill_value(ch, &Num(34.0)))),
                        ("dodging", Num(skill_value(ch, &Num(20.0)))),
                    ]),
                ),
            ]),
        ),
        (
            "weapon",
            if weapon.truthy() {
                obj([
                    ("name", weapon.get("name").clone()),
                    ("templateIndex", weapon.get("templateIndex").clone()),
                    ("material", weapon.get("materialName").clone()),
                    ("skill", weapon.get("skill").clone()),
                    ("twoHanded", weapon.get("twoHanded").clone()),
                    ("condition", weapon.get("conditionPct").clone()),
                    ("min", weapon.get("min").clone()),
                    ("max", weapon.get("max").clone()),
                ])
            } else {
                Null
            },
        ),
        (
            "ruleset",
            obj([
                ("core", card.get("core").clone()),
                ("online", ch.get("online").clone()),
                ("mentor", Bool(false)),
                ("build", Str(values.game_build.clone())),
            ]),
        ),
        (
            "target",
            obj([
                ("preset", Str(values.target.clone())),
                ("isClass", target.get("isClass").clone()),
                ("level", target.get("level").clone()),
                ("group", target.get("group").clone()),
                (
                    "armor",
                    match target.get("armorValues").at(0) {
                        Undefined | Null => Num(0.0),
                        v => v.clone(),
                    },
                ),
                ("health", card.get("health").clone()),
                ("traits", card.get("traits").clone()),
            ]),
        ),
        (
            "result",
            obj([
                ("hit", hit.get("hit").clone()),
                ("critChance", hit.get("crit").get("chance").clone()),
                ("critMult", hit.get("crit").get("damageMult").clone()),
                ("backstab", card.get("backstab").clone()),
                ("dual", Bool(card.get("dual").truthy())),
                ("pair", Bool(card.get("pair").truthy())),
                (
                    "damage",
                    obj([
                        ("min", damage.get("min").clone()),
                        ("max", damage.get("max").clone()),
                        ("avg", damage.get("avg").clone()),
                        ("critMin", damage.get("critMin").clone()),
                        ("critMax", damage.get("critMax").clone()),
                        ("critAvg", damage.get("critAvg").clone()),
                    ]),
                ),
                ("perSwing", card.get("perSwing").clone()),
                ("aps", cadence.get("aps").clone()),
                ("swingSeconds", cadence.get("seconds").clone()),
                ("dps", card.get("dps").clone()),
                ("dpsMin", card.get("dpsMin").clone()),
                ("dpsMax", card.get("dpsMax").clone()),
                ("cappedDps", card.get("cappedDps").clone()),
                ("cappedDpsMin", card.get("cappedDpsMin").clone()),
                ("cappedDpsMax", card.get("cappedDpsMax").clone()),
                ("cap", card.get("cap").clone()),
                ("capLoss", card.get("capLoss").clone()),
                ("carriedPerSwing", card.get("carriedPerSwing").clone()),
                ("carriedDps", card.get("carriedDps").clone()),
                ("carriedCappedDps", card.get("carriedCappedDps").clone()),
                ("enchantDps", card.get("enchantDps").clone()),
                ("enchantDpsMin", card.get("enchantDpsMin").clone()),
                ("enchantDpsMax", card.get("enchantDpsMax").clone()),
                ("totalDps", card.get("totalDps").clone()),
                ("totalDpsMin", card.get("totalDpsMin").clone()),
                ("totalDpsMax", card.get("totalDpsMax").clone()),
                ("enchantPerSwing", card.get("enchantPerSwing").clone()),
                ("enchantProcs", card.get("enchantProcs").clone()),
                ("procsBeforeBreak", card.get("procsBeforeBreak").clone()),
                (
                    "procsBeforeBreakBasis",
                    card.get("procsBeforeBreakBasis").clone(),
                ),
                ("ward", card.get("ward").clone()),
                ("ttk", card.get("ttk").clone()),
                ("totalTtk", card.get("totalTtk").clone()),
                ("totalTtkCapOnly", card.get("totalTtkCapOnly").clone()),
                ("wrath", card.get("wrath").clone()),
                ("ceilingTotalDps", card.get("ceilingTotalDps").clone()),
                ("ceilingTotalDpsMin", card.get("ceilingTotalDpsMin").clone()),
                ("ceilingTotalDpsMax", card.get("ceilingTotalDpsMax").clone()),
                ("ceilingTotalTtk", card.get("ceilingTotalTtk").clone()),
                ("claimTotalTtk", card.get("claimTotalTtk").clone()),
                ("claimSustainedDps", card.get("claimSustainedDps").clone()),
                ("terms", damage.get("parts").clone()),
            ]),
        ),
        ("preset", Str(values.target.clone())),
        ("marginals", marginals(ch, r, scenario, book)),
        (
            "topWeapons",
            // The JS text says `n(values.top, 10)`, but `optsSpec` gives `--top` the default "20", so 20 is what an
            // unspecified flag resolves to; this fallback keeps the same rows.
            rank_weapons(
                ch,
                scenario,
                &obj([("top", Num(values.num("top", 20.0)))]),
                book,
            ),
        ),
    ])
}

/// `MARTIAL_PATHS[id]?.name ?? id` for a path id. Deliberately narrow: a JS prototype key such as `toString` would
/// resolve to an inherited function there, which this port does not reproduce (an inherited member is not a path
/// name), so any other id keeps its own text.
fn martial_path_name(id: Value) -> Value {
    let p = &dfo_core::generated::data::MARTIAL_PATHS;
    let name = match id.as_str() {
        Some("blademaster") => p.blademaster.name,
        Some("warblade") => p.warblade.name,
        Some("vanguard") => p.vanguard.name,
        Some("ranger") => p.ranger.name,
        Some("bladedancer") => p.bladedancer.name,
        Some("bloodletter") => p.bloodletter.name,
        Some("cutthroat") => p.cutthroat.name,
        Some("assassin") => p.assassin.name,
        Some("shadowdancer") => p.shadowdancer.name,
        Some("juggernaut") => p.juggernaut.name,
        Some("woodsman") => p.woodsman.name,
        Some("berserker") => p.berserker.name,
        Some("crusader") => p.crusader.name,
        Some("brawler") => p.brawler.name,
        Some("windrunner") => p.windrunner.name,
        _ => return id,
    };
    Str(name.to_owned())
}

/// `weaponLabel` (`src/cli.js:269`): `Material Name`, unless the name already carries the material.
fn weapon_label(w: &Value) -> String {
    if !w.truthy() {
        return "bare hands".to_owned();
    }
    let name = w.get("name").to_js_string();
    let material = w.get("materialName").to_js_string();
    if name.starts_with(&material) {
        name
    } else {
        format!("{material} {name}")
    }
}

/// `allowanceRows` (`src/cli.js:729-737`): the relay's verdict, one named row per metric.
pub(crate) fn allowance_rows(a: &Value) -> Vec<Vec<String>> {
    let law = a.get("law");
    let dry = a.get("dryAt");
    vec![
        vec![
            "Allowance-sustained DPS".to_owned(),
            fmt(a.get("sustainedDps")),
            format!(
                "the allowance's refill {}/s{}",
                fmt(law.get("rate")),
                if a.get("saturated").truthy() {
                    " - this build exceeds it, so it is the limit"
                } else {
                    " - this build is below it"
                }
            ),
        ],
        vec![
            "Opening burst".to_owned(),
            fmt(a.get("burst5Dps")),
            format!(
                "first 5 s: the {} bucket plus refill{}",
                fmt(law.get("depth")),
                // JS `a.dryAt != null`: a spent bucket at exactly 0 s is a real value (only null/undefined mean "never").
                // JS `a.dryAt != null`: a spent bucket at exactly 0 s is a real value (only null/undefined mean "never").
                if dry.is_nullish() {
                    "; never spent".to_owned()
                } else {
                    format!("; spent after {} s", fmt(dry))
                }
            ),
        ],
        vec![
            "Kill-average DPS".to_owned(),
            if a.get("averageDps").truthy() {
                fmt(a.get("averageDps"))
            } else {
                "-".to_owned()
            },
            format!(
                "{} HP share over the whole fight, shields included",
                fmt(a.get("share"))
            ),
        ],
        vec![
            "Allowance kept".to_owned(),
            pc(a.get("landedShare")),
            "of the claims that won a blow token, the part the relay accepted".to_owned(),
        ],
    ]
}

/// The what-if scenario `printBuild` hands `marginals` and `rankAffixes` (`src/cli.js:794-808`): the card's target
/// and traits, not the full `scenarioOf` record (no pair/dual/bowSpam/potency/pierce).
fn whatif_scenario(r: &dfo_core::analyze::Analysis, values: &Values) -> Value {
    let card = r.to_value();
    let health = card.get("health");
    obj([
        ("target", card.get("target").clone()),
        ("core", card.get("core").clone()),
        ("gameBuild", Str(values.game_build.clone())),
        ("traits", card.get("traits").clone()),
        (
            "health",
            if health.truthy() {
                health.clone()
            } else {
                Num(0.0)
            },
        ),
        ("swing", Str(values.swing.clone())),
        ("passiveOn", Bool(values.passive_on)),
        ("stacks", Num(values.num("stacks", 5.0))),
        ("rhythm", Bool(values.rhythm)),
        ("unaware", Bool(values.unaware)),
        ("firstBlow", Bool(values.first_blow)),
        ("healthShare", Num(values.num("health-share", 1.0))),
        (
            "backstabUptime",
            Num(if values.behind {
                1.0
            } else {
                values.num("backstab", 0.0)
            }),
        ),
        ("critDamage", Bool(values.crit_damage)),
        ("rri", Bool(values.rri)),
    ])
}

/// `printBuild` (`src/cli.js:739-821`).
fn print_build(
    ch: &Value,
    r: &dfo_core::analyze::Analysis,
    target_preset: &str,
    values: &Values,
    book: &Spellbook,
) -> String {
    let card = r.to_value();
    let w = card.get("weapon");
    let traits = card.get("traits");
    let mut out = String::new();
    out.push_str(&format!("{}\n", character_label(ch)));
    let path = ch.get("martialPath");
    out.push_str(&format!(
        "{}{}{}  |  {}{}{}\n",
        weapon_label(w),
        if card.get("dual").truthy() {
            " / dual"
        } else {
            ""
        },
        if card.get("pair").truthy() {
            " / pair"
        } else {
            ""
        },
        cell(card.get("core")),
        if ch.get("online").truthy() {
            " / online"
        } else {
            " / offline"
        },
        if path.truthy() {
            format!(" / {}", martial_path_name(path.clone()).to_js_string())
        } else {
            String::new()
        },
    ));
    let health = card.get("health");
    out.push_str(&format!(
        "target: {}{}, level {}{}{}\n",
        target_preset,
        if card.get("target").get("isClass").truthy() {
            " (class)"
        } else {
            ""
        },
        card.get("target").get("level").to_js_string(),
        if health.truthy() {
            format!(", {} HP", grouped(health))
        } else {
            String::new()
        },
        if traits.items().is_empty() {
            String::new()
        } else {
            format!(
                ", traits: {}",
                traits
                    .items()
                    .iter()
                    .map(|v| v.to_js_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
    ));
    out.push('\n');

    let has_allowance = card.get("target").get("allowance").truthy();
    let totals = &r.totals;
    let ttk_line = if let Some(t) = totals.total_ttk {
        format!("{} s", fmt(&Num(t)))
    } else if card.get("allowance").truthy() {
        "no kill".to_owned()
    } else if has_allowance {
        "no allowance run".to_owned()
    } else {
        "-".to_owned()
    };
    let ttk_label = if has_allowance {
        "Time to kill (allowance-sustained)"
    } else {
        "Time to kill (per-hit-capped ceiling)"
    };
    let ttk_note = if health.truthy() {
        format!(
            "{} HP{}{}",
            grouped(health),
            if card.get("ward").truthy() {
                format!(" + {} ward", card.get("ward").to_js_string())
            } else {
                String::new()
            },
            if has_allowance {
                format!(
                    "; ceiling: {}",
                    totals
                        .ceiling_total_ttk
                        .map_or("-".to_owned(), |t| format!("{} s", fmt(&Num(t))))
                )
            } else if card.get("enchantDps").to_number() > 0.0 {
                " (weapon + procs)".to_owned()
            } else {
                String::new()
            }
        )
    } else {
        "no boss health".to_owned()
    };
    let damage = card.get("damage");
    let hit = card.get("hit");
    let backstab = card.get("backstab");
    let cadence = card.get("cadence");
    let mut rows: Vec<Vec<String>> = vec![vec![
        "Hit chance".to_owned(),
        pc(hit.get("hit")),
        format!(
            "{} critical, x{}",
            pc(hit.get("crit").get("chance")),
            fmt2(hit.get("crit").get("damageMult"))
        ),
    ]];
    let has_backstab = backstab.get("chance").to_number() > 0.0;
    if has_backstab {
        rows.push(vec![
            "Backstab".to_owned(),
            format!("{} x3", pc(backstab.get("chance"))),
            if backstab.get("uptime").to_number() > 0.0 {
                format!(
                    "uptime {}; expected x{}",
                    pc(backstab.get("uptime")),
                    fmt2(backstab.get("expectedMult"))
                )
            } else {
                "available; use --behind".to_owned()
            },
        ]);
    }
    rows.push(vec![
        "Damage / hit".to_owned(),
        format!(
            "{}-{}",
            damage.get("min").to_js_string(),
            damage.get("max").to_js_string()
        ),
        format!(
            "avg {}; crit {}-{}",
            fmt(damage.get("avg")),
            damage.get("critMin").to_js_string(),
            damage.get("critMax").to_js_string()
        ),
    ]);
    if has_backstab {
        rows.push(vec![
            "Backstab hit".to_owned(),
            format!(
                "{}-{}",
                backstab.get("min").to_js_string(),
                backstab.get("max").to_js_string()
            ),
            format!(
                "crit {}-{}",
                backstab.get("critMin").to_js_string(),
                backstab.get("critMax").to_js_string()
            ),
        ]);
    }
    rows.push(vec![
        "Expected / swing".to_owned(),
        fmt(card.get("perSwing")),
        "hit chance and criticals included".to_owned(),
    ]);
    rows.push(vec![
        "Swing time".to_owned(),
        format!("{} s", fmt2(cadence.get("seconds"))),
        format!("{} swings/s", fmt2(cadence.get("aps"))),
    ]);
    let cap = card.get("cap");
    rows.push(vec![
        "Uncapped weapon DPS".to_owned(),
        fmt(card.get("dps")),
        if cap.truthy() {
            format!(
                "per-hit-capped {} ({} lost) - a ceiling{}",
                fmt(card.get("cappedDps")),
                pc(card.get("capLoss")),
                if has_allowance {
                    ", not what the boss accepts"
                } else {
                    ""
                }
            )
        } else {
            "no per-hit cap".to_owned()
        },
    ]);
    if card.get("enchantDps").to_number() > 0.0 {
        let before = card.get("procsBeforeBreak");
        rows.push(vec![
            "Enchant procs (ceiling component)".to_owned(),
            fmt(card.get("enchantDps")),
            format!(
                "{} per landed hit{}",
                fmt(card.get("enchantPerSwing")),
                if before.truthy() {
                    format!(
                        "; {}",
                        dfo_core::enchants::bill_capacity_note(before.to_number())
                    )
                } else {
                    String::new()
                }
            ),
        ]);
        rows.push(vec![
            "Total (per-hit-capped ceiling)".to_owned(),
            fmt(card.get("ceilingTotalDps")),
            "capped weapon + proc estimate before allowance".to_owned(),
        ]);
    }
    if let Some(a) = match card.get("allowance") {
        Null | Undefined => None,
        v => Some(v.clone()),
    } {
        rows.extend(allowance_rows(&a));
    }
    rows.push(vec![ttk_label.to_owned(), ttk_line, ttk_note]);
    out.push_str(&format!(
        "{}\n",
        table(&rows, &["Metric", "Value", "Notes"], &[false, false, false])
    ));

    // `ttkGap` is truthiness-guarded on both figures, so a 0 reads as "no gap".
    let claim_ttk = totals.claim_total_ttk;
    let ceiling_ttk = totals.ceiling_total_ttk;
    let gap = match (claim_ttk, ceiling_ttk) {
        (Some(claim), Some(ceiling)) if claim != 0.0 && ceiling != 0.0 => {
            Some((claim - ceiling).abs() / claim)
        }
        _ => None,
    };
    if card.get("allowance").truthy()
        && ceiling_ttk.is_some_and(|c| c != 0.0)
        && (claim_ttk.is_none() || gap.is_some_and(|g| g > 0.01))
    {
        let ceiling = ceiling_ttk.unwrap();
        let figures = match (claim_ttk, gap) {
            (None, _) => format!(
                "ceiling {} s; the allowance-sustained run never kills - the ceiling can promise a kill the allowance refuses",
                fmt(&Num(ceiling))
            ),
            (Some(claim), Some(_)) if claim > ceiling => format!(
                "ceiling {} s; allowance-sustained {} s - the ceiling can promise a kill the allowance refuses",
                fmt(&Num(ceiling)),
                fmt(&Num(claim))
            ),
            (Some(claim), Some(g)) => format!(
                "ceiling {} s; allowance-sustained {} s - ceiling and allowance-sustained differ by {}",
                fmt(&Num(ceiling)),
                fmt(&Num(claim)),
                pc(&Num(g))
            ),
            // Unreachable: the guard above needs a gap above 0.01 when the claim run exists.
            (Some(claim), None) => format!(
                "ceiling {} s; allowance-sustained {} s",
                fmt(&Num(ceiling)),
                fmt(&Num(claim))
            ),
        };
        out.push_str(&format!("\nCeiling vs allowance: {figures}.\n"));
    }
    if cap.truthy() {
        out.push_str(&format!(
            "\n{}: {} per hit{}.\n",
            if card.get("capSource").is_str("hit cap") {
                "Per-hit hit cap"
            } else {
                "Curbing cap"
            },
            cap.to_js_string(),
            if card.get("capSource").is_str("curbing") {
                format!(" (5% of {} HP)", grouped(health))
            } else {
                String::new()
            }
        ));
    }
    let target = card.get("target");
    if target.get("phaseShields").truthy() {
        out.push_str(&format!(
            "Phase shields: {} x {}s ({}s added to ceiling TTK).\n",
            target.get("phaseShields").to_js_string(),
            target.get("shieldSeconds").to_js_string(),
            card.get("shields").to_js_string()
        ));
    }
    if card.get("wrath").truthy() {
        out.push_str(&format!(
            "Wrathful: enrages at {}s.\n",
            card.get("wrathAt").to_js_string()
        ));
    }

    out.push_str("\nWhere the damage comes from\n");
    let p = damage.get("parts");
    let roll = p.get("roll");
    let signed = |v: &Value| {
        format!(
            "{}{}",
            if v.to_number() >= 0.0 { "+" } else { "" },
            v.to_js_string()
        )
    };
    // The JS spreads the `14631`-only add row after `mastery / gear` (`src/cli.js:791`), and its cells never exceed
    // the two headers, so this builder carries one row per term.
    let mut terms: Vec<Vec<String>> = vec![
        vec![
            "weapon roll".to_owned(),
            format!(
                "{}-{}",
                roll.at(0).to_js_string(),
                roll.at(1).to_js_string()
            ),
        ],
        vec![
            "material".to_owned(),
            format!(
                "{} ({})",
                signed(p.get("matMod")),
                if w.truthy() {
                    w.get("materialName").to_js_string()
                } else {
                    "-".to_owned()
                }
            ),
        ],
        vec![
            "strength".to_owned(),
            format!(
                "{}{}",
                signed(p.get("strMod")),
                if p.get("twoHanded").truthy() {
                    " (two-handed x2)"
                } else {
                    ""
                }
            ),
        ],
        vec!["proficiency".to_owned(), signed(p.get("prof"))],
        vec!["race".to_owned(), signed(p.get("racial"))],
        vec![
            // One wording for both builds: at 14512 the row is the mastery percent INCLUDING the gear channel, and at
            // 14631 it is the past-100 climb alone (the gear is its own flat-add row below).
            "Mastery".to_owned(),
            format!("{}%", fmt(p.get("mastery"))),
        ],
    ];
    if p.get("gearAdd").truthy() {
        // The JS row has a third cell though the table has two headers: `widths[2]` is undefined and `padEnd`
        // leaves it unpadded (`src/cli.js:396-400`), which [`table`] reproduces.
        terms.push(vec![
            "gear add (flat)".to_owned(),
            fmt(p.get("gearAdd").get("mean")),
            format!(
                "integer uniform {}..{} on the roll, enumerated per blow; the mean is the reported figure (0.1.14631 only)",
                p.get("gearAdd").get("lo").to_js_string(),
                p.get("gearAdd").get("hi").to_js_string()
            ),
        ]);
    }
    terms.extend([
        vec!["martial".to_owned(), format!("{}%", fmt(p.get("martial")))],
        vec!["slayer".to_owned(), format!("{}%", fmt(p.get("slayer")))],
        vec![
            "hit terms".to_owned(),
            format!(
                "base {}, armor {}, other {}",
                hit.get("terms").get("base").to_js_string(),
                hit.get("terms").get("armour").to_js_string(),
                hit.get("terms").get("other").to_js_string()
            ),
        ],
        vec![
            "speed".to_owned(),
            format!(
                "tick {}s, heft {}, handling {}, pace {}%",
                fmt2(cadence.get("tick")),
                fmt2(cadence.get("heft")),
                fmt2(cadence.get("handling")),
                fmt(cadence.get("pace"))
            ),
        ],
    ]);
    out.push_str(&format!(
        "{}\n",
        table(&terms, &["Term", "Value"], &[false, false])
    ));

    let marginal_ch = match values.weapon {
        Some((tpl, mat)) => {
            let mut c = dfo_core::analyze::json_clone(ch);
            c.set(
                "weapon",
                synthetic_weapon(&Num(tpl), &Num(mat), values.rri)
                    .get("item")
                    .clone(),
            );
            c
        }
        None => ch.clone(),
    };
    let whatif = whatif_scenario(r, values);
    let base = if cap.truthy() { "capped DPS" } else { "DPS" };
    let ms = marginals(&marginal_ch, r, &whatif, book);
    out.push_str(&format!("\nWhat matters ({base})\n"));
    out.push_str(&format!(
        "{}\n",
        table(
            &ms.items()
                .iter()
                .map(|m| {
                    let delta = m.get("delta").to_number();
                    vec![
                        m.get("label").to_js_string(),
                        format!(
                            "{}{}",
                            if delta >= 0.0 { "+" } else { "" },
                            fmt(m.get("delta"))
                        ),
                        format!(
                            "{}{}%",
                            if delta >= 0.0 { "+" } else { "" },
                            fmt(m.get("pct"))
                        ),
                    ]
                })
                .collect::<Vec<_>>(),
            &[
                "Change",
                if cap.truthy() { "Capped DPS" } else { "DPS" },
                "%"
            ],
            &[false, true, true],
        )
    ));
    let affixes = rank_affixes(&marginal_ch, r, &whatif, book);
    out.push_str(&format!("\nAffixes / enchants ({base})\n"));
    out.push_str(&format!(
        "{}\n",
        table(
            &affixes
                .items()
                .iter()
                .map(|m| {
                    let delta = m.get("delta").to_number();
                    vec![
                        m.get("label").to_js_string(),
                        format!(
                            "{}{}",
                            if delta >= 0.0 { "+" } else { "" },
                            fmt(m.get("delta"))
                        ),
                        format!(
                            "{}{}%",
                            if delta >= 0.0 { "+" } else { "" },
                            fmt(m.get("pct"))
                        ),
                    ]
                })
                .collect::<Vec<_>>(),
            &[
                "Change",
                if cap.truthy() { "Capped DPS" } else { "DPS" },
                "%"
            ],
            &[false, true, true],
        )
    ));
    let ranking = rank_weapons(ch, &whatif, &obj([("top", Num(8.0))]), book);
    out.push_str("\nTop melee weapons\n");
    out.push_str(&table(
        &ranking
            .items()
            .iter()
            .map(|x| {
                vec![
                    format!(
                        "{} {}",
                        x.get("materialName").to_js_string(),
                        x.get("name").to_js_string()
                    ),
                    if x.get("twoHanded").truthy() {
                        "2H".to_owned()
                    } else {
                        "1H".to_owned()
                    },
                    fmt(x.get("dps")),
                    fmt(x.get("cappedDps")),
                    fmt(x.get("perSwing")),
                    fmt2(x.get("aps")),
                ]
            })
            .collect::<Vec<_>>(),
        &["Weapon", "Hands", "DPS", "Capped", "Per swing", "APS"],
        &[false, false, true, true, true, true],
    ));
    out
}
