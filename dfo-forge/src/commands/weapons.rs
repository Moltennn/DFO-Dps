//! `dfo-forge weapons` / `dfo-forge skills`: the weapon ceiling page from [`crate::weapons::render`]
//! (`src/cli.js:1601-1804`).
//!
//! `--categories` condenses the rows to one winner per type per slot and drops the family/Critical Strike curves; the
//! default shows every row and every curve. The page is create-only (the same deliberate deviation `probe`/`graph`/
//! `report` pin), the default name is `weapons.html` for `weapons` and `skills.html` for the alias, and the JS renames
//! only the untouched report default. text mode prints `weapons page written:`; either mode prints the `--json` document.

use dfo_core::generated::theory::THEORY_LEVEL;

use crate::*;

/// `dfo-forge weapons` / `dfo-forge skills` (`src/cli.js:1638-1803`): the weapon ceiling page.
pub(crate) fn weapons_command(
    command: &str,
    values: &Values,
    out_flag: Option<&str>,
) -> Result<String, CliError> {
    let book = saves::load_spellbook();
    let input = weapons::Input {
        // `n(values.level, THEORY_LEVEL)`: the reference foe's and the Breach's level. The characters are level 45.
        level: values.num("level", THEORY_LEVEL),
        firmament: values.firmament,
        vampire: values.vampire,
        // `const fixedRace = values.race ? String(values.race).toLowerCase() : null` (`src/cli.js:1629`): the branch
        // lower-cases it, so `--race BRETON` names `breton` on the page and in the `--json` rows.
        race: values.race.as_deref().map(str::to_lowercase),
        categories: values.categories,
        game_build: values.game_build.clone(),
    };
    let rendered = weapons::render(&input, &book).map_err(usage)?;
    // `path.resolve(values.out === 'dfo-dps-report.html' ? defaultOut : values.out)`.
    let default_out = if command == "weapons" {
        "weapons.html"
    } else {
        "skills.html"
    };
    let out = match out_flag {
        None | Some("dfo-dps-report.html") => default_out.to_owned(),
        Some(name) => name.to_owned(),
    };
    let out = probe::normalized(&out);
    probe::write_page(&out, &rendered.page)?;
    // `if (!values.json) console.log(...)` then the `if (values.json) console.log(...)` document.
    if values.json {
        return Ok(format!("{}\n", json(&rendered.document)));
    }
    Ok(format!("weapons page written: {}\n", out.display()))
}
