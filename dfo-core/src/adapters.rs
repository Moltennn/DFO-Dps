//! Background planners over a [`Build`]: the same numbers the CLI's planners answer for the same character.
//!
//! Each adapter derives the planner's own options from the build where it can — the main-hand weapon template,
//! the scenario's target and game build, the character's stats — and calls the existing planner in
//! [`crate::analyze`], [`crate::enchant_plan`], [`crate::imprints`], [`crate::maxprofile`] or
//! [`crate::loadout_shortlist`]. Nothing here adds a rule. Every call runs inside [`crate::fault::guard`], so a
//! panic in a planner is a [`Fault::Core`] the caller drops its state for, and the build is validated first, so a
//! hard error never reaches a slow run.
//!
//! These are the SLOW tier: the design puts them behind an explicit "Run", never on the edit path.

use crate::build::{Build, Fault};
use crate::fault::guard;
use crate::loadout_shortlist::ShortlistOpts;
use crate::maxprofile::Profiles;
use crate::spells::Spellbook;
use crate::value::Value::{self, Num, Obj, Str};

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

/// The main-hand weapon template a planner prices, or the planner's own default (123) for an empty hand.
fn weapon_template(build: &Build) -> f64 {
    build
        .gear
        .main_hand()
        .map(|item| f64::from(item.template))
        .unwrap_or(123.0)
}

/// `marginals` over a build: the what-if rows (the CLI's `build --json` marginals).
pub fn marginals(build: &Build, book: &Spellbook) -> Result<Value, Fault> {
    let prepared = Prepared::new(build)?;
    guard(|| {
        let baseline = crate::analyze::analyze(&prepared.character, &prepared.scenario, book);
        crate::analyze::marginals(&prepared.character, &baseline, &prepared.scenario, book)
    })
    .map_err(Fault::Core)
}

/// `rank_weapons` over a build, under the build's scenario and game build. `top` is the CLI's `--top`.
pub fn rank_weapons(build: &Build, top: f64, book: &Spellbook) -> Result<Value, Fault> {
    let prepared = Prepared::new(build)?;
    let opts = obj([("top", Num(top))]);
    guard(|| crate::analyze::rank_weapons(&prepared.character, &prepared.scenario, &opts, book))
        .map_err(Fault::Core)
}

/// `rank_all` (the imprint families) over a build. The build supplies the weapon template and game build; the
/// caller still passes the planner's own knobs (`family`, `sort`, `objective`, …).
pub fn rank_all(build: &Build, extra: &Value, profiles: &mut Profiles<'_>) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    let opts = planner_opts(build, extra);
    guard(|| crate::imprints::rank_all(&opts, profiles))
        .map_err(Fault::Core)?
        .map_err(Fault::Target)
}

/// `plan_enchants_with` over a build, on a caller-owned frontier cache. The build supplies the weapon, target
/// and game build; `extra` carries the planner's own knobs (`soulGem`, `repairs`, `regen`, `group`, …).
pub fn plan_enchants_with(
    build: &Build,
    extra: &Value,
    profiles: &mut Profiles<'_>,
) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    let opts = planner_opts(build, extra);
    guard(|| crate::enchant_plan::plan_enchants_with(&opts, profiles))
        .map_err(Fault::Core)?
        .map_err(Fault::Target)
}

/// `legal_gear` for the build's main-hand template, under its game build. `extra` carries the metric and the
/// rest of the max-profile knobs.
pub fn legal_gear(
    build: &Build,
    extra: &Value,
    profiles: &mut Profiles<'_>,
) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    let opts = planner_opts(build, extra);
    let template = Num(weapon_template(build));
    guard(|| profiles.legal_gear(&template, &opts))
        .map_err(Fault::Core)?
        .map_err(Fault::Target)
}

/// `shortlist_loadouts` over a build. The opts are the CLI's own (`ShortlistOpts`); the build supplies the game
/// build and the character the shortlist is for (a GUI passes the build it is editing).
pub fn shortlist_loadouts(
    build: &Build,
    opts: &ShortlistOpts,
    book: &Spellbook,
) -> Result<Value, Fault> {
    let _ = Prepared::new(build)?;
    guard(|| crate::loadout_shortlist::shortlist_loadouts(opts, book))
        .map_err(Fault::Core)?
        .map_err(Fault::Target)
}

/// The planner options a build implies, with the caller's `extra` knobs laid over them: the weapon template, the
/// game build and the target come from the build unless `extra` names them. A GUI can call this to show the
/// planner exactly the options an adapter would use.
pub fn planner_opts(build: &Build, extra: &Value) -> Value {
    let mut out = Obj(vec![]);
    out.set("weapon", Num(weapon_template(build)));
    out.set(
        "gameBuild",
        Str(build.scenario.game_build.as_str().to_owned()),
    );
    // The scenario's target record, so a planner prices the target the build already shows.
    let prepared = crate::build::to_character(build);
    if let Ok(ch) = prepared {
        if let Ok(scenario) = crate::build::to_scenario(build, &ch) {
            if scenario.get("target").truthy() {
                out.set("target", scenario.get("target").clone());
            }
        }
    }
    // The caller's own knobs win.
    for (key, value) in extra.entries() {
        out.set(key, value.clone());
    }
    out
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}
