# The GUI API: builds, evaluation and the report so far

`dfo_core::build`, `dfo_core::scenario` and `dfo_core::evaluate` are the typed layer a GUI (the iced app)
uses over the existing rules. This page covers what is implemented today (slices 1–3 of the plan in
`/tmp/opencode/forge/gui-api-design.md`); the design's remaining slices are not here yet. The Forge's manual
Firmament and gear editing is documented separately in [`FORGE-API.md`](FORGE-API.md).

Everything prices through the same `analyze` the CLI uses. These modules add typed data, validation, one
normalization path for the character, and a memo; they add no rules and change no number.

## 1. The scenario and target (`dfo_core::scenario`)

`ScenarioSpec` and `TargetSpec` are the typed form of `scenarioOf` / `targetOf`; they are lifted from the
CLI, so a card built through them is the CLI's own record.

```rust
use dfo_core::scenario::{
    target_value, scenario_value, scenario_of,
    ScenarioSpec, TargetSpec, RefFoe, EncounterId, Trait,
    GameBuild, CoreRules, Swing, Hands,
};

// The record `analyze` reads, from the typed spec. A `None` level takes the character's own.
let target = target_value(&TargetSpec::Reference { preset: RefFoe::Tough, level: None }, &ch)?;
let scenario = scenario_value(&spec, &target, &ch);
```

`TargetSpec` is `Reference { preset, level }`, `Boss { level, health, armor, traits, mobile }`,
`Gate { level, players, blow_x, health, traits }` or `Encounter { id, level, players, traits }`. The error is
`boss_target`'s own (a `mobileType` beside a body field it replaces), so a typed spec cannot make it panic.

`ScenarioSpec` carries the rest of `scenarioOf`: `core`, `game_build`, `rri`, `traits`, non-boss `health`,
`swing`, `crit_damage`, `passive_on`, `stacks`, `rhythm`, `unaware`, `first_blow`, `health_share`,
`attacker_health_share`, `backstab_uptime`, `hands` (`Main`/`Dual`/`Pair`), `bow_spam`, `potency_pct` and
`pierce`. `ScenarioSpec::theory()` is the CLI's default scenario.

`GameBuild::from_name` and `CoreRules::from_name` follow the CLI's own normalization (only `14512` is the cut,
only `classic` is classic; anything else is the live build and the overhaul).

## 2. The build (`dfo_core::build`)

A `Build` is typed data with the game's own ids, and every number is `f64`, checked finite at validation.

```rust
pub struct Build {
    pub name: String, pub notes: String,
    pub character: CharacterSpec, pub gear: Gear,
    pub firmament: FirmamentSpec, pub scenario: ScenarioSpec,
    pub stash: Vec<ItemSpec>,
}
```

- `CharacterSpec`: level, race (`RaceId` 1..=8), gender, `Option<CareerRecord>`, eight permanent stats, 35
  skills, `master_skills`, mastered skill ids, an `Option` martial path, `online`, `reflexes`, the save's
  `SavedVitals` as `Fact`s, and the caller's `Option` Renown.
- `CareerRecord` is the typed subset the model reads (`weaponArmorShieldsBitfield`, `attackModifierFlags`,
  the stat block, …). `None` means the theory record, as the owner chose (Q1): hand-made builds default to it.
- `Gear` is a `BTreeMap<Slot, ItemSpec>`; `Slot` is the `EQUIP_SLOTS` index 0..=26. An `ItemSpec` is template,
  material, `Rarity` (`Common`/`Magic`/`Rare`/`Legendary`), an optional Legendary `record`, `Line`s
  (`AffixKind` + optional `Param` + value), sockets (`Option<GemId>`), enchantments, weapon imprints, an
  optional condition, an optional name, and its `Origin` (`Minted` or `Imported`).
- `FirmamentSpec` is a `Sky` (`Unknown` = an import found nothing, never "no stars"; `Tree(Tree)` = an
  allocation), a preset id, and an optional `Budget`.

### From the build to the model

```rust
pub fn to_character(b: &Build) -> Result<Value, Fault>;
pub fn to_scenario(b: &Build, ch: &Value) -> Result<Value, Fault>;
```

`to_character` mints each `ItemSpec` (`build_item` for a strict Minted Magic/Rare/Legendary, `common_item` for
a Minted Common, `loose_item` for an Imported piece), stamps `equipSlot`, assembles an **in-memory** save
record and runs it through `save::character_from_save`. That is one normalization path for `weapon`/`_mods`/
`_enchantMods`/`legendaries`; the record never leaves the function. A `Sky::Tree` is then folded in with
`forge::apply_tree_to_character`. `to_scenario` is `scenario::scenario_of` plus the main hand's imprints.

Neither mutates its input.

### Validation and canonical form

```rust
pub fn validate(b: &Build) -> Vec<Issue>;   // every issue at once, never panics
pub fn errors(b: &Build) -> Vec<Issue>;     // only the Errors
pub fn canonical(b: &Build) -> Build;       // -0 -> 0, sorted mastered, trailing empty sockets dropped
```

An `Issue` is a `FieldPath`, a `Severity`, an `IssueCode` and a sentence. Errors block `evaluate`; warnings
still price and become the report's caveats. The codes are exactly the design's (a non-finite or negative
number, a level outside `1..=level_cap`, an unknown race/path/gem/imprint/enchantment, a duplicate mastered
id, too many sockets or enchantments, a stat past `MAX_ENEMY_TYPE_BONUS`, a piece in a slot its group cannot
hold, a hand-law conflict, a `TreeFault`, a ratio outside `[0,1]`, `players < 1`, a strict-spec failure on a
Minted piece; and the warnings a Sky/career/Renown `None`, an imported piece that fails the strict spec, and
the unmodelled 14631 mechanics).

`canonical` is what `evaluate` hashes: it normalizes what the model cannot tell apart, so two equal builds
price identically.

## 3. Evaluation and the report (`dfo_core::evaluate`)

```rust
pub struct Options<'b> { pub book: &'b Spellbook, pub sidebar: bool, pub sampled: Option<Sampled> }
pub fn evaluate(b: &Build, o: &Options) -> Result<Report, Fault>;
```

`evaluate` validates, mints the character and scenario, then `analyze_checked` behind `fault::guard`. The
`Report` is a typed view of the `Analysis`: a `Headline` (dps/min/max, capped, per-swing, cap and its source,
enchant, ttk, carried and claim figures), a `HitBlock` and `DamageBlock` of `Term`s, the `Cadence` (with the
off hand for a dual build), a `TargetBlock`, the eight attribute rows (`permanent`, effective, the
Firmament's share), the weapon/crit/backstab skills, an optional `SidebarBlock` (the maxima and the armour by
part, marked `paperdoll_unverified`), the `caveats`, and the raw `Analysis::to_value()` as the escape hatch.

The report records the model it was priced against, outside the build key, so two users can tell drift from a
build difference: `Report::model` carries the `dfo-core` version and the generated-data MANIFEST digest.

### The memo

```rust
pub struct Evaluator { .. }
impl Evaluator {
    pub fn new() -> Self;
    pub fn evaluate(&mut self, b: &Build, o: &Options) -> Result<Arc<Report>, Fault>;
    pub fn clear(&mut self);
}
```

An `Evaluator` is owned by one worker thread. Its keys are **exact packed bytes**, not hashes (`pack_character`
and `pack_eval`): an edit makes a new key, a scenario-only edit reuses the character, and the LRU drops old
entries. A `Fault::Core` clears it, per the `fault.rs` rule that state must be dropped after a fault. The byte
packer is deliberately simple now; the share code (a later slice) can reuse its shape.

## Decisions this layer follows

The owner's answers from the design's open questions are in force: `career: Option<CareerRecord>` defaults to
the theory record (Q1); active effects are excluded on import (Q3); a stash is file-only (Q4); no compression
in v1, the flag bit reserved (Q5); `Hands` stays explicit (Q6); an imported piece warns where a Minted one is
refused (Q7); an unknown figure is a caveat, never a zero (Q8); sampled runs use fixed seeds at 1,000 trials
(Q9); shown numbers are to 1 decimal place and the core version and MANIFEST digest ride along (Q10).

## What is not here yet

Slices 4–10 of the plan: edits and what-ifs, catalogues, the share code, the build file, import, the sidebar
inside the report, the background planners, and the CLI hooks. `Sampled` is reserved in `Options` but no
sampled metric is priced by this layer.
