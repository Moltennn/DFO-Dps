//! `dfo-forge enchant-plan` / `dfo-forge gear-plan`: the per-piece enchant priority plan, one weapon (text, `--json`
//! or its page), or both modes' matrices with `--all` (text, `--json` or the plans page) (`src/cli.js:1084-1217`).
//!
//! The plan is `dfo_core::enchant_plan::plan_enchants`/`plan_matrix`; this function owns the branch's flag resolution,
//! the mode select, the create-only page write and the two `... page written:` lines.
//!
//! `--shield` and `--group` were already validated by [`crate::Values::new`]; `--group` is refused here with the JS
//! `console.error` line and exit 2, because the JS checks it inside the branch.

use dfo_core::analyze::{gate_target, reference_foe};
use dfo_core::generated::theory::THEORY_LEVEL;
use dfo_core::maxprofile::Profiles;
use dfo_core::value::Value::*;

use crate::*;

pub(crate) fn enchant_plan_command(
    values: &Values,
    out_flag: Option<&str>,
) -> Result<String, CliError> {
    const GROUPS: [&str; 4] = ["undead", "daedra", "humanoid", "animal"];
    if !GROUPS.contains(&values.group.as_str()) {
        return Err(usage(format!("unknown Potent Vs group: {}", values.group)));
    }
    let weapon = values.weapon.map_or(123.0, |(tpl, _)| tpl);
    let repairs = 0.0f64.max(values.num("repairs", 1.0).trunc());
    let regen = 0.0f64.max(values.num("regen", 0.0).trunc());
    let book = saves::load_spellbook();
    // `gateTarget(THEORY_LEVEL)` and `referenceFoe(THEORY_LEVEL, 'tough')`: the branch's own two targets.
    let gate = gate_target(&Num(THEORY_LEVEL), &Obj(vec![]));
    let uncapped_target = reference_foe(&Num(THEORY_LEVEL), &Str("tough".to_owned()));
    let all_modes: [(&'static str, &'static str, bool, Value); 2] = [
        ("uncapped", "Uncapped theory", true, uncapped_target),
        ("cap", "Cap-aware", false, gate),
    ];
    let selected: Vec<(&'static str, &'static str, bool, Value)> = if values.uncapped {
        vec![all_modes[0].clone()]
    } else if values.cap_aware {
        vec![all_modes[1].clone()]
    } else if values.all {
        all_modes.to_vec()
    } else {
        vec![all_modes[1].clone()]
    };
    if values.all {
        let mut profiles = Profiles::new(&book);
        let modes: Vec<enchant_plan::AllMode> = selected
            .iter()
            .map(|(key, label, force_skills, target)| enchant_plan::AllMode {
                key,
                label,
                matrix: dfo_core::enchant_plan::plan_matrix_with(
                    &obj([
                        ("soulGem", Bool(values.soul_gem)),
                        ("repairs", Num(repairs)),
                        ("regen", Num(regen)),
                        ("group", Str(values.group.clone())),
                        ("forceSkills", Bool(*force_skills)),
                        ("target", target.clone()),
                        ("gameBuild", Str(values.game_build.clone())),
                    ]),
                    &mut profiles,
                )
                .expect("planMatrix"),
            })
            .collect();
        let out_path = probe::normalized(match out_flag {
            None | Some("dfo-dps-report.html") => "enchant-plans.html",
            Some(name) => name,
        });
        probe::write_page(&out_path, &enchant_plan::all_page(&modes, values.soul_gem))?;
        if values.json {
            return Ok(format!("{}\n", json(&enchant_plan::all_document(&modes))));
        }
        let mut printed = enchant_plan::all_text(&modes, values.soul_gem);
        printed.push_str(&format!(
            "enchant plans page written: {}\n",
            out_path.display()
        ));
        return Ok(printed);
    }
    let (_, _, force_skills, target) = &selected[0];
    let plan = dfo_core::enchant_plan::plan_enchants(
        &obj([
            ("weapon", Num(weapon)),
            ("shield", Str(values.shield.clone())),
            ("soulGem", Bool(values.soul_gem)),
            ("group", Str(values.group.clone())),
            ("repairs", Num(repairs)),
            ("regen", Num(regen)),
            ("forceSkills", Bool(*force_skills)),
            ("target", target.clone()),
            ("gameBuild", Str(values.game_build.clone())),
        ]),
        &book,
    )
    .expect("planEnchants");
    let out_path = probe::normalized(match out_flag {
        None | Some("dfo-dps-report.html") => "enchant-plan.html",
        Some(name) => name,
    });
    probe::write_page(&out_path, &enchant_plan::page(&plan, &values.group))?;
    if values.json {
        return Ok(format!("{}\n", json(&enchant_plan::document(&plan))));
    }
    let mut printed = enchant_plan::text(&plan);
    printed.push_str(&format!("enchant plan written: {}\n", out_path.display()));
    Ok(printed)
}
