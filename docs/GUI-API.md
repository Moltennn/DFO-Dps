# The GUI API: builds, evaluation and the report

`dfo_core::build`, `dfo_core::scenario`, `dfo_core::evaluate`, `dfo_core::edit`, `dfo_core::catalog`,
`dfo_core::share`, `dfo_core::import` and `dfo_core::adapters`, plus the `dfo_buildfile` crate, are the typed
layer a GUI (the iced app) uses over the existing rules. This page covers slices 1–10 of the plan in
`/tmp/opencode/forge/gui-api-design.md` (the optional CLI hooks of slice 11 are not implemented). The Forge's
manual Firmament and gear editing is documented separately in [`FORGE-API.md`](FORGE-API.md).

Everything prices through the same `analyze` the CLI uses. These modules add typed data, validation, one
normalization path for the character, a memo, edits, catalogues and a share code; they add no rules and change
no number.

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
- `Gear` is a `BTreeMap<Slot, ItemSpec>`; `Slot` is the `EQUIP_SLOTS` index 0..=26 (a slot past 26 is a
  validation error). An `ItemSpec` is template,
  material, `Rarity` (`Common`/`Magic`/`Rare`/`Legendary`), an optional Legendary `record`, `Line`s
  (a closed `AffixKind` + optional `Param` + value), sockets (`Option<GemId>`), enchantments, weapon imprints, an
  optional condition, an optional name, and its `Origin` (`Minted` or `Imported`).
- `FirmamentSpec` is a `Sky` (`Unknown` = an import found nothing, never "no stars"; `Tree(Tree)` = an
  allocation), a preset id, and an optional `Budget`.

`AffixKind` and `Swing` are closed enums: `from_name` maps a registry/table name to the variant and `as_str`
maps back, so a decoded value can never carry a name the model does not know.

### From the build to the model

```rust
pub fn to_character(b: &Build) -> Result<Value, Fault>;
pub fn to_scenario(b: &Build, ch: &Value) -> Result<Value, Fault>;
```

`to_character` mints each `ItemSpec` (`build_item` for a strict Minted Magic/Rare/Legendary, `common_item` for
a Minted Common, `loose_item` for an Imported piece), stamps `equipSlot`, assembles an **in-memory** save
record and runs it through `save::character_from_save`. That is one normalization path for `weapon`/`_mods`/
`_enchantMods`/`legendaries`; the record never leaves the function. `mint()` is the single minting path: a
Minted Common is built in `theory_character`'s key order (with an empty `affixes` list and a null slot the
wear replaces), and a Common carries no lines (a Minted one is refused, an Imported one warns). A
`Sky::Tree` is then folded in with `forge::apply_tree_to_character`. `to_scenario` is
`scenario::scenario_of` plus the main hand's imprints. Neither mutates its input.

### Validation and canonical form

```rust
pub fn validate(b: &Build) -> Vec<Issue>;   // every issue at once, never panics
pub fn errors(b: &Build) -> Vec<Issue>;     // only the Errors
pub fn canonical(b: &Build) -> Build;       // -0 -> 0, sorted mastered, trailing empty sockets dropped
```

An `Issue` is a `FieldPath`, a `Severity`, an `IssueCode` and a sentence. Errors block `evaluate`; warnings
still price and become the report's caveats. The codes cover every field the model reads: a non-finite or
negative number, a level outside `1..=level_cap`, an unknown race/path/gem/imprint/enchantment/affix kind,
a duplicate or over-long mastered list, too many sockets, enchantments, lines or imprints, a stat past
`MAX_ENEMY_TYPE_BONUS`, a piece in a slot its group cannot hold (or outside the 27-slot table), a Common
piece that carries lines, a hand-law conflict (read from `gear::item_hands_of`, so a two-hander or a pair is
checked as the wear would be), a `TreeFault`, a ratio outside `[0,1]`, `players < 1`, a strict-spec failure
on a Minted piece; and the warnings a Sky/career/Renown `None`, an imported piece that fails the strict
spec, and the unmodelled 14631 mechanics.

The upper bounds are the port's own and documented at `build.rs`'s `MAX_*` constants: `health` and a boss's
`health` at most 1e9, `players` at most 1,000, `blowX`/`potencyPct`/`pierce` at most 1,000, `stacks` at the
model's own 0..=5, an imported piece's lines and a weapon's imprints at most 8 (the echo power cap). The
condition is its own path (`Condition(slot)`, current ≤ max), and a career field is `Career(field)`.

`canonical` is what `evaluate` hashes: it normalizes what the model cannot tell apart, so two equal builds
price identically.

## 3. Evaluation and the report (`dfo_core::evaluate`)

```rust
pub struct Options<'b> { pub book: &'b Spellbook, pub sidebar: bool, pub sampled: Option<Sampled> }
pub fn evaluate(b: &Build, o: &Options) -> Result<Report, Fault>;
```

`evaluate` validates, then runs the mint, the scenario, `analyze_checked`, the sidebar reads and the report
assembly inside one `fault::guard`. Every `Fault` is the single type `dfo_core::build::Fault` (re-exported):
`Invalid`, `Gear`, `Firmament`, `Scenario`, `Target` or `Core`. The
`Report` is a typed view of the `Analysis`: a `Headline` (dps/min/max, capped, per-swing, cap and its source,
enchant, ttk, carried and claim figures), a `HitBlock` and `DamageBlock` of `Term`s, the `Cadence` (with the
off hand for a dual build), a `TargetBlock`, the eight attribute rows (`permanent`, effective, the
Firmament's share), the worn weapons' skill rows (main hand first, then the off hand for a dual build) plus
Critical Strike and Backstabbing, an optional `SidebarBlock` (the maxima and the armour by part, marked
`paperdoll_unverified`), the `caveats`, and the raw `Analysis::to_value()` as the escape hatch.

The report records the model it was priced against, outside the build key, so two users can tell drift from a
build difference: `Report::model` carries the `dfo-core` version and the generated-data MANIFEST digest.

### The memo

```rust
pub struct Evaluator { .. }
impl Evaluator {
    pub fn new(book: Spellbook) -> Self;
    pub fn evaluate(&mut self, b: &Build, o: &EvalOptions) -> Result<Arc<Report>, Fault>;
    pub fn book(&self) -> &Spellbook;
    pub fn clear(&mut self);
}
```

An `Evaluator` is bound to one `Spellbook` at construction, so the book is part of its identity and need not
enter the key. Its keys are **exact packed bytes**, not hashes (`pack_character` and `pack_eval`, with every
integer at its own width and every `f64` as its bits): an edit makes a new key, a scenario-only edit reuses
the character, and the LRU drops old entries. A `Fault::Core` clears it, per the `fault.rs` rule that state
must be dropped after a fault. The byte packer is private and deliberately simple now; the share code (a later
slice) can reuse its shape.

## 3. Edits, what-ifs, compare (`dfo_core::edit`)

An edit changes one part of a build, then prices the result through the same `Evaluator`. Nothing here adds a
rule: gear and Firmament edits are the Forge's own previews. The `Evaluator` calls take [`EvalOptions`] (the
book is fixed at construction), not the `Options` that [`evaluate`] needs.

```rust
pub struct EvalOptions { pub sidebar: bool, pub sampled: Option<Sampled> }
pub fn apply_edit(b: &Build, e: &Edit) -> Result<EditOutcome, EditFault>; // { build, displaced }
pub fn what_if(ev: &mut Evaluator, b: &Build, e: &Edit, o: &EvalOptions)
    -> Result<(Arc<Report>, Option<Delta>), Fault>;
pub fn compare(a: &Report, b: &Report) -> Delta;
pub fn compare_slot(ev: &mut Evaluator, b: &Build, slot: Slot, cands: &[ItemSpec], o: &EvalOptions)
    -> Vec<Result<SlotRow, Fault>>;
pub fn star_deltas(ev: &mut Evaluator, b: &Build, o: &EvalOptions)
    -> Result<Vec<(String, Result<Delta, AllocateFault>)>, Fault>;
```

- `apply_edit` is pure (the input is cloned) and a `Minted` piece is held to the strict spec it would be
  minted under. `Equip` is `gear::leavers_for` over the wear's own hand law, so a two-hander clears both hands,
  a shield is refused in the main hand, and a piece in the wrong hand is `EditFault::HandLaw`. `Allocate` and
  `Refund` are `forge::preview_allocate` / `preview_refund`, so their faults are the law's own
  (`EditFault::Allocate`/`Refund`); a `Refund` with an unknown Renown is `EditFault::RenownUnknown`, never a
  zero. `Line`/`Socket` edits append at the list's length and remove by index.
- `what_if` prices the EDITED build first, so an invalid base does not stop it; its delta is `None` when the
  base itself faults (nothing to compare against), otherwise == `compare(base, evaluate(apply_edit(e)))`,
  tested for all 15 arms. `compare(a, a)` is all zeros. `Delta` is a list of `DeltaRow { metric, a, b, abs, pct }`
  over the headline figures (dps, capped dps, per-swing, hit chance, damage min/max, swings a second); a zero
  baseline gives `pct: None`, never a divide-by-zero.
- `compare_slot` prices each candidate against one base report (its delta is `None` if the base faults) and
  returns its headline, delta and the pieces it would displace. `star_deltas` walks every star of the sky once
  on a scratch `Evaluator` (so the caller's memo is not evicted), returning the base's `Fault` in the outer
  `Result` and each star's law refusal or priced delta within; a real model fault while pricing a star is
  surfaced, not hidden as a refusal.

## 4. Catalogues (`dfo_core::catalog`)

Every list is the game's own ids with display names, in the table's order: `weapons`, `items_for(slot)`,
`materials(group)`, `affixes(group, rarity)`, `gems`/`all_gems`/`gem_grades`/`gem_line`, `legendaries_for`,
`enchantments`, `imprints_for`, `firmament_nodes`/`firmament_edges`/`signs`/`start_keys`/`presets`, `races`,
`martial_paths`, `skills`, `traits`/`trait_text`, `targets`, `game_builds` and `slots`. **Careers**: the
repository has no player-class catalogue (Q1), so `careers()` answers the theory record only — what a hand-made
build starts from; a build's Custom editor edits the typed `CareerField`s directly.

## 5. The share code (`dfo_core::share`)

```rust
pub fn encode(b: &Build) -> Result<String, ShareFault>;
pub fn decode(code: &str) -> Result<Build, ShareFault>;
```

`DFO` + base64url (no pad) of `version:u8 | flags:u8 | payload | crc32:u32le`. Version 1; flag bit 0
(deflate) is reserved and must be 0.

**The name travels; notes and the stash do not.** `Build::name` is the user's own label and is shared on
purpose, so a pasted code arrives with the build's name — and an imported build's name is empty until the user
types one, so a code never carries a save's character name. `notes` is a file-only scratchpad and `stash` is the
file-only bag for item comparison, so neither is in the code. `encode` writes the canonical build
(`build::canonical`), so `-0`, an unsorted `mastered` list and trailing empty sockets share one code, and it
refuses whatever `decode` would (an over-256-byte text, a count past its limit, a payload over 4 KiB).

The payload is a varint stream: integral numbers as zigzag varints, other numbers as a tag + eight exact bytes;
catalogue ids as indices into the literal frozen v1 tables (`share_tables::{V1_NODES, V1_AFFIXES, V1_GEMS,
V1_LEGENDARIES, V1_PATHS, V1_TRAITS, V1_ENCOUNTERS, V1_IMPRINTS, V1_PRESETS}`). The decoder is strict: it checks
the CRC before the version and flags, refuses overlong varints, a duplicate or out-of-order slot, a text that
is not UTF-8 (`ShareFault::Utf8`), and a body whose length is 1 mod 4. Caps: 8 KiB of text and 4 KiB decoded
are `TooLong`, checked before allocation. A data regeneration that changes a live table fails
`the_frozen_tables_equal_live` and forces a v2, while this decoder keeps reading the literal v1 tables. The CRC
catches paste damage, not tampering. Sizes: a theory build is ~250 characters and an all-fields build ~363; the
design's 700-character hard target holds.

## 6. The build file (`dfo_buildfile`, a separate crate)

```rust
pub fn write_build(b: &Build) -> Result<String, FileFault>;
pub fn read_build(text: &str) -> Result<Build, FileFault>;
pub enum FileFault { NotJson, WrongFormat, TooLarge, NewerVersion { found, supported }, UnsupportedVersion(u32),
                     Schema(String, String), Invalid(Vec<Issue>) }
```

The document is `{ "format": "dfo-forge-build", "version": 1, "build": { .. } }`, written pretty with 2-space
indent, LF, a trailing newline, and integral numbers without `.0` (a `num` serializer prints `45`, not `45.0`).
Keys follow struct declaration order; unknown fields are refused; a file over 1 MiB is `TooLarge`. The header is
read as a plain JSON value and checked by hand first, so a newer version is `NewerVersion` by number even when
its body has fields this reader does not know; then the body is read. **Every unknown value is refused, not
defaulted**: `gender`, `rarity`, `origin`, `core`, `gameBuild`, `swing`, `hands`, the reference preset, the
encounter id, every trait, every affix kind and every career field map onto `Schema(path, message)`, and the
stats (8) and skills (35) are fixed-length arrays whose wrong length is a `Schema` error. `write_build`
canonicalizes first, so `read_build` then `write_build` is byte-identical, and it refuses a non-finite number
(JSON cannot represent `NaN`/`inf`). Migrations are a loop of `vN → vN+1` steps; only `v0 → v1` exists (in
tests), but it runs through the same loop a real step would. This crate is the only place `serde` runs on a
build; `dfo-core` stays std-only.

## 7. Import from a save (`dfo_core::import`)

```rust
pub struct ImportOpts { pub online: bool, pub martial_path: Option<String>, pub stash: bool }
pub fn import_save(save: &Value, opts: &ImportOpts) -> Result<Imported, ImportFault>;
pub struct Imported { pub build: Build, pub report: ImportReport }
pub struct ImportReport { pub dropped: Vec<String>, pub warnings: Vec<String>, pub pieces: usize }
```

The import is read-only and one-way. It calls `save::character_from_save` (the CLI's own normalization), lifts
each worn record into an `ItemSpec` with `origin: Imported`, and drops the document. **Parity is the
acceptance test:** the priced card and scenario of `import(save)` equal `character_from_save(save)` priced at the
theory scenario, for the fixture shapes (offline `items[].equipSlot`, live `equipSlots`, sword-and-shield). A
piece the strict builder would refuse still imports and prices, with a warning. `ImportReport::dropped` names
what the build cannot carry: active effects (the build prices the permanent character, Q3), spells, the unworn
bag unless `stash`, the carried `_mods` (re-folded from gear), item fields no battle reads, slot/file metadata,
the Firmament when the save has no allocation (`Sky::Unknown`), Renown, imprints a worn weapon names, and the
game build (set to the default). `ImportReport::warnings` notes a re-folded `_mods` that differs from the save
(with the differing keys), and a piece whose rarity the save omitted (inferred from its affix count).

**The imported build's name is empty.** A save's character name does not travel with the typed build — the user
types one if they want it — so a share code made from an import carries no one else's name.

The hand layout follows what is worn: an off-hand *weapon* (`group == "Weapons"`, the same test
`character_from_save` uses for `offWeapon`) prices as `Hands::Dual`; a shield or other left-hand piece keeps
`Hands::Main`, so a sword-and-shield save prices exactly like the CLI default.

## 8. Sidebar in the report

`evaluate` already fills `Report.sidebar` from the build's typed vitals (`sidebar::vitals`,
`firmament_layer`, `armor_display`); `tests/report_sidebar.rs` proves the report's `SidebarBlock` reproduces the
`sidebar` module's own composition, and that `spell_points_from_career` answers `Unknown` for an unknown
Spell-Points bitfield (never a zero).

## 9. Background adapters (`dfo_core::adapters`)

```rust
marginals(&Build, &Spellbook) -> Result<Value, Fault>;
rank_weapons(&Build, top: f64, &Spellbook) -> Result<Value, Fault>;
rank_all(&Build, &Value, &mut maxprofile::Profiles) -> Result<Value, Fault>;
plan_enchants_with(&Build, &Value, &mut maxprofile::Profiles) -> Result<Value, Fault>;
legal_gear(&Build, &Value, &mut maxprofile::Profiles) -> Result<Value, Fault>;
shortlist_loadouts(&Build, &ShortlistOpts, &Spellbook) -> Result<Value, Fault>;
pub fn planner_opts(&Build, &Value) -> Value; // the options an adapter derives, with the caller's knobs on top
```

Each adapter derives the planner's own options from the build — the main-hand weapon template, the scenario's
target and game build — with the caller's knobs laid on top (`planner_opts`), validates first (`Prepared::new`),
then calls the existing planner inside `fault::guard`, so a planner panic is a `Fault::Core` the caller drops
its state for. A build equal to the CLI's character yields the CLI's numbers, and a changed build changes the
result (`tests/adapters.rs`). These are the SLOW tier: the design puts them behind an explicit "Run", never on
the edit path.

## Decisions this layer follows

The owner's answers from the design's open questions are in force: `career: Option<CareerRecord>` defaults to
the theory record (Q1); active effects are excluded on import (Q3); a stash is file-only (Q4); no compression
in v1, the flag bit reserved (Q5); `Hands` stays explicit (Q6); an imported piece warns where a Minted one is
refused (Q7); an unknown figure is a caveat, never a zero (Q8); sampled runs use fixed seeds at 1,000 trials
(Q9); shown numbers are to 1 decimal place and the core version and MANIFEST digest ride along (Q10).

## What is not here yet

The optional slice 11 CLI hooks (`--build-file` / `--share-code` on `dfo-forge build`). `Sampled` is reserved
in `Options` but no sampled metric is priced by this layer.
