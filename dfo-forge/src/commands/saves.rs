//! `dfo-forge saves`: the whole save-folder card, or `No saves found.` (`src/cli.js:934-939`).

use crate::*;

/// `dfo-forge saves` (`src/cli.js:934-939`): the whole card, or `No saves found.` with an empty folder.
pub(crate) fn saves_command() -> Result<String, CliError> {
    let saves = saves::list_saves().map_err(usage)?;
    if saves.is_empty() {
        return Ok("No saves found.\n".to_owned());
    }
    let rows: Vec<Vec<String>> = saves
        .iter()
        .map(|s| {
            vec![
                s.slot.clone(),
                s.name.clone(),
                s.character.clone(),
                saves::iso_minute(s.mtime),
            ]
        })
        .collect();
    Ok(format!(
        "{}\n",
        table(
            &rows,
            &["Slot", "Save", "Character", "Modified"],
            &[false, false, false, false]
        )
    ))
}
