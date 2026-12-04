//! `dfo-forge doctor`: the model pin, the save folders, then the imported character's build and ruleset summary
//! (`src/cli.js:941-959`). A missing or unreadable save is one `save: <message>` line, not an error: the command still
//! exits 0 (the JS catches it around the whole load-and-print block).

use dfo_core::generated::data::SOURCE;
use dfo_core::model_blow::{weapon_of, DEFAULT_GAME_BUILD};
use dfo_core::save::{character_label, live_stat, skill_name, skill_value};
use dfo_core::value::{number_to_string, Value::*};

use crate::*;

/// `dfo-forge doctor` (`src/cli.js:941-959`): the model pin, the save folders, then the imported character's build and
/// ruleset summary. A missing or unreadable save is one `save: <message>` line, not an error: the command still exits
/// 0 (the JS catches it around the whole load-and-print block).
pub(crate) fn doctor_command(values: &Values) -> Result<String, CliError> {
    let mut out = format!(
        "dfo-forge  |  model {} @ {} ({})  |  live-checked {}  |  build {}\n",
        SOURCE.repo,
        SOURCE.commit.get(..7).unwrap_or(SOURCE.commit),
        SOURCE.date,
        SOURCE.verified,
        DEFAULT_GAME_BUILD
    );
    let saves = saves::list_saves().map_err(usage)?;
    let slots: Vec<&str> = saves.iter().map(|s| s.slot.as_str()).collect();
    out.push_str(&format!(
        "saves: {}\n",
        if slots.is_empty() {
            "(none)".to_owned()
        } else {
            slots.join(", ")
        }
    ));
    let loaded = saves::load_save(values.save.as_deref().unwrap_or(""));
    let (entry, save) = match loaded {
        Ok(loaded) => loaded,
        Err(e) => {
            out.push_str(&format!("save: {e}\n"));
            return Ok(out);
        }
    };
    let ch = dfo_core::save::character_from_save(
        &save,
        &obj([
            ("online", Bool(!values.offline)),
            ("slot", Str(entry.slot)),
            ("file", Str(entry.file.to_string_lossy().into_owned())),
        ]),
    );
    let field = |name: &str| ch.get(name).to_js_string();
    out.push_str(&format!("save: {}\n", entry.file.to_string_lossy()));
    out.push_str(&format!(
        "character: {}  |  {} rules  |  path {}\n",
        character_label(&ch),
        if ch.get("online").truthy() {
            "online"
        } else {
            "offline"
        },
        match ch.get("martialPath") {
            Null | Undefined => "none".to_owned(),
            path => path.to_js_string(),
        }
    ));
    let mastered: Vec<String> = ch
        .get("masteredSkills")
        .items()
        .iter()
        .map(|id| skill_name(id).to_js_string())
        .collect();
    out.push_str(&format!(
        "level {}, reflexes {}, masterSkills {}, mastered [{}]\n",
        field("level"),
        field("reflexes"),
        field("masterSkills"),
        mastered.join(", ")
    ));
    let weapon = ch.get("weapon");
    out.push_str(&format!(
        "weapon: {}\n",
        if weapon.truthy() {
            format!(
                "{} ({}, material {})",
                weapon.get("name").to_js_string(),
                weapon.get("templateIndex").to_js_string(),
                weapon.get("material").to_js_string()
            )
        } else {
            "bare hands".to_owned()
        }
    ));
    let stats: Vec<String> = [
        "strength",
        "agility",
        "speed",
        "luck",
        "endurance",
        "willpower",
    ]
    .iter()
    .map(|k| format!("{k} {}", number_to_string(live_stat(&ch, k))))
    .collect();
    out.push_str(&format!("live stats: {}\n", stats.join(", ")));
    // `ch.weapon ? (weaponOf(ch.weapon)?.skillId ?? 30) : 30`
    let skill_id = if weapon.truthy() {
        match weapon_of(weapon, false).get("skillId") {
            Num(n) => Num(*n),
            _ => Num(30.0),
        }
    } else {
        Num(30.0)
    };
    let raw_skill = |id: &Value| match ch.get("skills").prop(id) {
        Undefined | Null => Num(0.0),
        v => v,
    };
    out.push_str(&format!(
        "weapon skill: {} (raw {})\n",
        number_to_string(skill_value(&ch, &skill_id)),
        raw_skill(&skill_id).to_js_string()
    ));
    out.push_str(&format!(
        "crit skill: {} (raw {})\n",
        number_to_string(skill_value(&ch, &Num(34.0))),
        raw_skill(&Num(34.0)).to_js_string()
    ));
    Ok(out)
}
