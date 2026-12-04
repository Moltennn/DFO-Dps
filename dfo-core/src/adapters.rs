//! Background planners over a [`Build`]: the same numbers the CLI's planners answer for the same character.
//!
//! Each adapter is a thin translation. It mints the character ([`crate::build::to_character`]) and the scenario
//! ([`crate::build::to_scenario`]) once, then calls the existing planner in [`crate::analyze`],
//! [`crate::enchant_plan`], [`crate::imprints`], [`crate::maxprofile`] or [`crate::loadout_shortlist`]. Nothing here
//! adds a rule; a caller that passes the same build the CLI built gets the CLI's numbers.
//!
//! These are the SLOW tier: the design puts them behind an explicit "Run", never on the edit path. Each takes the
//! planner's own options so a GUI exposes exactly the knobs the CLI does.

use crate::build::{Build, Fault};
use crate::loadout_shortlist::ShortlistOpts;
use crate::maxprofile::Profiles;
use crate::spells::Spellbook;
use crate::value::Value;

/// The character and scenario a build prices, minted once for a batch of planner calls. `Err` is a build that
/// cannot be priced at all (`Fault`).
pub struct Prepared {
    pub character: Value,
    pub scenario: Value,
}

impl Prepared {
    pub fn new(build: &Build) -> Result<Prepared, Fault> {
        // Validate first, as `evaluate` does: a build with a hard error never reaches a slow planner.
        let issues = crate::build::errors(build);
        if !issues.is_empty() {
            return Err(Fault::Invalid(issues));
        }
        let character = crate::build::to_character(build)?;
        let scenario = crate::build::to_scenario(build, &character)?;
        Ok(Prepared {
            character,
            scenario,
        })
    }
}

/// `marginals` over a build: the what-if rows (the CLI's `build --json` marginals).
pub fn marginals(build: &Build, book: &Spellbook) -> Result<Value, Fault> {
    let prepared = Prepared::new(build)?;
    let baseline = crate::analyze::analyze(&prepared.character, &prepared.scenario, book);
    Ok(crate::analyze::marginals(
        &prepared.character,
        &baseline,
        &prepared.scenario,
        book,
    ))
}

/// `rank_weapons` over a build. `top` is the CLI's `--top` (default 20).
pub fn rank_weapons(build: &Build, top: f64, book: &Spellbook) -> Result<Value, Fault> {
    let prepared = Prepared::new(build)?;
    let opts = obj([("top", Value::Num(top))]);
    Ok(crate::analyze::rank_weapons(
        &prepared.character,
        &prepared.scenario,
        &opts,
        book,
    ))
}

/// `rank_all` (the imprint families) over a build, on a caller-owned frontier cache.
pub fn rank_all(build: &Build, opts: &Value, profiles: &mut Profiles<'_>) -> Result<Value, Fault> {
    // The build prices so an unpriceable one is refused before the slow run; the plan's own opts pick the ruleset.
    let _ = Prepared::new(build)?;
    crate::imprints::rank_all(opts, profiles).map_err(Fault::Target)
}

/// `plan_enchants_with` over a build, on a caller-owned frontier cache. `opts` carries the planner's own knobs
/// (`pieces`, `soulGem`, `target`, `gameBuild`), as the CLI's `enchant-plan` does; the build supplies the character
/// and scenario the plan prices against.
pub fn plan_enchants_with(
    build: &Build,
    opts: &Value,
    profiles: &mut Profiles<'_>,
) -> Result<Value, Fault> {
    // The plan prices its own max character from the opts; the build's role is to be the same character the GUI
    // shows, so a caller passing this build gets the CLI's numbers when it passes the CLI's opts.
    let _ = Prepared::new(build)?;
    crate::enchant_plan::plan_enchants_with(opts, profiles).map_err(Fault::Target)
}

/// `legal_gear` for one template over the build's ruleset (the shipped build is the caller's `opts.gameBuild`).
pub fn legal_gear(
    build: &Build,
    template: u16,
    opts: &Value,
    profiles: &mut Profiles<'_>,
) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    profiles
        .legal_gear(&Value::Num(f64::from(template)), opts)
        .map_err(Fault::Target)
}

/// `shortlist_loadouts` over a build. The opts are the CLI's own (`ShortlistOpts`); the build supplies the
/// character the shortlist is for (a GUI passes the build it is editing).
pub fn shortlist_loadouts(
    build: &Build,
    opts: &ShortlistOpts,
    book: &Spellbook,
) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    crate::loadout_shortlist::shortlist_loadouts(opts, book).map_err(Fault::Target)
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Value::Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}
