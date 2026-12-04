//! The target and scenario a card is priced against, as typed parts plus the `Value` records
//! [`crate::analyze::analyze`] reads. Lifted from the CLI so a GUI and the CLI build the same records.
//!
//! [`target_value`] is `targetOf` (`src/cli.js:486-534`) and [`scenario_value`] is `scenarioOf`
//! (`:536-563`). Both are pure: they answer a new record and mutate neither the spec nor the character.
//! The key order is the CLI's, so a card priced through here is byte-identical to the CLI's.
//!
//! A level is `None` when the target should take the character's own (`character.level`), which is what
//! the CLI does when `--level` is absent. A non-`Boss` `health` is the scenario's non-boss health; a
//! boss's health always comes from the target.

use crate::analyze::{boss_target, gate_target, reference_foe};
use crate::encounters::encounter_target;
use crate::generated::data::BOSS_TRAITS;
use crate::model_blow::{CUT_GAME_BUILD, DEFAULT_GAME_BUILD};
use crate::value::Value::{self, Arr, Bool, Null, Num, Obj, Str};

/// The four reference foes `targetOf` names (`referenceFoe`'s presets). Any other name is a typo the
/// CLI refuses; [`RefFoe::Tough`] is the armour-0 body `reference_foe` prices for an unknown preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefFoe {
    Soft,
    Tough,
    Armoured,
    Human,
}

impl RefFoe {
    pub fn as_str(self) -> &'static str {
        match self {
            RefFoe::Soft => "soft",
            RefFoe::Tough => "tough",
            RefFoe::Armoured => "armoured",
            RefFoe::Human => "human",
        }
    }

    /// The preset a (lower-cased) name names, when it is one of the four.
    pub fn from_name(name: &str) -> Option<RefFoe> {
        match name {
            "soft" => Some(RefFoe::Soft),
            "tough" => Some(RefFoe::Tough),
            "armoured" => Some(RefFoe::Armoured),
            "human" => Some(RefFoe::Human),
            _ => None,
        }
    }
}

/// The three shipped encounters (`crate::encounters::ENCOUNTER_IDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncounterId {
    Breach,
    Skyketch,
    Abyss,
}

impl EncounterId {
    pub fn as_str(self) -> &'static str {
        match self {
            EncounterId::Breach => "breach",
            EncounterId::Skyketch => "skyketch",
            EncounterId::Abyss => "abyss",
        }
    }

    pub fn from_name(name: &str) -> Option<EncounterId> {
        match name {
            "breach" => Some(EncounterId::Breach),
            "skyketch" => Some(EncounterId::Skyketch),
            "abyss" => Some(EncounterId::Abyss),
            _ => None,
        }
    }
}

/// A boss trait, by the generated name (`BOSS_TRAITS`). The CLI validates the same list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    Warded,
    Flameproof,
    Frostproof,
    Venomproof,
    Stormproof,
    Spellproof,
    Bladeturning,
    Stoneskin,
    Curbing,
    Wrathful,
    Thorned,
}

impl Trait {
    pub fn as_str(self) -> &'static str {
        match self {
            Trait::Warded => "warded",
            Trait::Flameproof => "flameproof",
            Trait::Frostproof => "frostproof",
            Trait::Venomproof => "venomproof",
            Trait::Stormproof => "stormproof",
            Trait::Spellproof => "spellproof",
            Trait::Bladeturning => "bladeturning",
            Trait::Stoneskin => "stoneskin",
            Trait::Curbing => "curbing",
            Trait::Wrathful => "wrathful",
            Trait::Thorned => "thorned",
        }
    }

    /// The trait a (lower-cased) generated name names, when it is one.
    pub fn from_name(name: &str) -> Option<Trait> {
        BOSS_TRAITS
            .iter()
            .position(|t| *t == name)
            .map(|i| ALL_TRAITS[i])
    }
}

const ALL_TRAITS: [Trait; 11] = [
    Trait::Warded,
    Trait::Flameproof,
    Trait::Frostproof,
    Trait::Venomproof,
    Trait::Stormproof,
    Trait::Spellproof,
    Trait::Bladeturning,
    Trait::Stoneskin,
    Trait::Curbing,
    Trait::Wrathful,
    Trait::Thorned,
];

/// The shipped build a card is priced under (`model_blow::GAME_BUILDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameBuild {
    B14512,
    B14631,
}

impl GameBuild {
    pub fn as_str(self) -> &'static str {
        match self {
            GameBuild::B14512 => CUT_GAME_BUILD,
            GameBuild::B14631 => DEFAULT_GAME_BUILD,
        }
    }

    /// The cut only when the string is exactly `14512`; every other name (the validated default
    /// included) is the live build, the CLI's own normalisation.
    pub fn from_name(name: &str) -> GameBuild {
        if name == CUT_GAME_BUILD {
            GameBuild::B14512
        } else {
            GameBuild::B14631
        }
    }
}

/// `damageModel`'s core law.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreRules {
    Overhaul,
    Classic,
}

impl CoreRules {
    pub fn as_str(self) -> &'static str {
        match self {
            CoreRules::Overhaul => "overhaul",
            CoreRules::Classic => "classic",
        }
    }

    pub fn from_name(name: &str) -> CoreRules {
        if name.to_lowercase() == "classic" {
            CoreRules::Classic
        } else {
            CoreRules::Overhaul
        }
    }
}

/// The swing direction a card is priced at (`--swing`). Closed, so a value decoded from a code can never
/// carry a direction the model does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swing {
    Random,
    StrikeLeft,
    StrikeRight,
    StrikeUp,
    StrikeDownRight,
    StrikeDownLeft,
    StrikeDown,
}

impl Swing {
    pub fn as_str(self) -> &'static str {
        match self {
            Swing::Random => "random",
            Swing::StrikeLeft => "StrikeLeft",
            Swing::StrikeRight => "StrikeRight",
            Swing::StrikeUp => "StrikeUp",
            Swing::StrikeDownRight => "StrikeDownRight",
            Swing::StrikeDownLeft => "StrikeDownLeft",
            Swing::StrikeDown => "StrikeDown",
        }
    }

    /// `random` is [`Swing::Random`]; a known `Strike*` key is its direction; anything else is `None`.
    pub fn from_name(name: &str) -> Option<Swing> {
        match name {
            "random" => Some(Swing::Random),
            "StrikeLeft" => Some(Swing::StrikeLeft),
            "StrikeRight" => Some(Swing::StrikeRight),
            "StrikeUp" => Some(Swing::StrikeUp),
            "StrikeDownRight" => Some(Swing::StrikeDownRight),
            "StrikeDownLeft" => Some(Swing::StrikeDownLeft),
            "StrikeDown" => Some(Swing::StrikeDown),
            _ => None,
        }
    }
}

/// The hand layout. `Dual` prices the off hand; `Pair` prices a pistol pair; `Main` is the main hand alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hands {
    Main,
    Dual,
    Pair,
}

/// What the card is priced against.
#[derive(Debug, Clone, PartialEq)]
pub enum TargetSpec {
    Reference {
        preset: RefFoe,
        /// `None` takes the character's own level.
        level: Option<f64>,
    },
    Boss {
        level: f64,
        health: f64,
        armor: f64,
        traits: Vec<Trait>,
        mobile: Option<u16>,
    },
    Gate {
        level: Option<f64>,
        players: f64,
        blow_x: f64,
        health: Option<f64>,
        traits: Vec<Trait>,
    },
    Encounter {
        id: EncounterId,
        level: Option<f64>,
        players: f64,
        traits: Vec<Trait>,
    },
}

/// The scenario options `scenarioOf` carries, typed. `target` is the record `target_value` builds.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioSpec {
    pub target: TargetSpec,
    pub core: CoreRules,
    pub game_build: GameBuild,
    pub rri: bool,
    pub traits: Vec<Trait>,
    /// The non-boss health (`health`); a boss's comes from its target.
    pub health: f64,
    pub swing: Swing,
    pub crit_damage: bool,
    pub passive_on: bool,
    pub stacks: f64,
    pub rhythm: bool,
    pub unaware: bool,
    pub first_blow: bool,
    pub health_share: f64,
    pub attacker_health_share: f64,
    pub backstab_uptime: f64,
    pub hands: Hands,
    pub bow_spam: bool,
    pub potency_pct: f64,
    pub pierce: f64,
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}

impl ScenarioSpec {
    /// The CLI's default scenario: the tough reference foe, overhaul, the live build, RRI on, a random
    /// swing, one full health share. It is the shape a hand-made build starts from.
    pub fn theory() -> ScenarioSpec {
        ScenarioSpec {
            target: TargetSpec::Reference {
                preset: RefFoe::Tough,
                level: None,
            },
            core: CoreRules::Overhaul,
            game_build: GameBuild::B14631,
            rri: true,
            traits: vec![],
            health: 0.0,
            swing: Swing::Random,
            crit_damage: true,
            passive_on: true,
            stacks: 5.0,
            rhythm: false,
            unaware: false,
            first_blow: false,
            health_share: 1.0,
            attacker_health_share: 1.0,
            backstab_uptime: 0.0,
            hands: Hands::Main,
            bow_spam: false,
            potency_pct: 0.0,
            pierce: 0.0,
        }
    }
}

fn s(text: &str) -> Value {
    Str(text.to_owned())
}

fn trait_list(traits: &[Trait]) -> Vec<Value> {
    traits.iter().map(|t| s(t.as_str())).collect()
}

fn level_of(level: Option<f64>, character: &Value) -> f64 {
    level.unwrap_or_else(|| character.get("level").to_number())
}

/// `targetOf`: the target record for `spec` at the character's level when the spec leaves it open.
///
/// The error is `boss_target`'s own (`mobileType` beside a body field it replaces), and nothing here can
/// panic on a record the typed spec describes.
pub fn target_value(spec: &TargetSpec, character: &Value) -> Result<Value, String> {
    Ok(match spec {
        TargetSpec::Reference { preset, level } => {
            reference_foe(&Num(level_of(*level, character)), &s(preset.as_str()))
        }
        TargetSpec::Boss {
            level,
            health,
            armor,
            traits,
            mobile,
        } => {
            // A mobile body is the game's stand-in, so no body field may sit beside it
            // (`boss_target`'s own refusal); the CLI never sends both.
            let mut opts = Obj(vec![]);
            opts.set("level", Num(*level));
            opts.set("health", Num(*health));
            opts.set("traits", Arr(trait_list(traits)));
            match mobile {
                Some(id) => {
                    opts.set("mobileType", Num(f64::from(*id)));
                }
                None => {
                    opts.set("armorValue", Num(*armor));
                }
            }
            boss_target(&opts)?
        }
        TargetSpec::Gate {
            level,
            players,
            blow_x,
            health,
            traits,
        } => {
            let mut opts = obj([("players", Num(*players)), ("blowX", Num(*blow_x))]);
            if let Some(health) = health {
                opts.set("health", Num(*health));
            }
            // An empty list keeps `gate_target`'s shipped Breach traits.
            if !traits.is_empty() {
                opts.set("traits", Arr(trait_list(traits)));
            }
            gate_target(&Num(level_of(*level, character)), &opts)
        }
        TargetSpec::Encounter {
            id,
            level,
            players,
            traits,
        } => {
            let mut opts = obj([("players", Num(*players))]);
            // An empty list keeps the encounter's shipped relay traits.
            if !traits.is_empty() {
                opts.set("traits", Arr(trait_list(traits)));
            }
            encounter_target(&s(id.as_str()), &Num(level_of(*level, character)), &opts)
        }
    })
}

/// `scenarioOf`: the scenario record around an already-built `target`. `character` supplies
/// `firmamentDamagePct`, exactly as the CLI lifts it from the character.
pub fn scenario_value(spec: &ScenarioSpec, target: &Value, character: &Value) -> Value {
    let health = if target.get("isBoss").truthy() {
        target.get("maxHealth").to_number()
    } else {
        spec.health
    };
    obj([
        ("target", target.clone()),
        ("core", s(spec.core.as_str())),
        ("gameBuild", s(spec.game_build.as_str())),
        ("rri", Bool(spec.rri)),
        (
            "traits",
            if spec.traits.is_empty() {
                Null
            } else {
                Arr(trait_list(&spec.traits))
            },
        ),
        ("health", Num(health)),
        ("swing", s(spec.swing.as_str())),
        ("critDamage", Bool(spec.crit_damage)),
        ("passiveOn", Bool(spec.passive_on)),
        ("stacks", Num(spec.stacks)),
        ("rhythm", Bool(spec.rhythm)),
        ("unaware", Bool(spec.unaware)),
        ("firstBlow", Bool(spec.first_blow)),
        ("healthShare", Num(spec.health_share)),
        ("attackerHealthShare", Num(spec.attacker_health_share)),
        ("backstabUptime", Num(spec.backstab_uptime)),
        (
            "firmamentDamagePct",
            Num(character.get("firmamentDamagePct").finite_or(0.0)),
        ),
        ("pair", Bool(spec.hands == Hands::Pair)),
        ("dual", Bool(spec.hands == Hands::Dual)),
        ("bowSpam", Bool(spec.bow_spam)),
        ("potencyPct", Num(spec.potency_pct)),
        ("pierce", Num(spec.pierce)),
    ])
}

/// [`target_value`] and [`scenario_value`] together: the target is built from `spec.target`.
pub fn scenario_of(spec: &ScenarioSpec, character: &Value) -> Result<Value, String> {
    let target = target_value(&spec.target, character)?;
    Ok(scenario_value(spec, &target, character))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(level: f64) -> Value {
        obj([("level", Num(level)), ("firmamentDamagePct", Num(12.0))])
    }

    fn plain() -> ScenarioSpec {
        ScenarioSpec {
            target: TargetSpec::Reference {
                preset: RefFoe::Tough,
                level: None,
            },
            core: CoreRules::Overhaul,
            game_build: GameBuild::B14631,
            rri: true,
            traits: vec![],
            health: 0.0,
            swing: Swing::Random,
            crit_damage: true,
            passive_on: true,
            stacks: 5.0,
            rhythm: false,
            unaware: false,
            first_blow: false,
            health_share: 1.0,
            attacker_health_share: 1.0,
            backstab_uptime: 0.0,
            hands: Hands::Main,
            bow_spam: false,
            potency_pct: 0.0,
            pierce: 0.0,
        }
    }

    #[test]
    fn a_reference_foe_takes_the_characters_level_when_open() {
        let t = target_value(
            &TargetSpec::Reference {
                preset: RefFoe::Soft,
                level: None,
            },
            &character(7.0),
        )
        .expect("a reference foe never faults");
        assert_eq!(t.get("level").to_number(), 7.0);
        let t = target_value(
            &TargetSpec::Reference {
                preset: RefFoe::Soft,
                level: Some(20.0),
            },
            &character(7.0),
        )
        .unwrap();
        assert_eq!(t.get("level").to_number(), 20.0);
    }

    #[test]
    fn a_gate_keeps_its_shipped_traits_when_none_are_named() {
        let ch = character(45.0);
        let bare = target_value(
            &TargetSpec::Gate {
                level: None,
                players: 1.0,
                blow_x: 1.0,
                health: None,
                traits: vec![],
            },
            &ch,
        )
        .unwrap();
        assert!(!bare.get("bossTraits").items().is_empty());
        let named = target_value(
            &TargetSpec::Gate {
                level: None,
                players: 1.0,
                blow_x: 1.0,
                health: Some(1000.0),
                traits: vec![Trait::Curbing],
            },
            &ch,
        )
        .unwrap();
        assert_eq!(named.get("bossTraits"), &Arr(vec![s("curbing")]));
        assert_eq!(named.get("maxHealth").to_number(), 1000.0);
    }

    #[test]
    fn a_boss_health_is_the_scenarios_health_and_a_ratio_round_trips() {
        let ch = character(10.0);
        let mut spec = plain();
        spec.target = TargetSpec::Boss {
            level: 30.0,
            health: 4321.0,
            armor: 10.0,
            traits: vec![Trait::Warded, Trait::Wrathful],
            mobile: None,
        };
        let value = scenario_of(&spec, &ch).unwrap();
        assert_eq!(value.get("health").to_number(), 4321.0);
        assert_eq!(
            value.get("target").get("bossTraits"),
            &Arr(vec![s("warded"), s("wrathful")])
        );
        assert_eq!(value.get("firmamentDamagePct").to_number(), 12.0);
    }

    #[test]
    fn non_boss_health_and_hands_follow_the_spec() {
        let ch = character(5.0);
        let mut spec = plain();
        spec.health = 800.0;
        spec.hands = Hands::Dual;
        spec.traits = vec![Trait::Curbing];
        let value = scenario_of(&spec, &ch).unwrap();
        assert_eq!(value.get("health").to_number(), 800.0);
        assert_eq!(value.get("dual"), &Bool(true));
        assert_eq!(value.get("pair"), &Bool(false));
        assert_eq!(value.get("traits"), &Arr(vec![s("curbing")]));
        assert_eq!(value.get("swing"), &s("random"));
    }

    #[test]
    fn an_encounter_and_a_mobile_boss_build_their_bodies() {
        let ch = character(45.0);
        let gate = target_value(
            &TargetSpec::Encounter {
                id: EncounterId::Skyketch,
                level: Some(45.0),
                players: 2.0,
                traits: vec![],
            },
            &ch,
        )
        .unwrap();
        assert!(gate.get("isBoss").truthy());
        // A mobile stand-in body is accepted with no armour value beside it.
        let boss = target_value(
            &TargetSpec::Boss {
                level: 30.0,
                health: 5000.0,
                armor: 0.0,
                traits: vec![],
                mobile: Some(31),
            },
            &ch,
        )
        .unwrap();
        assert_eq!(boss.get("mobileType").to_number(), 31.0);
    }
}
