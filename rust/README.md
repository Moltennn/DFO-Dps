# dfo-core (Rust), milestones R1 and R2

The everyday command is the Rust CLI: `cargo install --locked --path rust/dfo-cli` installs `dfo-forge` (the product is
DFO Forge; the crate is `dfo-cli`). `./dfo-forge` in the repository root builds it with `cargo build --release` when
needed and runs it. The JS CLI (`node bin/dfo-dps.js`) was the differential test reference while it existed; the tests
now replay committed answers instead (`DFO_ORACLE` unset, and `rust/tests/frozen/oracle/` for the dfo-core oracles), so
running the suite needs no Node. Section "R8" below lists the known differences from the JS CLI.

## The Forge API (`forge`, `forge_gear`)

`dfo_core::forge` is the GUI-facing surface described in `rust/FORGE-API.md`: the Firmament previews, application and
save decode, and (from `forge_gear`) `build_item` and `preview_equip_main_hand`. Nothing there is a second reading of a
rule: the line budget is `gear_profile::validate_plan`, the condition `durability::mint_condition`, the hand law
`gear::can_hold_main_hand`, the leavers `gear::leavers_for`, and the resulting character `src/save.js`'s own reads
rebuilt by `save::rebuild_mods` / `save::rebuild_enchant_mods`. The item builder answers the game's mint for a legal
spec field for field (minus the trade `value`). The wear preview answers a NEW character and the displaced pieces, and
keeps every `_mods` channel the character already carried (the gear fold is a delta, like the game's re-fold on an
equip change). Parity: `tools/rust-forge-vectors.mjs` and `tools/rust-forge-gear-vectors.mjs` write `forge.txt` and
`forge_gear.txt` from the real engine, replayed by `tests/forge.rs` and `tests/forge_gear.rs`.

`dfo_core::sidebar` is the read-only half beside a build (FORGE-API.md section 7): the effective maximum Health and
Spell Points - the save's stored value, the online layer and the Firmament's share kept apart - and the worn armour by
body part. It reuses `save::live_stat`, `firmament_law::stat_def` and the vendored armour helpers; nothing there is a
second reading, and no input is mutated. `import_save(save, build)` reads the maxima and pools from the raw document and
the worn list from the `character_from_save`-normalized build (real saves carry `items[]`/`equipSlots`, not `worn`), then
neither input is needed again; a missing maximum is `Unknown`, never a normalized default, and an unknown term is never
turned into 0. The floor and the Firmament's share read the PERMANENT stats, as the vendor does. It is differentially
tested: `tests/sidebar.rs` replays `tests/sidebar_oracle.mjs`'s frozen answer over the public composition, and the
script's header lists what this repository cannot execute.

## R8: the CLI — `dfo-forge`

The installed command is `dfo-forge` (`cargo install --locked --path rust/dfo-cli`); the crate is `dfo-cli` in
`rust/dfo-cli`. It covers the JS `src/cli.js` `build` card, `saves` listing, `doctor` summary,
`rank` path, `compare` table, Combat Probe `probe` page, `graph` page, `src/report.js` `report` page, the
`src/firmament.js` `firmament` plans page, the `imprints` rankings page, the `enchant` weapon card, the
`enchant-plan`/`gear-plan` per-piece plan (single and `--all`), the `tradeoff` speed-vs-damage card, the singular `spell`
cards (rotation, `--list`, `--all-spells`), the plural `spells` spell ceiling page, the level-45 `theory` ceiling card,
the `weapons`/`skills` weapon ceiling page and the `loadout`/`real-dps` real-loadout report and shortlist, for the
level-45 theory character
or for an imported save.
It is a thin layer: the parser owns
argument text, the output formats
(`printBuild`'s card,
`printRank`'s table, `--json`'s summary
and `{ character, weapons, current }`, `doctor`'s plain lines, the two SVG pages, the report page, the firmament
plans page, the imprint card, the enchant card, the enchant plan cards and pages, the spell cards, the spell ceiling
page, the tradeoff card, the shortlist card and the real-loadout cards/page) and exit
codes; every number comes from `dfo_core`
(`theory_character`, `Profiles::legal_gear`, `reference_foe`/`boss_target`/`gate_target`/`encounter_target`,
`analyze`/`marginals`/`rank_affixes`/`rank_weapons`, `current_weapon_row`, `imprints::rank_all`,
`enchant_plan::plan_enchants`/`plan_matrix`,
`real_build::real_weapon_loadouts`, `loadout_shortlist::shortlist_loadouts`, `firmament::plan_build`/`plan_summary`,
`save::character_from_save`,
`save::live_stat`/`skill_value`/`skill_name`, `model_blow::weapon_of`). There is no second reading of a rule.

### Known differences from the JS CLI and model (as of the 23 Nov audit)

The JS CLI is the reference. Each item is either a deliberate refusal or a documented edge; the details are in the
bullets below and in the per-command notes.

- **Reports are create-only.** Every page command (`probe`, `graph`, `report`, `firmament`, `imprints`,
  `enchant-plan`/`gear-plan`, `spells`, `weapons`/`skills`, `loadout`/`real-dps`) uses `O_CREAT|O_EXCL`: an existing file
  is refused with exit 2 and left untouched. The JS `writeFileSync` truncates it.
- **Extra positionals are refused (exit 2), and so is a flag whose name the command would silently drop where the JS
  ignores it.** The JS ignores both. Many shared flags are accepted and ignored as in the JS (see "What does not run").
- **An invalid `--core`, `--target`, `--star-stat` or `--star-skill` is refused globally (exit 2),** even by a command
  that never reads it (`saves`, `doctor`); the JS validates them inside the branch that prices the scenario, so it exits
  0 there. The refusal is the same message the JS prints where it does validate; only error vs success differs.
- **`--data` is read only by `probe`, `spell` and `spells`.** Any other command refuses it by name; the JS ignores it there.
- **No Firmament disk cache.** The JS writes `.cache/firmament-plans.json` and prints `Firmament plans (N cached, M
  computed)`. This CLI prints the bare `Firmament plans` line; `--refresh` changes nothing.
- **Parser wording and `1e400`.** The save and config parser is `serde_json`, so a malformed document's message is not
  V8's. A number past f64 (`1e400`) is a parse error where `JSON.parse` gives `Infinity`. Exit codes match (see
  "The JSON parser" below).
- **The JSON decode (lossy UTF-8, repaired surrogate escapes).** Node reads a file as UTF-8 with replacement (an invalid
  byte is U+FFFD) and `JSON.parse` accepts a `\uXXXX` escape for an unpaired surrogate, keeping the lone unit. A
  `Value::Str` is valid Unicode, so `dfo-cli::js_json` does the same lossy decode and replaces an unpaired surrogate
  escape with U+FFFD before `serde_json` parses it. A valid pair (`\ud83d\ude00`) and an escaped backslash (`"\\ud800"`,
  the ten literal characters) are untouched. **Residual difference:** a name carrying a lone surrogate loads on both
  sides and moves no number, but the JS prints the raw unit where this CLI prints U+FFFD. `tests/save_text_edges.rs`
  pins both sides loading and every other byte matching.
- **A number past the f64 range is refused, not read as Infinity.** `JSON.parse` turns `1e400` into `Infinity`;
  `serde_json`'s number reader refuses it ("number out of range"), so `dfo-cli::js_json` refuses the whole document and
  reports a read error. Deliberate (fail closed on a number the port cannot represent, rather than invent an infinity):
  a save or capture carrying such a number loads on the JS side (as `Infinity`) and is refused here, and no real save has
  one. Pinned by the overflow case in `js_json::tests::the_streaming_visitor_answers_what_the_old_converter_did`.
- **A malformed record the JS throws on stays lenient.** The JS throws on some hand-edited records this port reads (for
  example `enchantments: [{ "effects": [null] }]`, whose `e.type` read throws, and a non-array `enchantments`, whose
  `.map` throws). The port skips the null entry and reads a non-array enchant list as absent, so it prints its card with
  exit 0 where the JS crashes. Deliberate: a save reader refusing a file the game's own loader tolerates would be the
  bug. Pinned by `tests/save_text_edges.rs::malformed_records_the_js_throws_on_stay_lenient`.
- **An inherited name in `--race`, `--passive` or `--swing` is refused (exit 2).** The JS tests those against a plain
  object, so `--race constructor`, `--passive constructor` and `--swing toString` pass its `if (!TABLE[name])` check (a
  built-in is truthy) and it prices a card reading a function; this CLI refuses all three by name, the same message an
  unknown value gets. Pinned by `tests/ported_cli_usage.rs::inherited_names_in_race_passive_and_swing_are_refused`.
- **A save whose `_mods` channel or `_enchantMods.skillMods` entry is not a number is refused by name (exit 2).** The
  model reads those entries as numbers; a STRING there makes the JS `+` concatenate (`_mods.skills["29"] = "15"` prints
  a skill line `"77015"`, `_mods.stats["agility"] = "5"` makes `liveStat` `110`) and a BOOLEAN is added as `1`/`0`. A
  `Value` read as a number gives NaN instead, so this port refuses the save with the offending field
  (`save::string_typed_mod`, called in `saves::load_save`, the one place a save becomes a document, so `doctor` and
  every card command get it). It checks only what the model actually reads: `_mods.skills` and `_enchantMods.skillMods`
  by key OR array index (skill ids), `_mods.stats`/`statMax` by key (a name), and NOT the save's own `_mods` when a live
  `equipSlots` table re-folds it. A boolean says so (true is 1). A deliberate difference pinned by
  `tests/save_text_edges.rs::a_non_number_mod_channel_is_refused_by_name` (the JS answers there; this CLI exits 2, and
  `doctor` prints one `save:` line).
- **An inherited name reads as absent, not a panic** (the GUI-facing core especially). A JS property read of a name the
  receiver inherits (`constructor`, `__proto__`, `toString`, ...) yields a built-in function or object, which a `Value`
  cannot hold. The port now reads an absent property / table entry, and `loot::power_of` an empty power record (every
  ported read of a power sees `undefined` on a function, so no number moves). Reachable from hand-edited save data (a
  weapon `templateIndex: "constructor"`, a `legendary: "constructor"`), where the JS prints its card and this port used to
  exit 1. `tests/save_text_edges.rs`/`tests/cli_hardening.rs` pin the card. Only the *label* differs where JS prints a
  function (`skillName("constructor")` is `"constructor"` here; the JS label is the function's text).
- **A NaN rank row's position is this port's, not V8's.** `rankWeapons` sorts on `b.cappedDps - a.cappedDps || b.dps -
  a.dps`; a row with a NaN `cappedDps`/`dps` (a crafted character whose NaN reaches a card field) makes that comparator
  non-transitive, so V8's own order among the NaN rows is implementation-defined and Rust's `sort_by` panicked on it. The
  port sorts the finite rows stably into the slots they held and leaves each NaN row in its generated position: the finite
  rows are JS's exact order, the NaN rows' positions are the residual. It cannot panic. (A save's string `_mods.skills`
  entry no longer reaches it: that save is refused by field name, see the `_mods` bullet above.)
- **A field-type magnitude follows the JS chain exactly.** `cws::roll_magnitude` returns a `Value`: `?? 0` reads the raw
  field, every `+` is an ECMAScript `+` (so `{10, "20"}` is the number 105, and `{"10", 20}` is the STRING `"1050"`), and
  `-`/`*`/`/` coerce. The CWS landing's own fields are numbers in the port, so `roll_magnitude_num` reads a string
  magnitude through its number (1050); the JS leaves `resolveCwsCast(...).damage` a string in that all-string case, which
  only a synthetic spellbook record can produce. Every numeric case is exact (`fight.txt` crosses it).
- **A hand-built Firmament plan reads its `totals` and pays the prices only when they ARE the tree's.** In JS the price
  table rides `plan.totals` as a hidden `PRICES` symbol that only `treeStats` attaches, so a plain `{weaponDmg: 34}`
  literal caps at 30 with no price, while a planner plan's totals (which ARE `treeStats(tree)`) pay it. The port
  re-derives the prices whenever the entries equal `treeStats(plan.tree)`; a copied planner totals object that kept the
  entries but lost the symbol (no `Value` can carry a symbol) would pay prices the JS copy does not - the one residual.
  An empty `totals: {}` adds nothing on both sides.

- **Number grouping is en-US, pinned.** `grouped_number` always groups with commas; the JS `toLocaleString()` follows the
  host locale. A non-finite value prints Intl's own words (`∞`, `-∞`, `NaN`), never a grouped "In,fin,ity".
- **A `save` argument is resolved like `path.resolve`.** `.` components and `..` segments are folded lexically (Node does
  not touch the filesystem), so `--save ./Saves/SAVE1/..` and a path with a `..` find the same folder the JS does.
- **Page escaping beyond the probe.** `spells` escapes a spell's own `name` (and the school label) where the JS inserts
  `sp.name` raw (`src/cli.js:1524`): a custom save spell's name is data, not markup. A safe name's page is byte-identical;
  a hostile name is shown as text. The other page writers (`report`, `firmament`, `probe`, `spells`, and the chart
  labels through `graph`) escape save/capture-derived text; `imprints`, `weapons`/`skills` and `loadout` insert only fixed
  world-data captions and computed rows.
- **Two-nullish DoT settings are "no element", not Fire.** A `continuousDamage` entry's `element`/`flag` go through the
  JS's own `=== 0..4` compares and `Number.isFinite(flag)` fallback (`src/cws.js:486-489`, `src/spells.js:285`); a nullish
  element matches no `spellHasFlags` arm (no Fire resistance, no race tolerance) and a nullish flag takes the element's
  own flag. `cws::dot_round` models a non-numeric value as NaN so `to_number`'s `null -> 0` cannot turn it into Fire.
- **A relay test event's `whole` defaults to true.** `flow.hit(t, { whole: outcome.whole, ... })` (`src/relayFight.js:352`,
  `src/flowState.js:24`) is a destructuring default, so a supplied event outcome with no `whole` key is a whole blow; the
  port now reads a nullish `whole` as true (only `false`/`null` is non-whole), as the JS does.
- **A break runs no visible Breaks payload here.** The only vendored `PAYLOAD.Breaks` arm is SoulBound's
  (`systems/enchantments.js:828-840`), whose body calls `ctx.spawnFoe` - a host seam the fight's synthetic owner does not
  carry (`src/durability.js` `makeOwner`), so the JS run is inert there too. The break itself (unequip, the `breaks`
  record, the survivor promotion) is modelled; a host that spawns a foe is outside these vectors.
- **The program name is `dfo-forge`.** The `doctor` pin line and the report footer say `dfo-forge`; the unrenamed JS
  reference says `dfo-dps`. The CLI tests normalise exactly that token (`common::product_name`) and compare every other
  byte; `tests/doctor.rs::the_program_name_normalisation_cannot_hide_another_difference` proves another difference still
  fails. The default report page name stays `dfo-dps-report.html` on both sides.
- **Probe page escaping.** The page escapes capture-derived text that the JS inserts raw. A safe capture's page is
  byte-identical.
- **`theory` on a reference foe is refused in text mode (exit 2).** `theory --target tough|soft|human` crashes the JS
  TEXT card on `r.health.toLocaleString()`; this CLI prints one message and exits 2 before any card. `--json` has no HP
  line, so the JS document builds there and this CLI prints the same document.
- **`--dual` with an off-hand template the game does not know prices the main hand alone.** `weaponOf(ch.offWeapon)` is
  null there, and the JS `paired_card` then reads `offWeapon.weight` off it and throws a `TypeError` (`src/model.js:1322`).
  This port treats the unknown off hand as no weapon and prices the main hand exactly as if `--dual` were absent, on
  both the pricing path (`analyze`) and the sampled-fight path (`simulate_fight`). Pinned by
  `dfo-core/tests/ported_theory.rs` and `ported_tiers.rs`.
- **A non-integer player count in a probe capture is the JS `RangeError` (exit 1).** The JS
  `Array(Math.max(0, count - known.length))` (`src/probe.js:65`) throws a `RangeError` for a fractional or NaN fill
  count; this port used to truncate it. It now follows the JS `Math.max` (a NaN count stays NaN, not 0) and raises the
  same `RangeError: Invalid array length`, pinned by `dfo-core/tests/probe.rs` (a NaN count is asserted on
  `fight_summary` directly, since `summarizeProbe` sanitises a NaN `players` to a default first).
- **Custom spell records in a save.** A save's `spells` entries are read as the JS reads them: a number is a stock
  index, and any other entry is kept whole (a shallow copy, `save.js:283`) and priced only when it has an `effects`
  array (`resolveSpells`, `spells.js:97-104`). Only `spell` and `spells` read them. Cast When Strikes never does: its
  rows price through the launcher's `SPELLS.STD` (`src/cws.js`), as in the JS.
- **Read-only saves.** There is no game-save writer. `import` is read-only and keeps no copy of the save bytes after
  the character is built.
- **The model targets build 0.1.14631, with the vendored cut selectable.** The default is build 0.1.14631 (the
  build the drift findings were audited against; that is not a claim of live-client parity);
  `--game-build 14512` is the vendored upstream `vendor/upstream/a3eb1605`, kept byte for byte. 0.1.14631 changed:
  - the weapon gear law: a flat add with uniform range `[floor(g/10), floor(g/5)]`, replacing `min(320, gear*0.44)%`;
  - the axe/blunt half line, which is removed;
  - a brand loot-power formula and a defender sigil set, which are added (the `brand` arm is modelled, the Gilded item
    that carries it and the defender set bonuses are not).
  Both the JS and the Rust port now default to 14631 and reach the cut only through an explicit `14512`.

- **`--game-build` (the shipped-build selector).** `--game-build <14512|14631>` selects the shipped build a weapon
  card or a planner's numbers are priced under; the default is `14631` (the audited build, not a live-parity claim),
  and `14512` is the vendored
  cut. It is refused by name on
  every command that prices neither a card nor a plan (`firmament`, `probe`, `spells`, `spell`, `saves`, `doctor`);
  the per-card commands (`build`, `objective`, `rank`, `report`, `compare`, `scale`, `tradeoff`, `theory`, `graph`,
  `enchant`) and the planners (`imprints`, `weapons`/`skills`, `enchant-plan`/`gear-plan`, `loadout`/`real-dps`) read
  it, and an unknown value is exit 2. `14631` changes:
  - the weapon gear law: a flat add on the roll, uniform on `[floor(s/10), floor(s/5)]`, replacing `min(320,
    gear*0.44)%`; the card enumerates every integer add, so a per-hit cap, a fight tier, a bow pull or the off hand's
    share sees the true spread (`model_blow::gear_blow_add`, `damage_model`);
  - the axe/blunt half line, which is removed: both share the sword's single climb term;
  - the `brand` loot power: `floor(flat x elementShare(target, power.element))` into the flat accumulator;
  - the theory cap sheet's gear row and its formula-cap row (`dfo_core::theory::theory_caps`,
    `gear_mastery_points`).
  - the legal-gear frontier's WINNER, because that frontier is a search over priced points: a flat add per weapon
    skill point against no mastery percent moves the best split (`250/370/25%` -> `350/252/38%` on the Dai-katana).
    The frontier cache keys on the build for this reason.
  `model_blow::game_build`/`game_build_name`/`game_build_one` normalise a value: only the exact string `14512` selects
  the cut, everything else is the live build. `CUT_GAME_BUILD` names the cut for the pre-flip wrappers (below).
  **Signature changes a GUI must adapt to** (they are NOT purely additive; see `FORGE-API.md` section 8):
  `real_build::real_weapon_loadouts(_with)` gained a required `game_build: &str`; `StageOpts` gained a `game_build`
  field whose `Default`/`..Default::default()` is now the LIVE build (was the cut); and
  `enchant_plan::apply_plan_dps`, `best_weapon_for_family(_with)` keep their old arities but are deliberately pinned
  to the cut, so a caller wanting current numbers must use `_at`/`_with_build`. The rest is additive:
  `Profiles::legal_gear`/`max_character`/`max_run` and `imprints::rank_*`, `enchant_plan::plan_*` read
  `opts.gameBuild`; `ShortlistOpts` gained `game_build`.
  `14631` behaviour rests on `dist:` evidence from the shipped build, cited in `CHANGELOG-MECHANICS.md`
  (GEAR-14631 / BRAND-14631) and in `test/build14631.test.js`; the Rust vectors only prove the port matches the JS
  (`tools/rust-blow-vectors.mjs` appends the `14631` cards last, so every earlier vector byte is unchanged). A
  real-save diff against the live client is not done: parity with the JS validates the port, not the game. The
  carried-chain ratio `e/(1+e+a)`, `duelGearAdd`, the `sigilDueling()` gate, the Gilded item that carries `brand` and
  the defender sigil set are unmodelled.
  Only a card built from a scenario that carries `gameBuild` moves - which now includes the planners: `src/maxprofile.js`,
  `src/imprints.js`, `src/enchantPlan.js` and `src/realBuild.js` (Rust `dfo_core::maxprofile`/`imprints`/`enchant_plan`/
  `real_build`) take the key from their caller, so `imprints`, `weapons`/`skills`, `enchant-plan`/`gear-plan`,
  `loadout`/`real-dps` are priced at the selected build too. Two consequences worth knowing: (a) the legal-gear
  frontier is a SEARCH over priced points, and either build's law can pick a different winner (`250/370/25%` ->
  `350/252/38%` on the Dai-katana), so the frontier cache keys on the build; (b) the historical command list grew from
  ten to seventeen readers, and `firmament`/`probe`/`spells`/`spell`/`saves`/`doctor` still refuse the flag by name.
  A hypothetical `--gear-lb` past V8's spread limit crashes the JS with a `RangeError` (exit 1); the port raises the
  same `RangeError` (`model_blow::JsRangeError`, `MAX_ENUMERATED_BLOWS`) instead of running to an OOM, so it prices
  exactly the cards the JS prices. A weapon `minDamage`/`maxDamage` (or a gear add) at or past 2^53 is a range an
  `x += 1` loop can never leave: the JS hangs there and the port refuses it first, raising the same
  `RangeError: Invalid array length` (`model_blow::check_stepped_range`) in `check_enumeration` and in
  `expected_capped` before either loop runs.

### Verification status

Figures as reported at the 23 Nov audit. The docs edit that adds this section ran no tests.

- **Rust tests:** 333 at the audit. `cargo xtask gate` is the count to quote: **1043 tests passed, 0 failed** (1
  ignored) over 138 suites at `086cb09`, with 1548 stored snapshot calls replayed and the frozen sample's 356,290 cases.
- **Real-save and capture diff:** 259 cases, 0 numeric differences from the JS.
- **Mutation backlog:**
  - `allowance`: 1 survivor, proven.
  - `gear`: 40 survivors, proven.
  - `target`: in progress.
  - Open: `mint`, `relay_claim`, `vendored`, `rng`, `round`, `damage`, `swing`, `boot`.
- **Not verified:**
  - the paperdoll `(100-av)/5` term;
  - `renownBonus`;
  - the respec preview;
  - Firmament allocations in real saves;
  - Windows and macOS paths;
  - the live-client Stage 3.9.

- **What runs.** `dfo-forge saves` (the `src/cli.js:934-939` table, newest first, `No saves found.` when empty),
  `dfo-forge doctor` (`src/cli.js:941-959`: the `SOURCE` pin, the save slots, then the imported character's label,
  ruleset, level/reflexes/mastery, weapon, live stats and weapon/crit skill; a missing or unreadable save is one
  `save: <message>` line and still exit 0), `dfo-forge build [--save ...] [--theory ...]`, text or `--json` (the JS
  `printBuild` card vs `summary()`; text is the default, as `build` is the default command),
  `dfo-forge rank [weapons] [--save ...] [--theory ...]`, text or `--json`, with the theory target remap (`armoured` is
  the gate for the theory character only; a save keeps it as the reference foe, `src/cli.js:505`),
  `dfo-forge compare ... --stat name=value [--weapon ...]` (`src/cli.js:2277-2304`, the four-column before/after table),
  `dfo-forge scale` (`src/cli.js:2128-2203`: one channel's `scaleRange` curve over a JSON copy of the character through
  `analyze`, text `printScale` or the `--json` rows, or `--all`'s current-to-cap summary; `--all --json` is refused as
  the JS does), `dfo-forge graph` (`src/cli.js:2057-2127`, one SVG line per `--series` over `--from`..`--to`), `dfo-forge report`
  (`src/cli.js:2263-2275`, the single-file `buildReport` page), `dfo-forge spells` (`src/cli.js:1480-1514`, the spell
  ceiling page), `dfo-forge spell` (`src/cli.js:1516-1599`, the rotation card, the resolved spellbook table and the
  `--all-spells` price table), `dfo-forge weapons`/`skills` (`src/cli.js:1601-1804`, the weapon ceiling page) and
  `dfo-forge loadout`/`real-dps` (`src/cli.js:961-1082`, the every-template report with its page, or the `--shortlist`
  sampled ranking card), plus every documented validation message of
  `validateFlags`, the `starOptions`/`--weapon` checks, and
  `--offline`/`--passive`/`--bare`/`--no-effects`/`--base-stats` on the imported character. `--json`/`--out` are
  refused per command as `checkOutputFlags` does (`doctor` and `saves` support neither; `report` writes a file but has no
  `--json`; `spell --list` has no `--json`, and the refusal names `spell --list`).
- **Read-only import.** `dfo-cli/src/saves.rs` owns the I/O half of `src/save.js`: `userDataDir`, `savesDir`,
  `listSaves` (folder names sorted, then a stable newest-first sort on `mtimeMs`), `resolveSave` (a path, a folder, a
  `SAVE<n>` slot or a number) and `loadSave`. The document is opened once for reading, parsed and dropped; the character
  is `dfo_core::save::character_from_save`, so the core keeps doing no file I/O and nothing writes, exports or retains
  a save (AGENTS.md rule 11).
- **The probe page.** `dfo-forge probe` reads a Combat Probe capture read-only, prints the JS card or `--json`, and
  writes the report page the JS does (`probe.html`, or `--out <file>`), assembled from the `src/graph.js` port in
  `src/graph.rs`. The write is create-only (`O_CREAT|O_EXCL`): an existing file is refused with exit 2 and left
  untouched - the capture, an unrelated save or report, a hard/symlink/dangling alias - where the JS `writeFileSync`
  truncates. Reports must target a new path; that is the one intentional CLI difference on this path. The page's other
  deviation is escaping capture-derived text the JS inserts raw; a safe capture's page is byte-identical.
- **The graph and report pages.** `dfo-forge graph` prices one `--series` channel over `--from`..`--to` and writes
  `graph.html` (or `--out`) from the `src/graph.js` port; `dfo-forge report` renders `src/report.js` `buildReport` at the
  scenario the other page commands share and writes `dfo-dps-report.html` (or `--out`). Both pages go through the
  same create-only writer as `probe` (`O_CREAT|O_EXCL`): an existing file is refused with exit 2 and left untouched,
  where the JS `writeFileSync` truncates. `report` inserts only what the JS escapes, so a safe page is byte-identical.
- **The firmament page.** `dfo-forge firmament [--build <id,...>] [--stars <n>] [--refresh] [--json] [--out <file>]`
  (`src/cli.js:1390-1441`) plans each preset at the purse through `dfo_core::firmament::plan_build`, prints the JS
  `Firmament plans` card (or its `{ build, name, start, startName, stars, budget, freeStars, keys, totals }` document),
  and writes `firmament.html` (or `--out`) from `src/firmament.rs`'s sections through the same create-only writer.
  One observable difference, documented in `src/main.rs`: the JS keeps a disk cache in `.cache/firmament-plans.json`
  and its first line reads `Firmament plans (N cached, M computed)`. This CLI keeps no disk cache - a plan is a pure function
  of build and purse - so it replans every run, `--refresh` changes nothing, and the line is the bare `Firmament plans`;
  the plans and page are byte-identical. `dfo-cli/tests/cli_firmament.rs` pins that against the JS CLI.
- **The imprints page.** `dfo-forge imprints [--family <key>] [--sort <boss|uncapped|conditional>] [--uncapped]
  [--cap-aware] [--vampire] [--firmament] [--json] [--out <file>]` (`src/cli.js:1219-1263`) ranks every Weapon
  Legendary's power on each family's best max-profile weapon through `dfo_core::imprints::rank_all`, prints the JS card
  (or the JS `--json` document), and writes `imprints.html` (or `--out`, renaming the `--out` default as `probe`/`graph`
  do) from `src/imprints.rs` through the same create-only writer. The order is the JS nested ternary: `--uncapped`,
  then `--cap-aware` (boss), then `--sort`; an unknown `--sort` is a global `validateFlags` refusal, an unknown
  `--family` is the JS stderr line and exit 2, and `--family ''` keeps every family (falsy in the JS `?`). No save is
  read. `dfo-cli/tests/cli_imprints.rs` pins the whole command against the JS CLI and `dfo-cli/tests/imprints.rs` the
  renderer.
- **The enchant card.** `dfo-forge enchant [--theory] [--save ...] [options] [--json]` (`src/cli.js:1449-1477`) prints the
  equipped weapon's enchantment rows and its Cast When Strikes price (the card is `src/enchant.rs` `enchant::text`, the
  `--json` object `enchant::document`; both are pure data in and strings out and are pinned by `tests/enchant.rs`). The
  procs come from `dfo_core::enchants::strike_enchantments` over the launcher's `SPELLS.STD` (`saves::load_spellbook`),
  the row names from the generated `ENCHANTMENT_TYPE_ID` reverse map, and the numbers from `analyze` at the branch's own
  target: a raw `--target armoured` is the Breach gate here even for a save (not the reference foe `target_of` prices),
  and the branch's `potency`/`pierce` rerun it. A character with no weapon prints the JS
  `No weapon equipped. Pass --weapon or load a save with a weapon.` line and exits 0, `--json` or not. No save is
  written. `dfo-cli/tests/cli_enchant.rs` pins the whole command against the JS CLI (theory variants, text and `--json`,
  a save with no weapon, an armed save with and without a book, a nonzero Cast When Strikes price over a synthetic temp
  `SPELLS.STD`, and the flag refusals).
- **The enchant plan.** `dfo-forge enchant-plan [--theory] [--weapon ...] [--shield <template|none|auto>] [--soul-gem]
  [--group <undead|daedra|humanoid|animal>] [--repairs <n>] [--regen <n>] [--uncapped | --cap-aware | --all] [--json]
  [--out <file>]`, with `gear-plan` as the same branch, plans the per-piece enchantment priority fill from
  `dfo_core::enchant_plan::plan_enchants` (and `plan_matrix` for `--all`) and renders it through `src/enchant_plan.rs`
  (pure data in and strings out, pinned by `tests/enchant_plan.rs`): the header, the separate weapon-imprint line, the
  per-piece budget table, the one-piece/stacks/weapon-only explanations and the three rating tables (`enchant_plan::text`),
  the same tables as markup (`page`), the JS `--json` object (`document`, the plan itself), and for `--all` the two
  matrices' summary tables with the canonical melee layout (`all_text`, `all_page`, `all_document`). The targets are the
  branch's own (`gate_target(45)` for the default cap-aware mode, `reference_foe(45, "tough")` for `--uncapped` with
  `forceSkills`); `--uncapped`/`--cap-aware` pick one mode, `--all` both. It writes `enchant-plan.html` (or
  `enchant-plans.html` for `--all`, or `--out`, through the same create-only writer) and prints the JS
  `enchant plan written:`/`enchant plans page written:` line, or the `--json` document (page still written). An unknown
  `--group` is the JS stderr line and exit 2; an unknown `--shield` is the global `validateFlags` refusal. No save is
  read or written. `dfo-cli/tests/cli_enchant_plan.rs` pins the command against the JS CLI (text, `--json` and page for
  both modes, a synthetic `SPELLS.STD`, the default output names, the alias parity, the refusals and the create-only
  writer with a hard link and a symlink).
- **The tradeoff card.** `dfo-forge tradeoff [--theory] [--save ...] [options] [--json]` (`src/cli.js:2204-2252`) prices
  `+5%` attack speed against `+5%` weapon damage over the Breach gate and five Curbing reference pools, then the top
  five weapons at the gate and at 1,000 HP, then the best weapon at twelve Curbing healths (the speed/damage crossover).
  The rows are `src/tradeoff.rs` `tradeoff::text`/`tradeoff::document` (pure data in and strings out, pinned by
  `tests/tradeoff.rs`); every number is the shared `analyze`/`gate_target`/`boss_target`/`rank_weapons`. The branch
  never resolves `--target` through `targetOf`: each pool's `scenarioOf(ch, values, traits, t)` is overwritten at
  `target`, `health` and `traits` (`:2218`), so `--target`/`--health`/`--armor` change no pool number, `--level` only
  moves the theory character, and `--blow-x`/`--players` move the gate's cap and pool. A save's `--weapon` override
  still rides the scenario. `dfo-cli/tests/cli_tradeoff.rs` pins the whole command against the JS CLI (theory text and
  `--json`, that override assertion, the shared scenario flags, an offline save, a live save with and without a
  synthetic `SPELLS.STD`, and the refusals).
- **The singular `spell` cards.** `dfo-forge spell [--list | --all-spells | --spell <index|name>] [--theory]
  [--save ...] [--data <dir>] [--standard] [options] [--json]` (`src/cli.js:1516-1599`) prints one spell's rotation
  card, the resolved spellbook table (`--list`) or the priced table (`--all-spells`), text or `--json`, all rendered by
  `src/spell.rs` (pure data in and strings out, pinned by `tests/spell.rs`): the JS `characterLabel`, `cost` from
  `dfo_core::spells::spell_cost` and `damage` from `analyze_spell`, with the JS `fmt`/`fmt2`/`table`. The book is
  `standardSpells(values.data ?? undefined)` as the JS module cache exposes it at that point in the run, and
  `saves::standard_spells` reproduces that: `loadCharacter`'s `legalGear` and the pre-branch `analyze` call
  `standardSpells()` with no argument, so a resolvable launcher `config.json` -> `arena2Path` book - even one whose
  `SPELLS.STD` is missing - wins and `--data` is ignored; only when `arena2Dir()` is falsy does `--data` (or the empty
  book) decide. That is the JS behaviour, not a port choice: it is pinned in both arms by `tests/cli_spell.rs`.
  `resolveSpells(ch.spells, standard)` then takes the save's stock indices and custom records, and
  `pool = --standard ? every standard record : (known.length ? known : standard records)` as the JS does. `--theory`
  gets the branch's caster tweak (Destruction 200 and mastered, a pool, the name) inside the command, so a save is
  untouched. The empty pool prints the JS `No damaging spells in the spellbook. Pass --spell <index|name> or
  --standard.` line and exits 0 (the `priced` gate is `analyze_spell`'s damage and the debug-name filter, via
  `spell::price_pool`). The branches keep the JS ordinals: `--list` returns before `--all-spells`/`--spell`,
  `--all-spells` prints its table even under `--json` (that branch uses `console.log`, not `textOut`), and a `--standard`
  run with no priced record reproduces the JS destructuring crash (exit 1, message line only). `--json` with `--list` is
  refused by `checkOutputFlags` as `"spell --list"`. No save is written.
  `dfo-cli/tests/cli_spell.rs` pins the whole command against the JS CLI over synthetic stock data: explicit `--data`
  and the launcher fallback, the cache precedence with two identically indexed books, `--standard`, the rotation card
  and `--all-spells`, targets/level/potency/pierce/cast-speed/magicka/mana-limit/traits, `--spell` selection, the theory
  caster, a synthetic save whose `spells` mix stock indices and a custom record, the empty book (no config, a missing
  `--data`, a short `SPELLS.STD`, a debug-name-only book), and the refusals.
- **The plural `spells` page.** `dfo-forge spells [--theory] [--save ...] [--data <dir>] [options] [--json] [--out
  <file>]` (`src/cli.js:1480-1514`) prices every standard damage spell plus the save's custom records with
  `dfo_core::spells::spell_rotation` at the requested window, ranks them by window DPS, and writes the `DFO spell
  ceiling` page (`spells.html`, or `--out`, through the same create-only writer) from `src/spells_report.rs` (pure data
  in and HTML/JSON out, pinned by `tests/spells_report.rs`): two bar charts, the top-20 table and the subtitle
  (`src/cli.js:1497-1507`). The pool is the branch's own merge `[...standard.values(), ...known.filter((sp) =>
  !standard.has(sp.index))]` (`:1485`) - the book's order first, then only the save's custom records - not the singular
  `pool`; the `damage > 0` and debug-name filters are the branch's, and the empty list is the JS `No standard damage
  spells found. Check --data / ARENA2.` line (exit 0, no page, printed under `--json` too). `--list`/`--all-spells`/
  `--standard`/`--spell` are accepted and ignored exactly as this branch ignores them. The command prints the JS
  `spells page written:` line in text mode, or the ranked `--json` list (page still written). The theory caster tweak,
  the spellbook source/cache precedence and the `spellTarget`/`opts` records are shared with the singular command
  (`spell_target_and_opts`), not re-derived. No save is written.
  `dfo-cli/tests/cli_spells.rs` pins the command against the JS CLI over a synthetic `SPELLS.STD` and a synthetic save:
  the merged stock-plus-custom pool, the ranked text page and `--json` list across targets/levels/potency/pierce/
  cast-speed/mana-limit/seconds, the default page name, the empty book in text and `--json`, the create-only writer's
  refusal, and the refusals.
- **The launcher spellbook.** `saves::launcher_path` reads `config.json`'s `arena2Path` and `saves::launcher_book`
  opens `SPELLS.STD` read-only, handing the bytes to `dfo_core::spells::read_spells_std`/`spells_by_index_map`
  (`src/save.js:28-40`, `src/spells.js:72-93`); `saves::load_spellbook` is its `None`-to-empty-book form.
  `saves::standard_spells` also reproduces the JS module cache's precedence for `spell`/`spells` (`--data` only when the
  launcher has no usable config), and `saves::load_spellbook_from` is the same bounded read over an explicit directory.
  `build`, `rank`, `enchant`, `tradeoff`, `spell` and `spells` use that book (or the cached one) for Cast When Strikes
  and spell prices, so a save's spells price as the JS does; so do `scale`, `graph`, `report`, `compare`, `objective`,
  `imprints`, `enchant-plan`, `theory`, `loadout` and `weapons` wherever they price a proc (every command that builds a
  character runs the same book load). A missing/malformed config, a falsy `arena2Path` and a
  missing or unreadable file each give the empty book, exactly the JS `try`/`catch` fallback; a truthy non-string
  `arena2Path` gives the empty book but still fills the cache, as the JS `path.join` throw does. The read is bounded at
  8 MiB (a port guard, not a JS behaviour). The core never reads a config or an ambient book.
- **Formatting.** The CLI's `fmt`/`fmt2`/`pc` reproduce JS `toFixed`/`String` (a rounded `-0` prints unsigned), and
  `table` measures widths in UTF-16 code units, as JS `length`/`padStart` do. `grouped_number` is fixed to en-US
  grouping: the JS `toLocaleString()` follows the host locale, so a non-en-US host would format its own way - a
  documented, deliberate limitation (no locale dependency is added).
- **What does not run, explicitly.** A flag that belongs to a DIFFERENT command fails with exit 2 instead of being
  accepted silently: `--encounter`/`--all-encounters`/`--shortlist` outside `loadout`/`real-dps`, `--from`/`--to`/`--step`
  outside `scale`/`graph`, `--build`/`--stars`/`--refresh` outside `firmament`, `--family`/`--sort` outside `imprints`,
  the `spell`/`spells`-only names, `--categories` outside `weapons`/`skills`, `--series` outside `graph`, `--data`
  outside `probe`/`spell`/`spells`, and the like (the full list is `check_output_flags`). An unknown command or option
  also exits 2, and extra positionals are refused (the JS ignores them). `--help` lists every command and flag.
  **Many other shared flags are accepted and ignored, exactly as the JS accepts and ignores them**: a scenario flag a
  branch never prices (`--pair`, `--dual`, `--spam`, `--stacks`, the sampled-objective flags, `--base-stats`, the
  star channels, `--objective` outside `objective`/`loadout --shortlist`, ...) builds the same card as without it, so a
  shared command line moves between commands as it does in the JS.
- **The JSON parser.** Discovery parses a user-supplied document, so the slice uses `serde_json` (`preserve_order` for
  object keys and `float_roundtrip` for decimal rounding). It is the parser the workbench import
  already uses; the writer is still `JSON.stringify(v, null, 2)` in this file. Two documented edges: a number too large
  for an f64 (`1e400`) is a parse error where `JSON.parse` gives `Infinity`, and a malformed document's message is
  `serde_json`'s, not V8's (both exit 2 for `build`/`rank`, one `save:` line and exit 0 for `doctor`).
- **Hostile input.** The save read is bounded at 64 MiB and the parser refuses a document past its nesting limit, so a
  runaway or crafted file is an ordinary error. `SaveInfo.txt` is optional: a missing or malformed one is ignored. An
  explicit `--save` path is resolved BEFORE the saves folder is listed, so a bad file elsewhere cannot stall it. Four
  crash paths have a guard instead of an OOM or a panic report: a `scale`/`graph` range whose `v + step` never
  advances (or asks for more than `MAX_SCALE_POINTS` points), a probe player group that is non-integer or past
  `MAX_PROBE_PLAYERS` filled players (both the JS `RangeError`, `Invalid array length`), a closed/full stdout (the JS
  keeps its exit status), and an argument with an invalid UTF-8 byte (the JS reads `argv` lossily). A panic the core
  raises for a corrupt save (a write onto a primitive) prints its one line and exits 1, the JS crash shape, never a
  panic report.
  Four more hand-made-record bounds, each with its own value in `FORGE-API.md` section 9: a save's Willpower sized an
  `enemyTypeBonusValues` allocation (`target::MAX_ENEMY_TYPE_BONUS`, and `rolls x bonuses` against
  `MAX_ENUMERATED_BLOWS`), a probe capture copied its chart per fight (`probe::MAX_PROBE_COPY_BYTES`), a sampled batch
  kept every row (the CLI flag's JS-shaped 1,000,000, the core's 100,000-trial batch ceiling, and
  `simulate_fight::MAX_BATCH_BLOWS` = 600,000,000 checked early against `trials x max-blows`), and a JSON
  document grew past its node budget (`js_json::MAX_JSON_NODES`, enforced while parsing). A parse deeper than
  `value::MAX_PARSE_DEPTH`, a trace past `simulate_fight::MAX_TRACE_ROWS` or a traced batch past
  `MAX_BATCH_TRACE_ROWS`, and more than `model_blow::MAX_ECHO_POWERS` echoes are refused the same way.
  `--out` refuses a path inside the game's data (`Saves/**` or the launcher's `config.json`; a page write is never a save
  editor), and control bytes a save or capture smuggles into a terminal card are shown as U+FFFD (`main`'s
  `for_terminal`).
  `dfo-cli/tests/cli_hardening.rs` pins all of them.
- **Differential.** `dfo-cli/tests/build.rs` spawns `node bin/dfo-dps.js build ...` and the Rust binary on the same
  arguments: stdout must match byte for byte for both the text card and `--json`, over theory and save-backed characters,
  the three allowance-note branches, the cap/ward/wrath/shield lines and the what-if tables; the Cast When Strikes cases
  write their own synthetic `SPELLS.STD` + `config.json` under a temp `DAGGER_USER_DATA` root (never the machine's real
  config or game files) and prove a nonzero proc, plus every empty-book fallback (missing/bad/array/null config,
  missing/numeric/object/empty/dangling `arena2Path`, missing file); an oversized file exercises the port's own read
  bound, not a JS-identical card. `dfo-cli/tests/rank.rs` does the same for
  `rank ... --theory` across targets, blade/race/gear/firmament flags and `--top`; usage cases must match stderr and
  exit 2. `dfo-cli/tests/saves.rs` covers `saves` and the save-backed `rank` over synthetic temp fixtures in the offline
  shape (`items[].equipSlot`) and the live shape (`equipSlots`, `_mods`, `_enchantMods`, affixes, enchantments and
  effects). `dfo-cli/tests/doctor.rs` covers `doctor` over the same fixtures: empty, missing/named-away, malformed (the
  parser's text differs, so that case compares the exit code and the `save: could not read <path>: ` prefix), array and
  `null` saves, the newest-first listing and `--offline`. `dfo-cli/tests/graph.rs` drives the shared `src/graph.js`
  port over synthetic charts, `dfo-cli/tests/cli_graph.rs` runs the whole `graph` command (text/`--json`, every
  `--series` kind, save-backed and theory characters, usage errors, default output name and the create-only writer), and
  `dfo-cli/tests/report.rs` compares `report::build_report` byte for byte with the real `src/report.js` (theory blade,
  classic core, bare fists and literal-marker fixtures); `dfo-cli/tests/cli_report.rs` runs the whole `report` command
  the same way `cli_graph.rs` does. `dfo-cli/tests/cli_scale.rs` runs the whole `scale` command against the JS: every
  `--stat`, `--skill` and `--gear-skill` curve over theory and both synthetic save shapes, the `--all` summary, the
  `--json` rows, and the usage refusals (no channel, an unknown attribute, two `--stat`s, an out-of-range skill id,
  `--all --json`, `--out`). `dfo-cli/tests/cli_firmament.rs` runs the whole `firmament` command against the JS: every
  preset and a small purse, no/empty/whitespace `--build`, the text card (after the JS cache parenthetical this CLI does
  not print), the `--json` document, the default output name, the usage refusals and the create-only writer.
  `dfo-cli/tests/cli_imprints.rs` runs the whole `imprints` command the same way: every family and one by `--family`,
  the `--uncapped`/`--cap-aware`/`--sort` precedence, `--firmament`/`--vampire`, the card, the `--json` document, the
  default output name, the usage refusals and the create-only writer. `dfo-cli/tests/cli_enchant.rs` runs the whole
  `enchant` command against the JS: the theory card and `--json` document across targets, potency/pierce/traits/core/
  level/weapon/blade/race, a save with no weapon (the JS line, exit 0), an armed save with an empty book and with a
  synthetic temp `SPELLS.STD` (a nonzero Cast When Strikes price), and the `--out`/`--data`/extra-positional refusals.
  `dfo-cli/tests/cli_tradeoff.rs` runs the whole `tradeoff` command against the JS the same way: theory text and
  `--json`, a direct check that `--target`/`--health`/`--armor` leave the pools byte-identical while `--blow-x` moves
  the gate cap, the shared scenario flags, an offline save, a live save with and without a synthetic `SPELLS.STD`, and
  the `--out`/`--target`/`--core`/`--sort`/`--swing`/`--traits`/extra-positional refusals.
  `dfo-cli/tests/cli_spell.rs` runs the whole `spell` command against the JS over a synthetic `SPELLS.STD` and a
  synthetic save: explicit `--data` and the launcher fallback, `--standard`, the scenario flags, the theory caster, the
  save's stock-plus-custom pool, `--spell` selection, the rotation and `--all-spells` cards and documents, the empty
  book, the JS crash on an unpriced `--standard` pool, and the `--json`/`--out`/flag refusals.
  `dfo-cli/tests/cli_spells.rs` runs the whole plural `spells` command the same way over a synthetic `SPELLS.STD` and a
  synthetic save: the merged pool, the ranked page and `--json` list, the scenario flags, the default page name, the
  empty book in text and `--json`, the create-only writer, and the refusals. `dfo-cli/tests/weapons.rs` runs the whole
  `weapons`/`skills` command against the JS the same way over its own empty temp root: both page variants, both aliases,
  `--firmament`/`--vampire`/`--race`/`--level`, text and `--json`, both default page names and the create-only writer.
- **The `theory` ceiling card.** `dfo-forge theory [options] [--json]` (`src/cli.js:1806-2054`) is the level-45
  long-blade ceiling card: the target/gear header, the five push stages, the `THEORY_CAPS` sheet, the attribute and
  skill/gear curves, the three Firmament tables, the legal gear frontier, the long-blade table and the result card,
  text or `--json`, all rendered by `src/theory.rs` (pure data in and strings out) from `dfo_core::theory`'s characters
  and the shared `analyze`/`Profiles`/`THEORY_CAPS`. The command always reads the theory character (the JS branch sets
  `values.theory = true` for `theory`) and prints the branch's `>38% damage` warning on stderr. One documented
  difference, a refusal rather than invented parity: a reference-foe target (`--target tough|soft|human`) crashes
  the JS TEXT card on `r.health.toLocaleString()`, so this CLI exits 2 with one message before printing any card;
  `--json` has no HP line, so the JS document builds and that mode is compared byte for byte.
  `--gear-lines`/`--line-points` are accepted (the JS prints its obsolete note on stderr and carries on; this CLI does
  the same for `theory` and refuses the pair by name elsewhere).
  A reference-foe target is refused in TEXT mode only: a non-boss card has no `health` line, and the JS text card
  crashes on it (`--target tough|soft|human`), so this CLI exits 2 with one message before printing any card; `--json`
  has no HP line, the JS document builds, and that mode is compared byte for byte.
  `dfo-cli/tests/cli_theory.rs` pins the whole command byte for byte against the JS CLI (default, `--json`, a boss
  target, the Firmament preset, explicit gear and damage, the `ARMOURED` spelling, the gate remap and the obsolete
  pair's stdout/stderr/exit 0); `tests/theory.rs`
  pins the stage overrides, the generated cap order and the reference-foe refusal without `node`.
  A missing `node` fails the tests rather than skipping them.
- **The `weapons`/`skills` ceiling page.** `dfo-forge weapons [--categories] [--firmament] [--vampire] [--race <name>]
  [--level <n>] [--json] [--out <file>]`, with `skills` as the same branch under its own default page name
  (`src/cli.js:1601-1804`), is the level-45 weapon ceiling. [`weapons::render`] (`rust/dfo-cli/src/weapons.rs`, pure
  data in and HTML/JSON out) prices every melee template and the ten dual pairs through `analyze` at the real Firmament
  trees (`dfo_core::real_build::apply_tree`), selects the rows, and writes `weapons.html` (`skills.html` for the alias,
  or `--out`, through the same create-only writer) and the `{ level, firmCharts, rows, cs }` document. `--categories`
  keeps one winner per weapon type per hand slot and the two relay sections; the default also draws one skill-scaling
  `lineChart` per weapon family and the Critical Strike curve from `dfo_core::maxprofile::Profiles::legal_gear` and
  `dfo_core::gear_profile::max_single_skill`. One branch behaviour is reproduced, not "fixed": the JS `makeMax` never
  passes `--level`, so the characters stay level 45 and `--level` moves only the reference foe and the Breach. The page
  is create-only (an existing file is refused and left untouched, where the JS truncates). No save is read.
  `dfo-cli/tests/weapons.rs` pins the whole command byte for byte against the JS CLI: both variants, both aliases,
  `--firmament`/`--vampire`/`--race`/`--level`, text and `--json`, both default page names, and the create-only refusal.
- **The `loadout`/`real-dps` report and shortlist.** `dfo-forge loadout [--uncapped | --cap-aware] [--encounter <id>]
  [--all-encounters] [--shortlist <K>] [--vampire] [sampling flags] [--json] [--out <file>]`, with `real-dps` as the
  same branch (`src/cli.js:961-1082`). Without `--shortlist` it prices every weapon template and hold configuration with
  `dfo_core::real_build::real_weapon_loadouts`, prints the two terminal cards ([`loadout::report_text`]), writes
  `loadouts.html` (or `--out`, through the same create-only writer) from [`loadout::report_page`], and prints the JS
  `loadout page written:` line in text mode or the row list (no `enchPlan`) with `--json`. The page's Shared enchant plan,
  Imprint ratings and Firmament plans tables come from the 1H row's own `enchPlan`, `dfo_core::imprints::rank_all({ sort:
  'uncapped' })` (first three rows per family), and `plan_build`/`plan_summary` per build. With `--shortlist <K>` it
  reranks the top K eligible loadouts through `dfo_core::loadout_shortlist::shortlist_loadouts`, prints the card
  ([`loadout::shortlist_text`]) or its `--json` document (with `detail` pruned unless `--samples`); a `RangeError`-shape
  guard (trial, seed, health, `K`) is exit 2, as `isUsageFailure` decides it for the JS. `--uncapped`/`--cap-aware` pick
  the modes, `--encounter`/`--all-encounters` the cap-aware bodies. The rows, rankings, ratings and plan table are the
  core's own (pinned by `dfo-core/tests/real_build.rs`); this module owns only the JS presentation, and
  `dfo-cli/tests/loadout.rs` pins the shortlist card and document.
  `dfo-cli/tests/cli_loadout.rs` pins the whole command byte for byte against the JS CLI (both aliases, both the card and
  the report, text and `--json`, `--samples`, every mode and content, the validations, the deliberate refusals and the
  create-only writer), over a temp `DAGGER_USER_DATA` root with no save and no `SPELLS.STD`.

Every command in the JS `COMMANDS` list is now ported. `src/graph.js` is ported (`src/graph.rs`) and
wired into `probe`, `graph`, `report`, `firmament`, `imprints`, `weapons`/`skills` and `loadout`/`real-dps`;
`src/report.js` is ported
(`src/report.rs`) and wired into `report`; `src/firmament.js`'s page is ported (`dfo-cli/src/firmament.rs`) and wired
into `firmament`;
`src/imprints.js`'s rows are `dfo_core::imprints`, rendered by `dfo-cli/src/imprints.rs` and wired into `imprints`;
`src/cli.js`'s `enchant` branch is rendered by `dfo-cli/src/enchant.rs` and wired into `enchant`; its `tradeoff` branch
is rendered by `dfo-cli/src/tradeoff.rs` and wired into `tradeoff`; its singular `spell` branch is rendered by
`dfo-cli/src/spell.rs` and wired into `spell` (the rotation card, `--list`, `--all-spells`, `--data`, the launcher lookup
and save pool included), its plural `spells` branch by `dfo-cli/src/spells_report.rs` and wired into `spells` (the
stock-plus-custom merge, the page and the `--json` list included), its `theory` branch by `dfo-cli/src/theory.rs`
and wired into `theory` (the header, the push stages, the caps, both curves, the Firmament and frontier tables, the
long-blade table, the result card and the `--json` document), its `weapons`/`skills` branch by
`dfo-cli/src/weapons.rs` and wired into `weapons` and `skills` (the melee and dual rows, the category selection, the
family and Critical Strike curves, the relay sections, the page and the `--json` document), and its `loadout`/`real-dps`
branch by `dfo-cli/src/loadout.rs`: the shortlist card and the default report page (`report_text`/`report_page`), their
`--json` documents and the row list, with the mode/content resolution in this file. `--json` with `spell --list`
is refused as the JS does. A save's custom records reach the same `resolve_spells` as above; `--data`'s book is `SPELLS.STD`
records only, read by `read_spells_std`, and nothing beyond the 89-byte record shape is parsed.

## R5c: theory builds, legal budgets, and imprint rankings

`theory` produces the ordered character records that `analyze` consumes. It
always applies the online save rules, even if the input has an `online` key.
`gear_profile` preserves the last plan at duplicate Pareto points and uses the
shipped Legendary registry (no runtime mod registration). `maxprofile::Profiles`
owns its evaluated-frontier cache, shares one explicit `Spellbook` for its
lifetime, and never shares results between callers. Its key uses the JS
template and shield coercions, including null and undefined sharing a key.
The real-build, enchant-plan and shortlist entry points have `_with` variants
that take a caller-owned `Profiles`, so one batch evaluates each weapon
template's frontier once (the JS `_frontiers` map is module-level); the plain
names build a fresh cache per call and are unchanged.
`imprints::power_dps` takes the original character and options explicitly to
replay JS's non-enumerable `base.with` method.

`tools/rust-planning-vectors.mjs` compares full ordered theory characters, gear
plans, max characters/runs, and imprint rows. The theory grid crosses eight
races, 17 sampled levels, and all 23 templates, varying the remaining options.
The budget grid crosses every
weapon with 35 skills and five shield configurations. The evaluated-frontier
grid covers the baseline scenarios for all 23 templates and all five
shield configurations; there are three result metrics per configuration. The
built-in imprint ranking domain is six families × two Firmament settings × two
vampire settings × three sort modes (72 rankings), plus custom-family probes.

## R7: relay fights and ranking

`relay_fight` reuses the ordinary attack scheduler and relay claim engine. Each
batch owns a tier cache keyed by health segment, hand and Flow stacks; explicit
CWS rolls and caller-owned carry markers bypass sharing. Rust's fixed `Spellbook`
cannot have an overridden map accessor. The `Value` codec does not represent
mutable JS `Map` remainders; the relay loop owns its own per-fight carry state.
Claim, attack and ward traces retain the JS wire-rounded amounts and event order.

`encounters`, `purse`, and `objectives` cover the three encounters and seven
ranking objectives. `loadoutShortlist` is ported in R5d stage 4 (`loadout_shortlist`; the
`realBuild`/`imprints` planners it needs are `real_build`/`imprints`). `tools/rust-relay-vectors.mjs` compares complete
results to JS, including 216 ten-seed configurations and scripted spell draws.

## R5d: The Firmament sky, its law and the tree planner (stage 1 of 5)

Ported: `firmament_law` (the channel readers), `firmament` (the build presets, the greedy 98-star walk and the
summary), `enchant_plan` (stage 2), `real_build` (stage 3) and `loadout_shortlist` (stage 4). R5d is complete.

### The vendor pin (FIRST, and it was missing)

`vendor/firmament` had no pinned hash anywhere. `tools/rust-data.mjs` now holds `FIRMAMENT_PINS` and throws when any of
the three files changes, before a single table is written. The sha256 values (recorded here, 2026-11-19):

| File | sha256 |
|---|---|
| `vendor/firmament/README.md` | `42e3897b55f85d1e723d06a9cb2fbc4f1a33eec400bb5d276989634df57d6413` |
| `vendor/firmament/firmamentLaw.js` | `1ae04bf3eb869c52a4d9bf96a7b39fca0afab3bb05f4b0b52e51451af5d4b073` |
| `vendor/firmament/firmamentTree.js` | `ea271b76b777ae41e007565ebf7e6c72444cc39689c8e63d56294ade623c6568` |

A change needs `FIRMAMENT_PINS` edited AND every Firmament vector regenerated: the sky is 518 stars, and a moved star
changes paths, scores and plans. Never copy these tables by hand.

### Files

- `generated/firmament.rs` (new, from `tools/rust-data.mjs`): `FIRM_NODES` (the Map's insertion order: key, kind, ring,
  sector, cluster, name, stats, text, x, y), `FIRM_ADJ` (each node's sorted neighbours), `FIRM_EDGES` (every line between
  two stars in the upstream array's insertion order, endpoints only: the page draws its lines in that order), `SIGNS`,
  `SERPENT`,
  `START_KEYS`, `ATTR_KEYS`, `STAT_DEF_ROWS` (every `statDef` key with its kind/max/min), `STAT_WORDS` (`statWords` for
  every integer in each channel's min..max, the only values a capped total can hold), `BUILDS` (a codec token: a plan
  echoes its build verbatim, field order included), `SLOT_NAMES`, `ARMOR`, `SHIELD_DEFAULT`, `JEWELRY`, `GROUP_PARAM`,
  `ONE_PIECE`, `STACKS`, `WEAPON_ONLY`, `SOUL_GEM_POINTS`, `FIRMAMENT_STARS` and `MAX_RUN_SCENARIO` (cut from
  `src/loadoutShortlist.js`, which does not export it). The enchant-plan constants are generated now so stage 2 does not
  have to re-cut them.
- `generated/enchant_data.rs` (extended): `ITEM_ENCHANTMENT_NAMES` and `ITEM_ENCHANTMENT_HIT_POINTS`, which
  `gearPieces`' `equipName` and `hitPointsOf` read (`?? 400` for a template with no hitPoints).
- `dfo-core/src/firmament_law.rs`: `stat_def`, `stat_words`, `is_price`, `is_start`, `sign_name`, `node`, `adj`,
  `node_keys`, `small_stats`, `tree_parts`, `stats_from_parts`, `tree_stats`, `effective_value`, `blow_pct`,
  `cast_cost_pct`, `attribute_values`, `skill_names`, `totals_from_value`, `channel`, and the typed `Tree`/`Totals`.
- `dfo-core/src/firmament.rs`: `builds`, `build_by_id`, `build_ids`, `plan_build`, `plan_from_tree`, `plan_key`,
  `plan_summary`, `node_value`, `plan_tree`, `tree_blow`.
- `tests/firmament.rs`: reads `tests/vectors/firmament.txt`; the table rows (`nodes`, `adj`, `signs`, `builds`,
  `statdefs`, `statKeys`, `constants`) pin the generated data to the vendored sky, and every other case is a whole
  ordered value compared through the codec.

### What is ported, and the JS semantics decided here

| Rust | JS |
|---|---|
| `firmament_law::stat_def`, `stat_words`, `is_price`, `is_start` | `firmamentLaw.js:192-269`, `:342`, `:504` |
| `firmament_law::small_stats` | `firmamentTree.js:977-992` |
| `firmament_law::tree_parts`, `stats_from_parts`, `tree_stats` | `firmamentLaw.js:506-560`, `firmament.js:204-217` |
| `firmament_law::effective_value`, `channel_score`, `score_tree` | `firmament.js:121-155` |
| `firmament_law::blow_pct`, `cast_cost_pct` | `firmamentLaw.js:299-334` |
| `firmament::plan_build`, `greedy`, `paths_from`, `path_for`, `off_stat`, `node_has_off`, `sector_allows` | `firmament.js:254-358` |
| `firmament::plan_from_tree`, `plan_key` | `firmament.js:310-325` |
| `firmament::plan_summary`, `node_value` | `firmament.js:361-414` |
| `firmament::builds`, `build_by_id`, `build_ids` | `firmament.js:36-115` |

- **`localeCompare`** (`firmament.js:397`): `rows.sort((a, b) => Math.abs(b.value) - Math.abs(a.value) ||
  a.key.localeCompare(b.key))`. Every key a row can carry is `blow`, `castCost`, an attribute, `pct.<attr>`, a
  `skill.*`/`skillPct.*` line, or a build channel that is also a total (`hp`, `weaponDmg`, `resist.fire`, ...). The
  generator builds that exact set and asserts `a.localeCompare(b)` has the same sign as byte order for every pair; the
  set is 135 ASCII-only channel names, so byte order is the same order. `planSummary` rows are sorted by the generated
  ASCII keys only (the JS never prints a non-ASCII key).
- **NaN comparators**: every sort in this stage is `b.x - a.x` (value/cost, absolutes, deltas). A NaN difference is
  JS's "equal", so the comparator falls to the next key or keeps insertion order. Rust `sort_by` is stable, so the port
  returns `Equal` on a NaN difference (never a comparison of the NaN). The probes at 0 and `Infinity` would otherwise
  expose a NaN.
- **`delete` on shared objects** (`firmament.js:294-297`): the JS rebuilds `gains`/`prices` by deleting every key and
  then `Object.assign`ing the winner's copies. The port owns its `Vec<(String, f64)>` pairs and simply replaces them
  with the winner's, which is the same value in the same key order (the winner's own order; the JS's `Object.assign`
  keeps the winner's insertion order too).
- **`PLAN_CACHE`**: `plan_build` memoises per process, as the JS does, but keys on the whole `(build, opts)` in the
  value codec rather than on the build id and purse, so two builds sharing an id or a new option never share a plan.
  It holds at most 128 plans; a new one then pushes one other out.
- **`FIRMAMENT_NODES`** is the constant 518 (the Map's size), and the `nodes` vector row is the whole sky, so a star
  added or removed fails the port.
- `planBuild`'s purse: `Math.max(0, Math.min(98, Math.trunc(Number(stars) || 0)))` where `Number(stars) || 0` turns NaN,
  both zeros and `''` into 0; the port does the same and the vectors cross `0, ±1, 0.5, 1.9, 2.5, 98.9, 1e9, ±Infinity,
  NaN, '98', 'x', null, undefined`.
- A plan's `stars` is a NUMBER in the JS (`plan.stars` is `chosen.length`, a number; `planFromTree` can set a string
  only if the caller passes one). The 2026-11-19 sweep caught the port returning 0 for every plan here (the `stars`
  field was left at `0.0` on the built plan): it is now the chosen count.
- `planSummary`'s `freeStars` uses `plan.starBudget ?? 98` (a JS `null`/`undefined`/missing key is 98, a `NaN` stays
  NaN); `planFromTree`'s `stars`/`starBudget` use `Number.isFinite` (so a string is not finite and takes the fallback).
- `node_value` omits `text` unless the star has one (the JS builds the field with `...(text ? { text } : {})`) and
  keeps `cluster: null` for the 505 stars without a cluster.

### Vectors (`tools/rust-firmament-vectors.mjs`, written `firmament.txt`)

| Family | Cases | What |
|---|---|---|
| `nodes`, `adj`, `signs`, `builds`, `statdefs`, `statKeys`, `constants` | 1 each | the whole generated tables, the JS as the oracle |
| `plan` | 528 | every build id x 23 purse edges (98, 0, 1, ±1, 0.5, 2.5, 98.9, 1e9, ±Infinity, NaN, '98', null, ...), every forced start x 4 purses, and 200 random (build, purse, start) draws |
| `summary` | 93 | every plan at the default and four purses, a single-star tree for 40 starts, and five hostile trees (`null` start, a dropped key, a repeated key, a start among the keys) |
| `fromtree` | 64 | each plan's own tree (with and without `starBudget`, and with a duplicate + a dropped key), at five purses |
| `key` | 15 | the plan key over the odd purse/start inputs |
| `blow` / `castcost` | 200 / 160 | every plan's totals through `blowPct`/`castCostPct` with a weapon, a school group, no groups, an unknown skill/group, an Archery blow |
| `effective` | 49 | every channel a build reads, plus a synthetic over-cap totals object |
| `statdef`, `words`, `isstart`, `buildbyid` | 122, ~4.5k, 133, 35 | the law alphabet: every channel definition, every integer in every channel's min..max as a word, every start key and near miss, every build id in every case form |

The floors in `tests/firmament.rs` are per family (500 plans, 4,000 words, ...), so a shrunken file fails rather than
passes. A missing file panics (never skips).

`node_modules`-free, deterministic: the fixed LCG (`makeLcg(0x5d2026)`) drives the random draws, and a second run is
byte-identical.

The two planner guards `offStat` and `nodeHasOff` are module-private in `src/firmament.js`; the generator cuts their exact
source text (the R1 method) so the `offstat`/`nodehasoff` families test the real guards, not a restatement. The same cut
gives `statsFromParts` for the `statsparts` family. `guardProbe`'s invariant assertions fail the generator if the sky's
percent totals or hp/mp small stats ever leave the ranges the equivalence notes below rely on.

### Mutation sweeps (seed 1, count 1000)

- `firmament_law.rs`: 74 mutants, 71 killed, 2 equivalent survivors (the two `price`-term signs of `castCostPct`; the
  generator asserts no star prices a `castCost` channel), 1 invalid (does not compile). Notes at the code.
- `firmament.rs`: 123 mutants, 106 killed, 14 equivalent survivors, 3 invalid. The survivors are: `TOL` 1e-9 -> 1e-8; the
  greedy/`planBuild` `TOL` boundary comparisons and `>`/`>=` swaps (the reachable scores are multiples of 0.15/75 and the
  purse count is exact); the `> 0` value guard on a star stat (no authored stat is 0); two `planSummary` guards
  (`skill_names` dedupe and the pct re-skip); and the `100`/`200` percent folds in `effectiveValue` (every `pct.*` total is
  a whole number <= 20). Each has a one-line `// mutation: equivalent - ...` proof at the mutated expression. The gate
  prints `FAIL` for equivalent survivors, by design.


### The enchant plan constants are cut, not hand-copied

`SLOT_NAMES`, `ARMOR`, `JEWELRY`, `GROUP_PARAM`, `ONE_PIECE`, `STACKS`, `WEAPON_ONLY`, `SHIELD_DEFAULT`, `SOUL_GEM_POINTS`
and `MAX_RUN_SCENARIO` are `cutLiteral`/`cutScalar` reads of the real source text (the R1 method): the generator throws if
the text moves or the name is not unique. They are generated now, unused, for stage 2.

## R5d stages 3 and 4: the real chain and the shortlist (DONE)

`src/realBuild.js` and `src/loadoutShortlist.js` are ported. No JS-only surface is left in R5d.

- `dfo-core/src/real_build.rs`: `apply_firmament`, `apply_tree`, `real_build_stages`, `real_template`,
  `real_weapon_loadouts`, `is_sampled_loadout`, and the option reader `StageOpts` (`from_value` takes the JS
  destructured defaults). `Stages` is the whole chain (the two characters, their two analyzed runs, and the imprint
  record), which is what `loadout_shortlist` reranks.
- `dfo-core/src/loadout_shortlist.rs`: `shortlist_loadouts` over `objectives::rank_builds`, with `ShortlistOpts`
  (the JS defaults: `objective` from the mode, `trials` = `MIN_STOCHASTIC_TRIALS`, `seed` = 0, `maxSeconds` = 900,
  `maxBlows` = 6000), `max_run_scenario()` (`MAX_RUN_SCENARIO` as the object the ranking takes) and
  `eligible_universe()` (the sorted, `isSampledLoadout`-filtered universe).
- `tests/real_build.rs` reads `tests/vectors/real_build.txt`.

### JS semantics decided here

- **`universeCache` is not ported.** A universe is a pure function of `(mode, vampire, encounter)`, so the caller owns
  the cache: `eligible_universe` returns a fresh sorted vector, and the CLI's cache-hit and cache-miss paths become the
  same code.
- **`run.with({imprint})` needs the character and the original scenario**, not the serialized `Analysis`; `Stages`
  therefore carries `ench_ch` and `ench_args` beside `ench_run`, and `best_imprint`/`real_template` price with
  `analyze_with` on those (the same call `imprints::power_dps` makes).
- **`bestImprint` returns the card figure of its winner** (`carded.cappedDps` / `carded.dps`), not the carried one; the
  carried figure is what the rows filter on. Mixing the two was a real bug the vectors caught (`stage` byte 6316).
- **A dual bow/fist row throws in the JS** (there is no off-hand item to copy), and `realWeaponLoadouts` never builds
  one; the vector generator mirrors that guard rather than pretending the shape exists.
- **The monster-kind filter** (`bane`/`sanctified`/`moon` imprints excluded) never changes a pick: the generator
  asserts that no monster-kind imprint is ever the best eligible one over all 12 family/mode combinations, so the
  filter is a guard with a proof behind it, not a ranking step.
- **The imprint sort is stable and first-wins**, but the passing rows already arrive in descending `dps` order; the
  generator asserts that (21 cases with 3 passing rows, 0 out of order) so the `sort`'s direction is unobservable and
  carries its own note.

### Vector sizing (generator stays under ~3 minutes)

`realBuildStages` costs 0.1-0.4 s and `shortlistLoadouts` 2-8 s, so these families are sized by wall clock:

| Family | Cases | Why |
|---|---|---|
| `stage` | 72 | 4 (mode, encounter) x 2 vampire x dual where the hold exists x 6 templates (one per family). A representative slice of the stage grid; the cost is the chain itself. |
| `loadouts` | 4 | 2 modes x 2 vampire, 31 rows each: the whole domain of `realWeaponLoadouts`. |
| `sampled` | 124 | every loadout row of those four universes: the whole domain of `isSampledLoadout`. |
| `apply` | 12 | both end templates of each of the 6 families: `applyFirmament`/`applyTree` over the whole family set. |
| `shortlist` | 7 | uncapped k = 1, 3, 5 and cap k = 1, 3, plus one call exercising the `seed` default and one the `maxSeconds` default (`maxBlows: 20` keeps them cheap). |
| `shortlist-err` | 17 | every validation arm, including the 2^53-1 / 2^53 safe-integer boundary and an absent `k`. |

`shortlist` (7 cases, ~40 s) dominates the ~90 s the planner families add to `node tools/rust-vectors.mjs`.

### Mutation sweeps (seed 1, one foreground run per file)

| File | Mutants | Killed | Survived | Invalid |
|---|---|---|---|---|
| `real_build.rs` | 38 | 28 | 10 | 0 |
| `loadout_shortlist.rs` | 39 | 39 | 0 | 0 |

Every survivor in `real_build.rs` carries its own `// mutation: equivalent - …` on the mutated line, each naming the
data fact and the probe that established it (attribute/skill values, passing-imprint margins, pair gaps, the written
condition). There are no module-level blanket notes and no note reasons from what the vectors happen to contain.

## R5d stage 2: the enchant plan (`src/enchantPlan.js`)

- `dfo-core/src/enchant_plan.rs`: `gear_pieces`, `plan_enchants`, `best_weapon_for_family`, `plan_matrix`,
  `effect_line`, plus the exposed pure pieces `strike_params`, `max_procs_of`, `count_input`,
  `select_weapon_candidates`, `skill_id_of_template`, `skill_ids_for_template`.
- `dfo-core/src/enchants.rs` (extended): `item_enchantment_name`, `item_enchantment_hit_points`,
  `enchantment_type_id`, `enchantment_name`, `default_param_of`, `enchantment_param_name` (the generator writes the
  (type, param) label table).
- `generated/firmament.rs` (extended): `ONE_PIECE`, `STACKS`, `WEAPON_ONLY` as codec tokens (the JS objects verbatim,
  authored field order); `generated/enchant_data.rs`: `ITEM_ENCHANTMENT_NAMES`, `ITEM_ENCHANTMENT_HIT_POINTS`,
  `ENCHANTMENT_TYPE_ID`, `ENCHANTMENT_PARAM_NAMES`.
- `tests/enchant_plan.rs` + `tools/rust-planner-vectors.mjs`, `enchant_plan.txt`.

### JS semantics decided here

- **`JSON.parse(JSON.stringify(ch))`** (:102, :106, :164): `analyze::json_clone`, with the same proof as R5b (plain
  finite records only).
- **`value / cost` sorts and `b.x - a.x` sorts**: a NaN difference is JS's "equal"; Rust's `sort_by` is stable, so the
  port returns `Equal` on a NaN difference. This is a real defect class — the first sweep caught the comparator
  direction inverted (`Less`/`Greater` swapped), which reordered every rating; fixed and the plans/ratings now match.
- **`effectLine`'s `toLocaleString()`**: en-US grouping (`1,830`), pinned by the vectors. The catalogue's costs are
  whole numbers; a fractional cost is printed with up to three fraction digits (a documented shortcut: none exists in
  the catalogue).
- **In-place passes**: the JS shares the piece objects (a shallow `slice()`), so the utility, skill and QoL passes edit
  the same rows the final plan reads. The port keeps one `Vec<Value>` of pieces and edits by index.
- **`Math.max(0, Math.trunc(Number(x) || 0))`** for `repairs`/`regen`; `skill == null` is `skillIdOf`; a `group` of
  `null`/`'none'` means no Potent Vs.
- **`selectWeaponCandidates`**: the exact DP over a snapshot per candidate (a state added this round is not extended
  again); the `0|0|0` seed; strict `>` on the final best (first wins a tie).

### Vectors (`enchant_plan.txt`, 2,952 lines)

| Family | Cases | Domain / why |
|---|---|---|
| `plan` | ~150 | whole plans: every template at shipped options, plus the option grid (soulGem, forceSkills, both targets, group, repairs/regen/skill/shield) and the matrix's own plan call per family. Domain 33,120; ~60 ms each, so sized by wall clock. |
| `gear` | 239 | every template x 10 shield forms + the refusals — the whole domain of `gearPieces` |
| `best` | 12 | 6 families x 2 targets — the whole domain |
| `matrix` | 5 | the option grid, each a whole 6-family matrix (~350 ms each) |
| `line` | ~1,830 | every effect of every plan (plus the grouping edges) |
| `select` | ~500 | `selectWeaponCandidates` over synthetic candidate lists (budget/proc-cap/row-cap/tie arms) |
| `maxprocs` / `count` | 117 / 28 | the two scalar coercions at their edges |
| `strike` / `consts` | 1 / 1 | the summary constants versus the source text |

`node_modules`-free and deterministic; the generator prints the counts. The generator asserts the equivalence notes'
premises (max rows per piece, no NaN plan total) and throws if they change.

### Mutation sweep (seed 1, count 1000)

`enchant_plan.rs`: 205 mutants, 133 killed, 71 equivalent survivors, 1 invalid. The survivors are the default-fallback
and unreachable arms (`?? 400`, `?? 0`, the comparator `> 0` zero checks, the `800`/`20`/`10` literals, the
`toLocaleString` exponent/fraction branches for inputs the catalogue never makes), each proved at a module-level
`// mutation: equivalent` note and by the generator's assertions. The first sweep found the comparator direction bug,
which is why the sweep is the acceptance test here.

## R6b: seeded ordinary fights

`simulate_fight` ports the ordinary scheduler and trial loop. `simulate_fights` owns
one tier cache per batch; standalone and `.with()` replays start fresh. Carry defaults
to on. `FightRolls` accepts explicit replacements for the CWS and condition streams.
Every call takes a `Spellbook`; nothing loads files or reads ambient randomness.
As elsewhere in the `Value` port, decoded records do not carry JS object identity.
Use equip slots to identify held entries in `worn`; arbitrary aliased object graphs
are not represented by the input codec.

`tools/rust-simulate-vectors.mjs` writes full JS rows and summaries for 216 ten-seed
batches, plus standalone, reordered and duplicate-seed batches, and scheduler and
summary edge probes. Float comparisons include signed zero and use IEEE bits.

## R6a: whole fights and Cast When Strikes

`fight` and `fight_relay` return the JS result records (including the full analysis snapshot and relay run).
The JS `.with(edit)` closures are explicit `fight_with` and `fight_relay_with` calls. Relay fights reuse
the existing allowance simulator and evaluate each claim at the current pool share.

`cws` takes the spellbook and roll stream explicitly. Casts and ticks take a mutable target and optional
mutable hurt sink. The sink gets metadata on DoT rounds only. Equipment overlay callers borrow the actual
worn entry for object identity, and supply an evaluated live magicka accessor if there is one. Condition
bills use the existing mutable durability owner and item, after the cast; no stochastic fight host is added here.

`tools/rust-fight-vectors.mjs` requires the real `SPELLS.STD` and compares full ordered results by f64 bits.
The fixture also includes narrowly constructed mixed spells and script overrides at individual roll indices.
Every replay checks the draw count, and every vector family has a minimum of 2,000 cases. The indexed probes
share identical inputs and expected results by reference; the generated fixture is still several hundred MB.

A Cargo workspace with one library crate, `dfo-core`: edition 2021, **no dependencies** (std only).
It is a bit-exact port of a few pure rule modules of the JS in `../src/`. The JS and the vendored
upstream (`../vendor/upstream/a3eb1605`) stay the source of truth; this crate changes no mechanic.
The `dfo-cli` crate in this workspace is the only consumer: it wires these modules into the CLI and the reports.

## Scope of R1

Pure functions and small state machines only: plain numbers in, numbers out, no `fs`, no clock,
no ambient randomness. Rounding is kept as the JS has it (`floor`/`trunc`/`fround`/half-to-even,
`Math.min/max` with JS NaN and `-0` behaviour, JS `%`). `f64` is the JS number.

| Module | JS source | Rust file |
|---|---|---|
| `round`: `unity_round`, `fround`, `trunc`, `floor`, JS `%`/`min`/`max`/clamp, `ToUint32`/`ToInt32`, `imul`, `Number(x)\|\|d` | `src/model.js:49-63` (+ the JS builtins the other modules use) | `dfo-core/src/round.rs` |
| `rng`: FNV-1a, SplitMix32, xoshiro128**, named streams, `float`/`int`, snapshot/restore, seed folding, validation | `src/rng.js:1-182` (all of it) | `dfo-core/src/rng.rs` |
| `damage`: `damage_modifier`, `pcaao_damage_modifier`, `apply_pct`, `carried_pct`, `carried_firmament`, `condition_multiplier` | `src/model.js:171-173`, `:182-184`, `:632-634`, `:642`, `:646`, `:651-674` | `dfo-core/src/damage.rs` |
| `allowance`: `ref_of`, `allowance_law`, `allowance_spec`, `claim_streams`, `simulate_allowance`, `steady_state`, `run_allowance` | `src/allowance.js:34-296` (whole file; it has no imports) | `dfo-core/src/allowance.rs` |
| `relay_claim`: the claim engine (constructor, `claim`, `summary`) | `src/relayClaim.js:29-283` | `dfo-core/src/relay_claim.rs` |

Boundaries with JS (also in the module docs): stream names are `&[u16]` (UTF-16 units, so lone
surrogates work); a JS value that is not a number is modelled as `NaN`; JS `TypeError`/`RangeError`
are `Result` errors; `perClaimAt` is a closure; counters are `u64`; `Rng::draws` is in creation
order (JS `draws()` is an object, so integer-like names such as `"10"` would sort first there).

### Not ported in R1, on purpose

- `swingFrameSeconds`, `swingHeft`, `swingHandling`, `classicStrength`: moved to R2 (`swing.rs`, see
  the R2 section below).
- `rng.js` `_initialStateForTests` is ported as `rng::initial_state` (and tested through it);
  `fnv1a`/`splitmix32` are module-private in JS and are ported as pub helpers (checked through the
  initial states and against the public FNV-1a test vectors).
- Everything else in `src/` (target, model analysis, blow outcomes, cws, fight loops, relay fight,
  objectives, CLI, reports): see the plan below.

## Run

```
node tools/rust-vectors.mjs        # from the repository root: writes rust/tests/vectors/*.txt
                                    # (--only=round,rng limits families; --jobs=N sets how many run at once, default min(4, cores/2))
node tools/rust-data.mjs --check   # from the repository root: rust/dfo-core/src/generated is up to date
cd rust && cargo test
cd rust && cargo test -p dfo-cli    # the CLI differential; it spawns `node bin/dfo-dps.js` (needs the JS tree)
cd rust && cargo fmt --check
cd rust && cargo clippy --all-targets -- -D warnings
```

The vector tests **fail** (they never skip) if a vector file is missing, lacks its header, or has
fewer cases of a kind than a stated floor. The vector files are generated, about 7 MB, and not
committed (`rust/.gitignore`): run the generator first on a fresh checkout.

## Vectors: what is proven

`tools/rust-vectors.mjs` imports the real JS modules and writes one text file per module
(`round`, `rng`, `damage`, `allowance`, `relay_claim`, and from R2 `swing`). Format: one case per line, `kind token...`,
f64 as 16 hex digits of IEEE bits, integers decimal, `=>` between inputs and outputs; documented in
the generator's header. Output is deterministic (fixed local PRNG, no `Math.random`, no clock;
a second run is byte-identical, with any `--jobs`). Families are independent (each seeds its own
LCG and writes only its own files), so the default run is one child process per family.
`applyPct`, `carriedPct`, `carriedFirmament` are not exported by
`src/model.js`, so the generator cuts their exact source text out of the file and evaluates it
(it fails loudly if the text moves).

Proven, and only this: for the inputs in the vector files (seeded sweeps plus the hand-picked
edge cases listed in the generator) the Rust output equals the JS output bit for bit, NaN
compared as "both NaN" (JS NaN payloads are not meaningful). That covers ties at .5, `-0`,
`1e-9` boundary of `apply_pct`, values near 2^53, negative and limit seeds, multi-byte, astral and
lone-surrogate names, 0- and 64-unit names, 10 000-draw sequences, snapshot/restore traces,
shield/token/bucket/health clipping and kills in the claim engine, and a shield ending exactly on
a claim time (`simulate_shield_end`; the claim at the end is accepted, `t < shieldUntil`, as in
upstream `gateBrain.js:1308`; `src/allowance.js` was made strict on main and the port follows it).

Not proven: any input outside the vectors; the all-zero-state fix of `rng` (a fixed point no
(seed, name) is known to reach, so it is unreachable by vector); stream names that are not
valid Unicode inside `allowance` (names never reach a number); behaviour of the JS when given
non-number arguments (not representable).

## R2: data tables (done; the functions are still to port)

R2 adds the data the model reads and the first three functions that read it.

- `tools/rust-data.mjs` imports the real JS modules (the data modules of `src/` and the vendored
  tables that `src/*.js` import) and writes `rust/dfo-core/src/generated/*.rs`: one module per JS
  source, plus `mod.rs`, plus `mod_settings.rs`. Every file starts with `// generated by
  tools/rust-data.mjs - do not edit`. The generated files are committed; the generator is the only
  writer.
- `dfo-core/src/swing.rs`: `swing_frame_seconds` (`src/model.js:381-385`), `swing_heft`
  (`:388-393`), `swing_handling` (`:395-399`), `classic_strength` (`:179-181`, module-private in JS).
  `swing.rs` reads the tables through `crate::generated::data`.

### Regenerate, and `--check`

```
node tools/rust-data.mjs           # from the repository root: rewrites rust/dfo-core/src/generated/
node tools/rust-data.mjs --check   # regenerates in memory; exits 1 if a committed file is missing or
                                   # differs, or an unknown .rs file sits in that directory
```

`--check` prints the stale file names and the fix. Run it in CI or before a commit that touches
`src/data.js`, `src/enchantData.js`, or `vendor/upstream/a3eb1605`. The vendor hash check already
pins the vendored source; `--check` pins the Rust output to it.

### Type mapping (the generator's rule, applied to every table)

| JS | Rust |
|---|---|
| number | `f64` (every JS number is a double; ids too). Keys of an integer-keyed object are `i64`. |
| boolean / string | `bool` / `&'static str` (a lone surrogate is refused) |
| `null` / `undefined` in a slot | `Option<T>`, `T` from the other values in that slot |
| array of same-length arrays | `&'static [(T0, T1, ...)]` (one tuple per element, e.g. `CastWhenUsed`'s `[id, cost, label]`) |
| other array | `&'static [T]` |
| object with integer keys | `&'static [(i64, V)]` in JS key order (integer keys first, ascending) |
| object with identifier keys | a struct, one field per key (snake_case; `type` becomes `type_`) |
| object with other string keys | `&'static [(&'static str, V)]` in JS key order |
| `Map` | its `[key, value]` pairs, insertion order |
| function | dropped (a field, or a whole export); the generator prints the dropped names |

A slot holding two kinds of value is refused, with its path. Numbers print as float literals that
parse back to the same bits (JS shortest round-trip form; `NaN`, `Infinity`, `-0` spelled out).
Scalars are `pub const`; everything else is `pub static`. Each table has `#[rustfmt::skip]`, so
`cargo fmt --check` accepts the files as written; the generated module carries
`allow(clippy::approx_constant, clippy::excessive_precision)`.

### Table list: generated file and JS source

| Generated file | JS source (exports written; functions dropped) |
|---|---|
| `data.rs` | `src/data.js`: every non-function export (`SOURCE`, `SKILLS`, `SKILL_NAMES`, `RACES`, `RACE_NAMES`, `MATERIALS`, `WEAPON_MATERIAL_MODIFIER`, `WEAPON_TYPES`, `WEAPONS`, `SWING_MODS`, `SWINGS`, `STRUCK_BODY_PARTS`, `PCAAO_BODY_PARTS`, `BODY_PARTS`, the `SWING_*` scalars and `SWING_HANDLING`, `CLASSIC_UPDATE_INTERVAL`, the bow/gun/pistolet/thunderlock constants, the boss-trait constants, `BOSS_TRAITS`, `BOSS_TRAIT_TEXT`, `MARTIAL_PATHS`, the `GATE_*` constants, `RRI_WEAPON_DAMAGE`, `RRI_SPEED_REDUCTION_FACTOR`). Dropped: `thunderlockReloadSeconds`, `gateRefDps`, `gateHealth`, `gateHitCap`. |
| `enchant_data.rs` | `src/enchantData.js`: `PARAM_NONE`, `ENCHANTMENT_COSTS`, `ITEM_ENCHANTMENT_MAX`. Dropped: the functions (`itemTemplate` reads `vendor/enchanting/itemTemplates.json`, not ported). |
| `anims.rs` | `vendor/upstream/a3eb1605/src/characters/anims.js`: `DIRECTION_TO_STRIKE` |
| `weapon_states.rs` | `characters/weaponStates.js`: `SWING_FRAME_MAX`, `HIT_FRAME_MELEE`, `HIT_FRAME_BOW`, `BOW_DRAWN_HOLD_FRAME`, `CLICK_ATTACK_DIRECTIONS`, `MELEE_NUM_FRAMES` |
| `enemy_basics.rs` | `characters/enemy/enemyBasics.js`: `ENEMY_BASICS`, `VANILLA_ENEMY_BASICS` |
| `enemy_entity.rs` | `characters/enemy/enemyEntity.js`: `KNIGHT_CITYWATCH_ID` (a re-export) |
| `races.rs` | `systems/races.js`: `FACES_PER_RACE`, `RACES`, `RACE_KEYS`, `RACE_TEMPLATES` |
| `pcaao.rs` | `combat/pcaao.js`: `PCAAO_REDUCTION_ROWS`, `SILVER_DOUBLED_CAREERS` |
| `enemy_groups.rs` | `combat/enemyGroups.js`: `ENEMY_GROUPS` |
| `enemy_equipment.rs` | `combat/enemyEquipment.js`: `ARMOR_ENUM`, `ARMOR_MATERIAL`, `MATERIALS_BY_MODIFIER`, `WEAPONS_ENUM` (no `src/` file imports them) |
| `armor_materials.rs` | `systems/armorMaterials.js`: `SHIELD_PARTS` (a `Map`, written as pairs) |
| `boss_traits.rs` | `systems/bossTraits.js`: `ELEMENT_TRAITS`, `RESIST_SHARE`, `WEAPON_RESIST_SHARE` |
| `enchantments.rs` | `systems/enchantments.js`: `ENCHANTMENT_TYPES`, `LOW_DAMAGE_VS`, `POTENT_VS_DAMAGE` |
| `paperdoll.rs` | `characters/paperdoll/paperdoll.js`: `EQUIP_SLOTS` (`systems/equip.js` re-exports the same object; the generator checks identity) |
| `level_cap.rs` | `systems/levelCap.js`: `LEVEL_CAP` |
| `loot_rarity.rs` | `systems/loot/lootRarity.js`: `AFFIX_COUNTS`, `AFFIX_IDS`, `AFFIX_KINDS` (its function fields dropped), `AFFIX_RANGES` |
| `loot_powers.rs` | `systems/loot/lootPowers.js`: `POTENCY_CAP`, `SPELL_POWER_MOST` (re-exported from `powerBlows.js`) |
| `gate_boss.rs` | `world/gate/gateBoss.js`: `BOSS_ARMOR` |
| `bow_bloom.rs` | `combat/bowBloom.js`: `BOW_FAST` |
| `hands_law.rs` | `combat/twoHands/handsLaw.js`: `DUAL`, `OFF_HAND_BLOW` (`blowShare`, a function, dropped) |
| `mod_settings.rs` | `systems/modSettings.js`: `MOD_ENABLED_DEFAULTS`, the `Enabled` default of the three mods `src/target.js` reads (`pcaao`, `meanerMonsters`, `daggerfall-enemy-expansion`). Nothing else of `MOD_SETTINGS` is generated. |

### Not ported in R2

- Every function (see the next section). Only data is generated.
- `MOD_SETTINGS` beyond the three `Enabled` defaults; the vendor name constants `MEANER_MONSTERS_VENDOR` and `DEX_VENDOR` (names only, used as keys).
- `vendor/enchanting/itemTemplates.json` and `ITEM_TEMPLATES` (used by `enchantData.js` and by vendor modules, not by a generated table).
- Vendor data that `src/*.js` does not import (for example `ENEMY_NAMES` and the `ATTACKS_*` anim tables).
- The `CLASSIC_UPDATE_INTERVAL` of `characters/weaponStates.js` (it is the same value as the one in `data.js`, which is generated).

### Vendored functions still to port

Each entry lists the functions the `src/*.js` files import from one vendored module (every import
line of `grep -n "vendor/upstream" src/*.js` was read). Data symbols are in the table above.

- `characters/enemy/enemyBasics.js`: `enemyCareerIndex`, `enemyEntityType` (`src/target.js`)
- `characters/enemy/enemyEntity.js`: `skillsLevel` (`src/target.js`)
- `characters/meanerMonsters.js`: `applyMeanerMonsters` (`src/target.js`)
- `combat/pcaaoMeanerMonsters.js`: `meanerMonstersRow` (`src/target.js`)
- `systems/enemyExpansion/dexInstall.js`: `dexClassicRow`, `dexRead` (`src/target.js`)
- `systems/enemyExpansion/dexEquipment.js`: `createDexEquipmentAssigner` (`src/target.js`)
- `combat/enemyGroups.js`: `enemyEntityGroup` (`src/target.js`)
- `combat/formulas.js`: `careerAttackModifier`, `silverDoubles` (`src/target.js`)
- `systems/armorMaterials.js`: `isShieldTemplate`, `itemArmorValue` (`src/target.js`)
- `systems/equip.js`: `slotForBodyPart`, `armorBodyParts` (`src/target.js`); `lowerCondition` (`src/durability.js`)
- `combat/enemyEquipment.js`: `armorOfMaterial`, `enemyArmorValues`, `equipmentVariantFor`, `assignEnemyEquipment` (`src/target.js`)
- `systems/item/itemTemplates.js`: `conditionPercentage` (`src/target.js`, `src/model.js`, `src/durability.js`)
- `systems/loot/lootRarity.js`: `powerIdsOf`, `powerOf`, `allLegendaries`, `legendariesFor`, `skillKin`, `readLines`, `validAffix`, `gemLine`, `socketGems`, `socketsOf`, `socketMax`, `countedPieces` (`src/simulateFight.js`, `src/gearProfile.js`, `src/gearLines.js`, `src/blowOutcomes.js`, `src/cws.js`, `src/sockets.js`, `src/model.js`)
- `systems/loot/lootPowers.js`: `foeGroup` (`src/model.js`)
- `systems/absorption.js`: `tryAbsorption` (`src/cws.js`)
- `systems/spell/spellPower.js`: `fightingClimb` (`src/cws.js`)
- `combat/bowBloom.js`: `bowFastDamage` (`src/model.js`)
- `systems/enchantments.js`: `mobileAffinityMatches` (`src/model.js`)
- `systems/races.js`: `raceById`, `raceByKey` (`src/spells.js`)
- `combat/twoHands/handsLaw.js`: `strikeHandOf`, `offHandToHit`, `offHandBurden`, `offHandDamage`, `offHandHold` (`src/dualWield.js`)
- `systems/bossTraits.js`: `bossStrike`, `bossTraitsOf`, `relayBossTraits` (`src/bossTraits.js`)
- `characters/weaponStates.js`, `characters/paperdoll/paperdoll.js`, `systems/levelCap.js`, `combat/pcaao.js`, `systems/armorMaterials.js` (partly), `systems/modSettings.js`: data only (the table above)

## R3a: the pure half of `src/target.js` (done; the builders are R3b)

Written, not yet run in this session (the author had no shell): the lead runs the gates. The generated
files must be regenerated before `cargo` builds (see below).

### Files

- `dfo-core/src/target.rs`: the target as the hit path reads it. `Target`, `Live` (base stats, `activeEffects`,
  gear `_mods`), `Effect`, `Stat`, `Career`, `Item`, `Weapon`, `Attacker`; each struct field names its JS
  property. Functions are literal ports in JS order (table below).
- `dfo-core/src/vendored.rs`: the small vendored helpers that target.js calls, ported as functions (table below).
- `tests/target.rs` with `tests/common/mod.rs`: reads `tests/vectors/target.txt`.
- Generated tables (`tools/rust-data.mjs`; the generator is the only writer):
  - new `formulas.rs` (`GROUP_BITS`, formulas.js:178);
  - new `equip.rs`: `SLOT_FOR_BODY_PART` (probed from the exported `slotForBodyPart` over the Map's keys 0..6,
    equip.js:496; the Map is the inverse of the module-private `SLOT_BODY_PART`), and `EQUIP_SLOT_NAMES` (the
    paperdoll's names with their ids, so a SLOT_RULES name can be read);
  - new `equip_rules.rs`: `SLOT_RULES` (characters/equipRules.js:44);
  - `armor_materials.rs` gains `SHIELD_VALUES`, `BODY_PARTS`, `NUMBER_BODY_PARTS`, `ARMOR_MATERIAL` (exported),
    and `PLATE_ARMOR_VALUES` (module-private, cut from the source text, armorMaterials.js:52);
  - `enemy_groups.rs` gains `ENEMY_GROUP_BY_CAREER` (module-private, cut, enemyGroups.js:18-58);
  - `enemy_equipment.rs` gains `PIECE_BODY_PART` (enemyEquipment.js:74), `SHIELD_VALUE` and `SHIELD_PARTS`
    (enemyEquipment.js:83-89; the same values as armorMaterials' copies, kept as the vendored file's own).
  - Cut literals are read with the R1 method: the text from `const NAME = ` to its closing bracket, evaluated.
    The generator throws if the text moves or the name is not unique.

### Ported (Rust function: JS file:line)

| Rust | JS |
|---|---|
| `target::career_tolerance`, `element_share` | `src/target.js:94-111` (spellcast.js:61-68; loot power :164-167) |
| `target::live_stat` | `src/save.js:167-181` (with `NUM`, save.js:107) |
| `target::natural_damage_resistance` | `src/target.js:113-120` (pcaao.js:1594-1605, float32) |
| `target::enemy_type_group`, `attack_modifier_flags_of`, `enemy_type_bonus_range`, `enemy_type_bonus_value`, `enemy_type_bonus_values` | `src/target.js:128-169` |
| `target::is_skeletal_target`, `silver_applies`, `skeletal_silver_damage` | `src/target.js:178-193` |
| `target::monster_hide_damage`, `intrinsic_damage` | `src/target.js:200-250` (pcaao.js:1447-1471) |
| `target::armour_material_id`, `armour_condition_multiplier`, `armour_reduction`, `shield_reduction` | `src/target.js:272-323` |
| `target::struck_slot_item`, `left_hand_shield`, `has_worn_equipment` | `src/target.js:326-346` |
| `target::shield_block_chance`, `shield_beats_under_armour` | `src/target.js:352-402` |
| `target::target_part_outcomes`, `target_part_damage`, `target_expected_damage` | `src/target.js:416-475` |
| `target::body_part_weights` | `src/target.js:478-485` |
| `target::equip_armour` (pieces already minted) | `src/target.js:503-523` |
| `target::armour_piece_current` (the condition half of `armourPiece`) | `src/target.js:489-493` |

Vendored helpers (`vendored.rs`): `career_attack_modifier` (combat/formulas.js:191), `silver_doubles` (:468),
`enemy_entity_group` (combat/enemyGroups.js:69), `is_shield_template` (systems/armorMaterials.js:74),
`material_armor_value` (:53), `item_armor_value` (:114), `slot_for_body_part` (systems/equip.js:496),
`armor_body_parts` (:452), with `armorSlotRule` (equip.js:436), `condition_percentage`
(systems/item/itemTemplates.js:277), `enemy_entity_type` and `enemy_career_index` (characters/enemy/enemyBasics.js:108,
:117), `enemy_armor_values` (combat/enemyEquipment.js:298).

### Not ported (R3b)

- `gearEnemy` (target.js:555) and everything that builds a target: `mintRow`, `mintedBody`, `makeTarget`,
  `enemyTarget`, `standInTarget`, `careerIndexOf`, `isClassEnemyOf`, `wholeLevel`, `targetStats`, `skillsAtLevel`.
- `materialRequirementMultiplier` (target.js:574) and `targetGroupOf` (:595): after `gearEnemy` in the file.
- The item minter behind `armourPiece`: `armorOfMaterial` (combat/enemyEquipment.js:210) is
  `mintCondition(setItemFields(...))`, which reads the 288-template data (`itemTemplates.json`), the RRI and
  weapon tables and the value ladder. `armourPiece` is therefore ported only as its condition arithmetic
  (`armour_piece_current`); `equip_armour` takes pieces that are already items. The descriptor path of
  `equipArmour` (`piece?.group === 'Armor' ? piece : armourPiece(...)`) needs the minter and is R3b.
- The enemy equipment rolls: `rollEnemyEquipment`, `assignEnemyEquipment`, `equipmentVariantFor`
  (enemyEquipment.js), and `bootedEquipmentAssigner` (target.js:538).

### Registries and domains (decisions)

- Registries are modelled EMPTY. On the import path `src/target.js` reaches, nothing registers an answer:
  `registerEnemyGroup` is called only inside `installEnemyExpansion` (dexInstall.js:241), and nothing
  calls `registerSilverDoubleVeto`, `registerCustomArmorValue`, or the custom-enemy/custom-item registries
  at import. A mod that registers one would change the port; the port has no hook for it.
- `customItemClass` (rriItems.js:626) reads the built-in `RRI_CLASSES`, whose keys are 513..=526 only.
  `armorSlotRule` and `pieceBodyPart` therefore use the classic rule table for every template outside 513..=526.
  The general vectors stay outside that range; the `rri_class` family covers all 14 rows under every mix of the mod's
  switches (`Enabled`, `newWeapons`, `newArmor`), so the `group === 'Weapons'` arm is pinned, not just assumed.

### JS semantics decided here (review these)

- `undefined` vs `null`: `isClass` is `Option<bool>` because the JS tests `=== false`; `None` (undefined) and
  `Some(false)` differ, and `!!isClass` reads both as false. Other `?? x` reads treat `null` and `undefined` alike.
- An item is `Option<&Item>`: a JS `null` item is NOT the same as `{}` (`armourConditionMultiplier(null)` is 1,
  `armourConditionMultiplier({})` with `sharpEdge` is 0.85).
- A career: `null` and an object without the flag bytes read identically in every function here, so the
  port takes `Career` (a default is the null career).
- A missing base stat is NaN in `Live::stats` (`NUM` reads it as 0), and a missing mod is 0 (`?? 0`).
- `Weapon.item_flags` is `weapon.item?.flags` flattened: the functions read nothing else of `item`.
- `Item.is_armor` is `group === 'Armor'`: every other group name compares unequal to it.
- `Effect::Other` covers every kind that reads no stat; `ended` is read for all kinds, as liveStat does.
- `element_share`'s element is lower-cased with Rust `to_lowercase`; for the five names it equals JS
  `toLowerCase`. A prototype name (`constructor`, `__proto__`) is a truthy non-flag in JS and reads as 1, the same as a miss.
- `monster_hide_damage`'s `nat` is `Option`: `None` is the JS default parameter (`naturalDamageResistance(target)`).
- The `monsterHideDamage` switch: the JS `case 26` and the Daedra default both return `r(1)`; the port returns
  `1` for them without a separate arm (the result is the same multiplier).
- `target_expected_damage` returns `Option<f64>`: JS `null` (no part with a weight) is `None`.
- `body_part_weights`' `counts[part]++` is asserted to index 0..=6 (`debug_assert`); the data is.

### Not representable (the vectors never pass these)

A JS value that is not a number where a number is read (a string stat, a boolean flag byte, an array
where a number is read), a JS `null` for `nat` (JS would read it as 0; the port takes `None` as the default),
a `core` other than `'overhaul'` (any other string is the classic list; the vectors pass `overhaul`,
`struck` and `undef`), a `map` other than the four the vectors name, a lone surrogate in an element name,
and a `weights` value that is `null`.

### Vectors (`tools/rust-vectors.mjs`, `target.txt`)

- Targets come from the REAL builders: `enemyTarget` for every mobile id 0..=42 and the classes 128..=146 at
  player levels 1, 9 and 37 (refused rows are counted, not skipped silently), `standInTarget` (31, 36),
  `makeTarget` synthetic foes (with random stats, effects, `_mods`, careers, armour), and gear worn through the
  REAL `armourPiece` and `equipArmour`. Attackers are `makeTarget`-style records with random stats and
  effects. Each target and attacker is written once as a `tgt`/`atk` definition; cases refer to them by id.
- Ten families, each at least 2000 cases (the test asserts it): `career`, `natural`, `enemy_type`, `silver`,
  `hide`, `armour`, `shield`, `outcome`, `equip`, `scalar`. The generator prints the targets and the count of
  each kind. The floors are per family, so `body_part_weights` (three cases) counts toward `scalar`.
- `rri_class` (176 cases, its own floor): `customItemClass` for the 14 RRI rows 513..=526 plus misses (512, 527,
  102, 300, 0.5, NaN, Infinity, -0) under all eight mixes of the mod's switches, read through the real
  `setModSetting`; the shipped defaults are restored before the file is written. This is the family the
  `group === 'Weapons'` arm of `custom_item_class` needs: a weapon's switch must gate a weapon and an armour switch an
  armour, which the both-switches-on defaults cannot see.
- Damage grids include 0, -0, 1, fractions, 2.5/3.5/4.5 ties, huge values, 5e-324, 1e-9, NaN and infinities.
  Armour covers the templates 102..112 (plate, chain and leather rows, the shields, the cuirass, both pauldrons)
  against materials and conditions, with and without sharp edge. Shield rows cover block and no-block parts.
- Format: the `=>` token separates inputs from outputs (as in the other kinds); `-` is JS null/undefined
  for an opt; `ITEMOPT` is `0` or `1` and an ITEM; `WOPT` is `0` or `1` and four opts.

### Run (R3a)

```
node tools/rust-data.mjs            # REQUIRED first: writes formulas.rs, equip.rs, equip_rules.rs and the
                                    # extended armor_materials.rs, enemy_groups.rs, enemy_equipment.rs
node tools/rust-data.mjs --check
node tools/rust-vectors.mjs         # writes rust/tests/vectors/target.txt (and the other modules)
cd rust && cargo test && cargo fmt --check && cargo clippy --all-targets -- -D warnings
```

Until `node tools/rust-data.mjs` is run, the crate does not compile (the new generated modules are missing).

## R3b: the builders, gearEnemy and the enemy equipment (written; the lead runs the gates)

Written without a shell: the generator, the vectors and the crate are unrun. The gate order is in "Run (R3b)".

### Files

- `dfo-core/src/mint.rs`: `mint_row` (target.js:640), `make_target` (:713, `MakeFields`), `enemy_target` (:758, `EnemyOpts`),
  `stand_in_target` (:803), the private `minted_body` (:669), `skills_at_level` (enemyEntity.js:111-114 over every skill),
  `material_requirement_multiplier` (:574), `target_group_of` (:595), `enemy_row_of` (:607), `career_index_of` (:709),
  `is_class_enemy_of` (:710).
- `dfo-core/src/gear.rs`: `gear_enemy` (target.js:555), `assign_enemy_equipment` (enemyEquipment.js:228),
  `roll_enemy_equipment` (:238), `equipment_variant_for` (:397), `assign_rri_enemy_equipment` (rriEnemyEquipment.js:240,
  reached through the Enemy Expansion delegate, dexEquipment.js:104), `roll_enemy_weapon_poison` (poisons.js:250),
  `convert_orcish` (rriEnemyEquipment.js:434, private), the DEX copy's reads (`dex_class_table` dexEquipment.js:39,
  `dex_armour_template` :83), the equip table (characters/equipTable.js:33-129; systems/equip.js:404), `mint_armour`
  (target.js:489 `armourPiece` over `armorOfMaterial`, combat/enemyEquipment.js:210).
- `dfo-core/src/boot.rs`: `Boot` and `RriSwitches` (below).
- `dfo-core/src/rolls.rs`: the `Rolls` trait (`roll() -> f64`, one call per JS `rolls()`), and the blanket impl for closures.
- `dfo-core/src/vectors_canon.rs`: the token forms the vectors compare (`f`, `b`, `s`, `list`, `opt`, `join`).
- `dfo-core/src/vendored.rs` (extended): `CustomClass` and `custom_item_class` (rriItems.js:626), gate-aware
  `armor_body_parts_with`, `enemy_armor_values_with`, `piece_body_part` (enemyEquipment.js:290). The R3a names are
  wrappers with the RRI gate off, so the R3a vectors are unchanged.
- `dfo-core/src/target.rs` (extended): `Career` gains `weapon_armor_shields_bitfield` and `stats`; `Target` gains
  `has_career`, `mobile_type`, `affinity`, `group`, `skills`, `min_metal_to_hit`, `spare_gear`, `health`, `max_health`,
  `relay_body`, `level_source`, `basics`; `Effect::Other` gains `ended` (liveStat skips an ended effect of any kind,
  save.js:171). `equip_armour_with` takes the RRI gate. `math_round` moved to `round.rs` (pub).
- `dfo-core/src/round.rs`: `math_round` (JS `Math.round`: ties toward +Infinity, `-0` for `-0.5 <= x < 0`), with a
  `math_round` vector family and tests.
- `tests/maketarget.rs`: reads `tests/vectors/maketarget.txt`; `tests/round.rs` and `tests/target.rs` updated (R3a green).
- Generated (`tools/rust-data.mjs`; the generator is the only writer):
  - `mint_rows.rs`: `MINT_ROWS`, keyed `"<boot code>/<mobile id>"`, the row `mintRow` returns for every integer classic id
    (0..=42, 128..=146) under every boot code 0..7. `force`: every record field is an `Option`.
  - `dex_equipment.rs`: `DEX_EQUIPMENT_TABLE`, keyed `"<mudex 0|1>/<id>"`: the classic row's `equipmentTable` (dexRead).
  - `item_templates.rs`: `ITEM_TEMPLATE_FACTS` (hitPoints, variants) for the 288 DFU templates. Force: all Option.
  - `weapons.rs`: `WEAPON_MATERIALS`, `CONDITION_MULTIPLIERS_BY_MATERIAL`, `WEAPON_CONDITION_POOL` (weapons.js:90-123).
  - `rri_items.rs`: `RRI_CLASSES` (513..=526; `group`, `equip_slot`, `item_hands`), `RRI_CHAIN_FOLD` (a probe of each
    class's `onVariantSet`: the light set folds Chain to Leather with `message` 1), `RRI_ENABLED_DEFAULTS` (the four
    switches' shipped defaults, modSettings.js:1423-1523). Force: all Option.
  - `mobile_types.rs` (`MOBILE_TYPES`), `poisons.rs` (`POISON_START_VALUE`), `create_item_rows.rs` (the robes' indices),
    `equip_rules.rs` (now also `ITEM_GROUPS`, `WEAPON_HANDS`, `SHIELD_INDICES`).
  - `canon_rows.rs`: `canon_mint_row` and `canon_enemy_basics_row`, the token form of the two row records (generated
    from the same type tree as the tables, `canonStmt`/`recInto`; `#[rustfmt::skip]`).

### Ported functions and the JS they cite

| Rust | JS |
|---|---|
| `mint::mint_row` | `src/target.js:640-647` (the table is `mintRow` evaluated, see below) |
| `mint::make_target` | `src/target.js:713-742` |
| `mint::enemy_target` | `src/target.js:758-792` (`wholeLevel` :651, the override and `levelSource`) |
| `mint::stand_in_target` | `src/target.js:803-812` (the roll is `() => 0.5`, :804) |
| `mint::minted_body` | `src/target.js:669-707`, `characters/enemy/enemyEntity.js:160-233` (the level and the City Watch roll :207) |
| `mint::skills_at_level` | `enemyEntity.js:111-114`, `target.js:589-592` |
| `mint::material_requirement_multiplier` | `src/target.js:574-582` |
| `mint::target_group_of` | `src/target.js:595-603` |
| `mint::enemy_row_of` | `src/target.js:607` (the shipped table) |
| `mint::career_index_of`, `is_class_enemy_of` | `src/target.js:709-710` |
| `gear::gear_enemy` | `src/target.js:555-567` |
| `gear::assign_enemy_equipment`, `roll_enemy_equipment`, `equipment_variant_for` | `combat/enemyEquipment.js:228-276, :397-403` |
| `gear::assign_rri_enemy_equipment` and `assign_class` | `combat/rriEnemyEquipment.js:240-425` with `dexEquipment.js:94-99` |
| `gear::convert_orcish` | `combat/rriEnemyEquipment.js:434-466` (the armour and weapon materials; `items` not visited) |
| `gear::roll_enemy_weapon_poison` | `systems/poisons.js:250-263` |
| `gear::dex_class_table`, `dex_armour_template`, `class_by_name` | `systems/enemyExpansion/dexEquipment.js:31-90` |
| `gear::get_equip_slot`, `item_hands`, `wear_leavers`, `Table::first_slot` | `characters/equipTable.js:33-129`, `systems/equip.js:404-414` |
| `gear::mint_armour` | `src/target.js:489-494` over `combat/enemyEquipment.js:210`; the template by `itemTemplates.js:336-350` |
| `vendored::custom_item_class` | `systems/roleplayRealismItems/rriItems.js:626-631` |

### The mint row is generated, not re-run

`mintRow` reads the vendored CSV tables of Enemy Expansion (`dexRead`, the 50 mobile records and their lines) and applies
Meaner Monsters' and PCAAO's folded edits. The input domain is finite and vendored: every integer classic id under every
boot switch combination (8 codes). `tools/rust-data.mjs` evaluates the real `mintRow` over that domain (`buildMintRows`),
and the Rust looks the row up. So `dexRead`, `dexClassicRow`, `writeEnemyLine`, `applyMeanerMonsters`,
`pcaaoMeanerMonstersRow` and `DEX_VENDOR` are not ported; their output is. The generator throws if a row lacks
`minMetalToHit` (the body reads it, and a JS `undefined` there would differ). The DEX `equipmentTable` the copy reads per
mudex is generated the same way (`buildDexEquipment`).

### The boot (`Boot`)

`UPSTREAM_BOOT` (target.js:629) is the shipped boot: each mod's `Enabled` default (`shippedOn`, target.js:626), so `pcaao`,
`meanerMonsters` and `enemyExpansion` are all true (`systems/modSettings.js`). In the JS, a builder's `boot` argument is one
such set of mods, and `gearEnemy` reads the module-level `UPSTREAM_BOOT` (it has no boot argument). `Boot` replaces both:
three mod switches, the four RRI switches (`RRI_ENABLED_DEFAULTS`), and `bow_left_hand` (the settings read
`Enhancements.BowLeftHandWithSwitching`, default `False`, settingsDefaults.js:204). `Boot::code` is the row-table key.
No settings store or global is read by the port.

### Scripted rolls

Every JS `rolls` argument is an explicit input. The generator (`rollScript`) draws a script of 512 values from its PRNG
(with 0 and the largest double below 1 as edges), passes it to the JS, and writes the values the JS consumed, as f64
bits, before the `=>`. The Rust replays exactly those values through `Rolls` and asserts it drew the same number
(`rolls_done`). A case where the JS draws more or fewer than the port is a failure. An absent roll function (JS null) is
`-` (a third of the enemy cases); the City Watch knight then refuses unless `exactLevel`, as in the JS.

### gearEnemy under each boot

`gearEnemy` reads `UPSTREAM_BOOT`, so the generator loads one copy of `src/target.js` per boot code (`targetUnderBoot`): the
copy has the same source with every import rewritten to an absolute URL (so every vendored module is the same instance)
and the single `UPSTREAM_BOOT` line replaced by the boot under test. The copy is written to the OS temp directory and
removed after the import. Only that one line differs.

### Vectors: `tools/rust-vectors.mjs` writes `maketarget.txt`

Grammar (one case per line, `kind tokens... => output`; the output of a target, row or career is ONE token, its fields
joined by `,` for a target and `;` for a row; `!` is a JS RangeError, the refusal):

| Kind | Inputs | Output | Floor (cases) |
|---|---|---|---|
| `mint` | `F id`, `I code` | row token or `-` | `mint` 2000: 311 ids x 8 codes = 2488 |
| `make` | the fields in `makeTokens` order (see below) | target | `make` 2000: 2400 |
| `enemy` | `F id`, `I code`, `O playerLevel`, `O level`, career, `a` armorValues or `-`, `O health`, `O maxHealth`, `B exact`, ROLLS | target or `!` | with `stand`: `enemy` 2000: 3968 + 496 |
| `stand` | `F id`, `I code` | target or `!` | (counted with `enemy`) |
| `gear` | `F id`, `I code`, `O L` (the class's player level), `O PL` (gearEnemy's), career, ROLLS | target after gearEnemy, or `!` | `gear` 2000: 3968 |
| `mrm` | `O min`, `-` or `w O material`, `B soft` | `F` | `scalar` 2000: 1200+400+200+200+200 |
| `tgo`, `erow`, `cidx`, `iscl` | (see the generator) | `O` name, row, `F`, `B` | (counted with `scalar`) |
| `classic` | `F id`, `B isClass`, `O variant`, `F armor`, `F playerLevel`, ROLLS | GEAR_OUT | `classic` 2000: 2400 |
| `rri` | `F id`, `B isClass`, `O variant`, `F playerLevel`, `O level`, `F armor`, `B mudex`, `O team`, `O bitfield`, ROLLS | GEAR_OUT | `rri` 2000: 2400 |

ROLLS is `I n` then n f64 (the consumed values), or `K F I` (every roll is the f64 F, and I is how many the JS drew: the
constant-fill form of the boundary probes), or `-` (no roll function). GEAR_OUT is `right` (`-` or `W tmpl mat`),
`left` (`-`, `S tmpl` for a shield marker, or `W tmpl mat`), `I n` then n x `(F piece, F material, B shield)`, seven f64
armour values, and the poison (`O`). A career is `-` or `c` and fourteen opts (six flag bytes, eight stats). A make field
is `-` when the key is absent; `minMetalToHit` is `u` for a key present with `undefined`. The grammars the Rust reader
(`tests/maketarget.rs`) accepts are these, token for token.

The canonical target (`canonTarget` in the generator, `canon_target` in the test) is: `isPlayer`, `isClass`,
`careerIndex`, the career (or `-`), `level`, `combatLevel`, `mobileType`, `affinity`, `group`, the eight stats (a missing
one is NaN), `skills` (count, then id and value), `armorValues`, the worn items by slot id ascending (group Armor, template,
material, artifact, max and current condition), `minMetalToHit`, `spareGear`, `health`, `maxHealth`, `relayBody`,
`levelSource`, the effects (tag `M` disease/poison/artifact, `R` racialOverride, `F` fortify, `D` drain/transfer, `X`
other; `ended`; the payload), the eight `_mods` stats and eight `statMax` values (missing is 0), and the `basics` row.

### Not ported, and why (provably unreachable or unobservable on the target path)

- `dexRead`, `dexClassicRow`, the CSV readers, `writeEnemyLine`, `applyMeanerMonsters`, `pcaaoMeanerMonstersRow`: replaced by
  the generated mint rows and DEX tables (above). Their domain is finite and the generator covers all of it.
- `mintedBody` is private in the JS (reached only through `enemyTarget` and `standInTarget`), so the vectors test it through
  those.
- `markFound` (systems/item/foundMark.js): a mark on a piece, never read by a target field.
- The item names and values (`setItemFields`'s `name` and `value`, `itemBaseValue`): not on the target.
- A weapon's condition (`wornCondition` draws its roll, ported; the result is not read). The archer's arrow pile: its two
  draws are ported, the pile is in `items` and never worn. The loot `items` and `equipmentItems`.
- `getArmorTemplateIndex` and `RRI_READ` (rriEnemyEquipment.js:125, :227): the non-DEX reads. `gearEnemy` reaches the RRI
  arm only through the DEX delegate, so the copy's reads are the only ones on the path.
- The thunderlock, pistolet and hand-wrap rows of `getItemHands`: their templates are never minted by the enemy arms.
- `materialRequirementMultiplier`'s callers and the formula-override registry (`formulas.js` `formulaOverride`): empty on
  this path (no mod registers one; see the R3a registries section).

### The RRI class templates

The RRI rows 513..=526 are not registered in the port (the mod's ItemTemplates.json is not read), so `templateByIndex`
answers null for them and the minter gives `maxCondition` 0 (itemTemplates.js:340, `t?.hitPoints ?? 0`). `buildTemplateFacts`
asserts the null, so a registration would fail the generator instead of silently changing the port. The class's material
value is the armour ladder (`itemArmorValue`: `_customArmorValue` is never registered, armorMaterials.js:110-123).

### JS semantics decided here (review these)

- `gearEnemy` reads `UPSTREAM_BOOT`: the port takes the boot explicitly; the vectors cover all eight boots with module
  copies, so the module-level boot is exercised, not assumed.
- The DEX delegate answers first when Enemy Expansion is on (dexEquipment.js:104); it answers `null` (so ItemHelper's arm
  runs) only when `realisticEnemyEquipment` is off. The `mudex` it reads is `enemyExpansion && meanerMonsters` (target.js:539).
- `equipArmour` re-mints each armour piece from its template and material (target.js:507): a piece's condition is its
  maximum, and a Chain light piece is Leather with `message` 1 (the fold), so the target's material can differ from the arm's
  piece. `enemyArmorValues` reads the arm's own material. Both are ported.
- `enemyArmorValues` uses `itemArmorValue(a.item)` for an RRI piece; with no custom armour value registered that is the
  material ladder of the piece's material, equal to `materialArmorValue(a.material)` (the port uses the latter).
- `ARROW_TEMPLATE` is 131 (`systems/inventory.js:142`, `WEAPONS.Arrow`; `scenes/corpseMarker.js:29`), written as a Rust
  constant, not generated (`WEAPONS` in `data.js` is keyed by index). The vectors check it: only the arrow draws a roll.
- `getItemHands` reads the setting (`getBool`, default false); the port's `bow_left_hand` is false. The vectors do not vary
  it, so the `true` branch (LeftOnly bow) is unexercised by the vectors (a stated gap).
- `Math.random` defaults: every JS call in the path is passed its roll; no default is taken (checked by reading each call).
- `skillsLevel` (enemyEntity.js:111) is re-stated in `mint.rs` (`skills_at_level`), not imported, because it is a
  vendored helper that R3a did not port.
- `minMetalToHit`: the generator asserts every mint row has it, so a body always carries a number; `Target` keeps the
  `Option` so a JS `undefined` would still read as one.

### Boundary probes (R3b, second pass)

Mutation testing showed that the random sequences rarely land a roll in a threshold's narrow band (a chance of 5 with
the roll in [0.05, 0.06)). So each arm also runs with probes at the flip points of every threshold it tests.

For a decision `floor(r * N) < T` (a dice100 chance, N = 100) or `lo + floor(r * width)` (a range, N = width), the flip
points are the bucket starts `b(k)` = the least double r with `floor(r * N) >= k`. The generator (`bucketStart`,
`boundaryValues`, `indexValues`, tools/rust-vectors.mjs) takes for each threshold T the starts of buckets T-1, T, T+1
(so a +-1 change of T flips a probe), their predecessors (the just-below double), and the successor of each start.
Range widths N = 2..8 and 13 get every bucket start and predecessor; the material ladder gets the partial sums of
`MATERIALS_BY_MODIFIER` (N = 256).

Some branches are reachable only through a second roll that a constant fill cannot pass: the classic and RRI secondary
weapon (the first 50% test must fail and the second pass, and one constant does both), and the Dai-Katana's 90% re-roll
(after a range picks 123). For those bases the background is the first of 256 seeds whose run takes the branch
(`wantLeftWeapon`, `wantDaiKatana`), so the index probes overwrite a roll of that branch. The generator warns if no seed
does. The gear family cannot observe the secondary weapon (weapons are not on the target), so those are classic and RRI
only.

Two sequence kinds per base case:
- `K F I` (a constant fill): every roll is the value F, and I is how many the JS drew. One line per boundary value
  probes every decision of the base at once.
- `I n F*` with one index overwritten: a random sequence (seeded from the base's inputs) whose k-th roll is replaced by a
  boundary value, for the first 8 decisions of the bases marked `indexed`. This isolates a decision whose outcome a
  constant fill would mask (a branch the earlier decision skipped).

The bases (each a family of its own, under 10k lines each; the generator prints the counts):

| Kind | Bases | Lines per base |
|---|---|---|
| `bclassic` | 12 classic loadouts: a monster (variants null, 0, 1, 2; player level 1, 2, 9, 10, 11, 45), a class (variant 0 or 1 or 2), the city watch | ~240 constant; 8 x ~53 per indexed base |
| `brri` | 19 classes (variant 0, bitfield 0 or 256 for plate), 7 combat classes with variant 1, orcs/centaurs with their variants (Orcs convert), a monster with none | ~240; indexed for 4 |
| `borcish` | the four Orcs-team types (7 orc, 12 orc sergeant, 21 orc shaman, 24 orc warlord) at levels 1, 8, 9, 10, 45 (the Warlord 1, 5, 6, 9, 45) | ~200 constant per level; at level 9 every decision index (~20 x ~50) over an Ebony (Mithril for the Warlord) background the 80% test leaves unconverted; at level 45 the conversion roll's index alone over a Mithril background. The generator checks the last roll is the conversion roll (it flips at 0.80) |
| `bgear` | 19 classes (code 7, city watch level 9), 4 classes (code 5, DEX on and Meaner Monsters off), 7 monsters (career indices 0, 6, 7, 8, 12, 21, 24) | ~240; indexed for 4 |
| `benemy` | the City Watch knight (146) at player levels 1, 2, 9, 45, boots 0 and 7 | ~240 |
| `bpoison` | `rollEnemyWeaponPoison` (poisons.js:250) for mobs 0, 7, 8, 12, 21, 24, 135, 139, 141, 146 at player levels 1, 2, 9 | ~240 constant at levels 1 and 9; at level 9 also a PAIR per boundary value (the chance roll 0, which passes both the 5 and the 60 percent tests, then the value as the type roll) and the chance's index probes |

The poison roll is reached by the RRI arm only for monsters (a class never enters that branch), so the Assassin's 60
percent is probed through `bpoison` directly. The rolls of every base are the rolls the JS draws; the Rust replays them
and asserts it drew the same number.

Every threshold the arms test a roll against (JS line and the Rust function that ports it):

| Threshold | Where (JS / Rust) | Probed by |
|---|---|---|
| dice100 chance 0 (initial, variant null) | `enemyEquipment.js:246`, `gear.rs roll_enemy_equipment` | constants (0 edge), `bclassic` null variant |
| dice100 chance 50 (variant 0: weapon and shield chance, and the six pieces) | `enemyEquipment.js:248-273`, `roll_enemy_equipment` | constants (49, 50, 51 edges), `bclassic` |
| dice100 chance 75 (variant 1) | `enemyEquipment.js:261`, `roll_enemy_equipment` | constants (74, 75, 76), `bclassic` variant 1 |
| dice100 chance 90 (variant 2) | `enemyEquipment.js:262`, `roll_enemy_equipment` | constants (89, 90, 91), `bclassic` variant 2 |
| `range(Broadsword, Longsword)` width 3 | `enemyEquipment.js:247`, `range_incl` | N = 3 edges |
| `range(Buckler, Round_Shield)` width 2 | `enemyEquipment.js:249`, `range_incl` | N = 2 edges (prevDown of 0.5 moves the shield id) |
| `range(Dagger, Shortsword)` width 4 | `enemyEquipment.js:254`, `range_incl` | N = 4 edges |
| `range(Claymore, Battle Axe)` width 6 | `enemyEquipment.js:257`, `range_incl` | N = 6 edges |
| `floor(r x 256)` material bucket, clamp 256, ladder | `enemyEquipment.js:105-110`, `random_material` | N = 256 partial sums, `bclassic` |
| `levelModifier >= 0` (x2, else x4), `- 10` | `enemyEquipment.js:103-104`, `random_material` | `bclassic` player levels 9, 10 |
| `1 + floor(r x 100)`, `roll >= 70`, `roll >= 90` | `enemyEquipment.js:119-124`, `random_armor_material` | N = 100 edges (69, 70, 71, 89, 90, 91) |
| `variant === 0`, `=== 1` (75), `=== 2` (90) | `enemyEquipment.js:246-262` | `bclassic`, `brri`, `bgear` |
| career 7/21 -> 0, 8/12 -> 1, 24 -> 2; class `floor(r x 2)` | `enemyEquipment.js:398-401`, `equipment_variant_for` | `bgear` (monsters 0, 6, 7, 8, 12, 21, 24; classes); N = 2 edges |
| convertOrcish dice100 80 (drawn last, only for team `Orcs`) | `rriEnemyEquipment.js:435`, `convert_orcish` | constants (79, 80, 81); `borcish`: every decision at 79/80/81 (and nextUp of 0.80) over an Ebony background, and the conversion index alone over a Mithril one |
| convertOrcish `convertFrom`: Ebony 7, Warlord (24) Mithril 5; `(material & 0xff) >= convertFrom` | `rriEnemyEquipment.js:436-437`, `convert_orcish` | `borcish` (Ebony background: a Mithril one stays Mithril; Warlord's Mithril background converts), levels 8/9 and 5/6 |
| convertOrcish `orcish` target: `WM.orcish` (8) weapons, `ARMOR_MATERIAL.orcish` (520) plate | `rriEnemyEquipment.js:440, 447`, `convert_orcish` | `borcish` (every converted output carries the Orcish material) |
| Ebony reach: combined `>= 250` (ladder step 7); Mithril `>= 237` (step 5) | `enemyEquipment.js:99-112`, `random_material` | `bclassic` and `borcish` at levels 8, 9 (Ebony) and 5, 6 (Mithril) |
| poison: `playerLevel <= 1`; dice100 5; Assassin 60; `128 + floor(r x 8)` | `poisons.js:251-262`, `roll_enemy_weapon_poison` | `bpoison` (all 3 levels, mobs incl. 139), N = 8 edges |
| DEX coin `floor(r x 2) == 0`; forbidden plate/chain/leather bits | `dexEquipment.js:50-89`, `dex_armour_template` | N = 2 edges, `brri` bitfields 0 / 256 / 448 |
| class arm: dice100 chance 50 (the class's chance) | `rriEnemyEquipment.js:277`, `assign_class` | constants 49/50/51, `brri` |
| shortblade dice100 40, range 113..117 (width 5) | `rriEnemyEquipment.js:93`, `random_shortblade` | constants 39/40/41, N = 5 edges |
| secondary weapon `range(0, 4)` | `rriEnemyEquipment.js:95`, `secondary_weapon` | N = 4 edges |
| big weapon `range(122, 129)` width 7, dice100 90 for the Dai-Katana | `rriEnemyEquipment.js:88-89`, `random_big_weapon` | N = 7 edges, constants 89/90/91 |
| bow `range(129, 131)` width 2; longblade width 3; blunt width 3/4, axe width 2/3 (`oneOf`) | `rriEnemyEquipment.js:71-92`, the `range_excl` helpers | N = 2, 3, 4 edges, `brri` |
| combat-class armoured start 100/80/90/30; the head and legs `+50` (barbarian); the -10/-10/-10/-20 steps; `armored > 0` | `rriEnemyEquipment.js:278-399`, `assign_class` | constants (every BOUND_T100 edge), `brri` (classes with the 60, 80, 90, 30, 35, 65, 75 armour) |
| arrow stack `range(4, 17)` width 13 | `rriEnemyEquipment.js:296`, `assign_class` | N = 13 edges |
| robes variant `range(0, variants)` when the template has variants | `rriEnemyEquipment.js:191`, `mint_clothing` | N = 8 edges (the robes' variant count is not read here; a mismatch fails the replay) |
| city watch `3 + floor(r x 4)` | `enemyEntity.js:207`, `mint.rs minted_body` | `benemy` (N = 4 edges, levels 1, 2, 9, 45) |

### Run (R3b)

```
node tools/rust-data.mjs            # REQUIRED first: the new generated modules and the extended equip_rules.rs
node tools/rust-data.mjs --check
node tools/rust-vectors.mjs         # writes rust/tests/vectors/maketarget.txt (and round.txt with math_round)
cd rust && cargo test && cargo fmt --check && cargo clippy --all-targets -- -D warnings
```

Until `node tools/rust-data.mjs` runs, the crate does not compile (the new generated modules are missing). The vector
files are not committed; the maketarget file is the largest of the set (several MB; the size is not measured here).

## R4a: the value codec, the save helpers and the item readers (written; the lead runs the gates)

Written without a shell: the generator, the vectors and the crate are unrun. The gate order is in "Run (R4a)".

### Files

- `dfo-core/src/value.rs`: `Value` (`Undefined`, `Null`, `Bool`, `Num(f64)`, `Str(String)`, `Arr(Vec<Value>)`,
  `Obj(Vec<(String, Value)>)`), the JS reads (`get`, `at`, `has`, `set`, `prop`, `truthy`, `strict_eq`, `same_value_zero`,
  `finite_or`, `num_or`, `num_or_default`, `to_number`, `to_js_string`, `array_index`, `items`, `is_str`), `number_to_string`
  (`Number::toString`), `string_to_number` (`Number(string)`), the codec `parse` and `write`, and the table reads
  `obj_table_get` (a JS object keyed by integers: the key compares as its string) and `map_table_get` (a `Map`:
  SameValueZero, so `"113"` does not find 113).
- `dfo-core/src/save.rs`: the pure half of `src/save.js` over a character `Value`.
- `dfo-core/src/gear_lines.rs`: `src/gearLines.js` over `loot.rs`.
- `dfo-core/src/sockets.rs`: `src/sockets.js`.
- `dfo-core/src/loot.rs`: the lootRarity readers in the call tree of `readLines`, `validAffix`, `gemLine`, `socketGems`,
  `socketsOf`, `socketMax`, `countedPieces`, `powerIdsOf`, `powerOf`, and `foeGroup` (lootPowers.js).
- `tests/value.rs`, `tests/save.rs`, `tests/gear.rs` (gear and sockets), `tests/loot.rs`. `tests/common/mod.rs` gains
  `load_with_defs`, `Case::value` (a token, or `@<index>` for a definition) and `Case::check_out` (`=>` then the canonical
  write of the Rust value, compared as text: bit-exact, NaN canonical).
- `tools/rust-codec.mjs`: `encodeValue` (the JS side of the codec). `tools/rust-vectors.mjs` re-exports it. It lives in its
  own module because `tools/rust-data.mjs` needs it (the generated legendary-power tokens), and importing `rust-vectors.mjs`
  from there would run the whole generator. The brief named `rust-vectors.mjs`; this is the one place it differs.
- Generated (`tools/rust-data.mjs`; the generator is the only writer):
  - new `save_tables.rs`: `SLOT`, `WEAPON_SKILL`, `PROFICIENCY_FLAG` (save.js:110-129), `ENHANCE_SKILL_MOD` (save.js:189);
  - new `gem_grades.rs`: `GEM_IDS`, `GEM_GRADES`, `GEM_ROW_GRADES`, `ALL_GEM_IDS`, `GEM_GRADE_TEMPLATE_BASE`
    (`systems/loot/gemGrades.js`, a leaf);
  - new `item_facts.rs`: `WEAPON_SKILL_USED` (`weaponSkillUsed` probed over template indices 0..=700, minus the RRI classes
    513..=526), `AMMUNITION_TEMPLATES` (`isAmmunition` probed the same way), `THUNDERLOCK_TEMPLATE` (560);
  - `loot_rarity.rs` gains flat rows: `AFFIX_KIND_NAMES`, `AFFIX_PARAM_STR`, `AFFIX_PARAM_NUM`, `AFFIX_NO_PARAM` (the
    `params` of each kind), `AFFIX_RARE_TOP`, `AFFIX_LEGENDARY_TOP` (`AFFIX_RANGES` tops), `GEM_LINE_ROWS` (`GEM_GRADE_LINES`,
    one row per kind and side: `(kind, side, id, param?, values)`), `SOCKET_GROUPS`, `SOCKET_EMPTY`, `WEAPON_SOCKETS`;
  - `loot_powers.rs` gains `LEGENDARY_POWER_TOKENS` (each `LEGENDARY_POWERS` record) and `LEGENDARY_OWN_POWER_TOKENS` (the
    own `power` of each legendary: nine shipped records, one per id, the first record of an id as `legendaryById` finds
    it, a null power skipped). Each record is a codec token, because the records have different field sets (`alikr-robes`
    has `heat`, `wrothgar-mantle` has `cold`, `pilgrims-sandals` has `fatigue` and `fall`, ...) and a typed struct would
    need field names the generator cannot fix. The generator prints the overlap of the two tables (none shipped today;
    the vectors cover every id of both regardless).
  - `js_prototypes.rs` (new): `OBJECT_PROTOTYPE_KEYS`, `ARRAY_PROTOTYPE_KEYS`, `STRING_PROTOTYPE_KEYS`,
    `NUMBER_PROTOTYPE_KEYS`, `BOOLEAN_PROTOTYPE_KEYS`: the own property names of each built-in prototype, read from the
    engine. They are the names a read can inherit (see "Inherited reads" below).
  - Generator assertions: `powerOf` answers `null` for a made-up id (`no-such-gilded-id-for-the-rust-port`). That detects a
    gilded registry that answers every id; a registry that answers only some ids is not detected.

### The codec (grammar: one token per value, no spaces)

| Token | Value |
|---|---|
| `u` | `undefined` |
| `n` | `null` |
| `b1` / `b0` | `true` / `false` |
| `d` + 16 lowercase hex | an f64: its IEEE bits. Every NaN is written `d7ff8000000000000` (the payload is not meaningful in JS) |
| `s` + 4 lowercase hex per UTF-16 unit + `;` | a string (`s;` is `""`) |
| `[` v (`,` v)* `]` | an array (`[]` is empty); an `undefined` item is `u` |
| `{` (`s`key `;` `:` v)(`,` ...)* `}` | an object, own enumerable keys in JS key order; a key present with `undefined` is `u` |

A Map is its `[key, value]` pairs (an array). A function as an object key is skipped (as `tools/rust-data.mjs`'s
`normalize` skips it); a function anywhere else, a symbol, a bigint, a circular reference, and a lone surrogate throw (in
`encodeValue`) or fail (in `parse`, since a Rust `String` holds no lone surrogate). `parse` is strict: lowercase hex, no
spaces, no trailing text, no duplicate key. `Obj` keeps the order written; `Value::set` places an array-index key among
the index keys in ascending order, and any other new key last, as a JS object does.

### JS reads the port mirrors (review these)

- `get(k)`: `obj[k]`; a missing key reads `Undefined`, and `has(k)` tells it from an explicit `undefined`.
- `prop(k)`: `o[k]` for any key (ToPropertyKey = `to_js_string`): an array reads its elements and `length`; a string reads
  its units and `length`; any other primitive reads `undefined` (JS optional chaining). Owned: the read is a copy.
- `finite_or(d)`: `Number.isFinite(v) ? v : d`, no coercion (a string is not finite): save.js `NUM`.
- `num_or(d)`: `v ?? d` for a number. A non-number is NaN here: the JS would concatenate or coerce it in `+`, which the port
  never reads (out of domain; the vectors pass numbers, `undefined`, `null`, and for a skill raw value a string).
- `to_number`: `Number(v)`. A string follows StringToNumber: whitespace (JS's set, not U+0085, plus U+FEFF) trimmed; empty is
  0; `0x`/`0o`/`0b` integers with no sign (rounded to nearest-even at any length: the top 64 significant bits, with a sticky
  bit folded into the lowest, scaled by an exact power of two; overflow is Infinity); `Infinity` with an optional sign; else a
  decimal literal (`1.`, `.5`, `1.e2` and an exponent accepted; `e5`, `1e`, `1_000`, `inf` are NaN).
- `to_js_string`: `String(v)`, the template literal, and a property key. An array joins with `,` (an `undefined` or `null`
  item is empty); an object is `[object Object]`; numbers follow `Number::toString` (`number_to_string`, shortest round-trip
  digits with JS's exponent thresholds).
- `same_value_zero` (`includes`, `Map`, `Set`): NaN equals NaN and `+0` equals `-0`. `strict_eq` (`===`): objects are never
  equal (identity is not modelled; the port never compares two objects).
- `array_index`: an integer number in `0..=2^32-2` (`-0` is 0), or a canonical index string: `arr[v]` reads an element.
- `truthy` (`!!v`): `undefined`, `null`, `false`, `+0`, `-0`, `NaN`, `""` are false.

### Ported functions (Rust | JS file:line)

| Rust | JS |
|---|---|
| `save::weapon_skill`, `proficiency_flag` | `src/save.js:116-123`, `:126-129` (tables: `save_tables.rs`) |
| `save::effective_skill` | `src/save.js:132-137` (SOFTCAP1) |
| `save::master_skills_active` | `src/save.js:140-142` (SOFTCAP3) |
| `save::master_capped_skill` | `src/save.js:145-149` (SOFTCAP4) |
| `save::skill_mod_of` | `src/save.js:152-158` |
| `save::skill_value` | `src/save.js:161-164` |
| `save::live_stat` | `src/save.js:167-181` (the character form; `target::live_stat` is the R3a typed form over `Live`) |
| `save::rebuild_enchant_mods` | `src/save.js:192-204` (with `addMap`, `:183-186`, not used here) |
| `save::rebuild_mods` | `src/save.js:207-230` |
| `save::character_from_save` | `src/save.js:244-306` (R8: the save object and caller options to the character the model reads) |
| `save::character_label` | `src/save.js:309-313` |
| `save::skill_name` | `src/save.js:315-317` (`SKILL_NAMES` is an array: an index names it) |
| `gear_lines::laid_lines` | `src/gearLines.js:33-37` (`layGemLines`, lootRarity.js:2085) |
| `gear_lines::read_item_lines` | `src/gearLines.js:40` (`readLines`, lootRarity.js:2155) |
| `gear_lines::valid_item_lines` | `src/gearLines.js:43` |
| `gear_lines::weapon_damage_pct` | `src/gearLines.js:46` (`affixWeaponDamage` :2475) |
| `gear_lines::blade_lines` | `src/gearLines.js:53-64` |
| `gear_lines::fold_lines` | `src/gearLines.js:67-78` |
| `gear_lines::sockets_for` | `src/gearLines.js:81` (`socketMax`, lootRarity.js:2004) |
| `sockets::perfect_gem` | `src/sockets.js:16` |
| `sockets::socket_count` | `src/sockets.js:19` |
| `sockets::socket_affixes` | `src/sockets.js:25-28` |
| `sockets::perfect_sockets` | `src/sockets.js:31-33` |
| `loot::valid_affix` | `lootRarity.js:839-848` |
| `loot::gem_piece_cap` | `lootRarity.js:2151` |
| `loot::read_lines`, `read_lines_list` | `lootRarity.js:2155-2166` |
| `loot::gem_kind`, `gem_grade`, `is_gem_id` | `systems/loot/gemGrades.js:64-67` |
| `loot::sockets_of` | `lootRarity.js:2020-2023` |
| `loot::socket_gems` | `lootRarity.js:2037` |
| `loot::gem_line` | `lootRarity.js:2040-2043` (`gradeLine` :1988) |
| `loot::socket_max`, `is_ammunition` | `lootRarity.js:2004-2011`; `systems/item/itemTemplates.js:134` |
| `loot::counted_pieces` | `lootRarity.js:2348-2357` |
| `loot::power_ids_of` | `lootRarity.js:1271` |
| `loot::power_of` | `lootRarity.js:1268`: `LEGENDARY_POWER_TOKENS`, then `LEGENDARY_OWN_POWER_TOKENS`, then null (see "JS semantics" below) |
| `loot::foe_group` | `systems/loot/lootPowers.js:142-155` |

Constants from the generator, not re-typed: `ENHANCE_SKILL_MOD` (15), the `SKILL_NAMES`/`RACE_NAMES` of `src/data.js`,
the affix bands, the gem rows, `THUNDERLOCK_TEMPLATE` (560, `characters/thunderlockIds.js`).

### Field lists (what the ported code reads)

- `save.js` (`liveStat`, `skillValue` and its helpers, `rebuildMods`, `rebuildEnchantMods`, `characterLabel`,
  `characterFromSave`): character
  `online`, `masterSkills`, `masteredSkills`, `skills`, `stats`, `activeEffects` (each entry `kind`, `ended`, `statMods`,
  `stat`, `magnitude`, `skillMods`), `_mods` (`stats`, `statMax`, `skills`), `_enchantMods` (`skillMods`), `name`, `raceId`,
  `race`, `career.name`, `level`, and (the builder only) `gender`, `reflexes`, `health`, `maxHealth`, `magicka`,
  `spellPoints`, `maxMagicka`, `maxSpellPoints`, `maxMagickaBase`, `spells`, `readiedSpellIndex`, `martialPath`,
  `items`, `equipSlots`. Items: `equipSlot`, `group`, `templateIndex`, `legendary`, `name`, `enchantments` (`type`,
  `param`), and the item fields of the lines below.
- The lines and sockets (`gearLines.js`, `sockets.js`, lootRarity): an item's `affixes` (each line `id`, `param`, `value`,
  `gem`), `sockets` (a list) or `socket` (one string), `group`, `templateIndex`, `rarity`, `legendary` (a string on a
  Legendary), `imprint` (a Rare's), `gilded`. `foeGroup` reads a target's `isPlayer`, `affinity`, `careerIndex`.
- `model.js` and `blowOutcomes.js` (a grep survey of `ch.` reads, not a line-by-line read): `career.weaponArmorShieldsBitfield`,
  `level`, `raceId`, `martialPath`, `_mods`, `_enchantMods.chanceToHitMod`, `skills`, `online`, `weapon`, `offWeapon`,
  `wraps`, `firmamentDamagePct`. The weapon's `skillId`, `templateIndex`, `affixes`, `item` are read there too.
- `dualWield.js` and `durability.js` are surveyed and ported where a character field reaches them: `dualWield.js` is
  `dual_wield` (the off-hand blow weight, the burden, the exchange schedule) used by `analyze`'s dual arm, `blow_outcomes`,
  `simulate_fight` and `relay_fight`; `durability.js` is `durability` (the wear and break streams), used by the sampled
  fights under `durability: true`. The `offWeapon` field of `model.js` is read as `analyze`'s dual arm does.

### Not ported, and why

- `save.js` file and launcher I/O: `userDataDir`, `configPath`, `arena2Dir`, `savesDir`, `listSaves`, `resolveSave`,
  `loadSave`. They read the file system and the launcher's config. `characterFromSave` is pure, and the port's
  `save::character_from_save` takes the saved object and the caller's options directly (R8).
- `lootRarity.js` beyond the call tree above: the rarity and pool draws (`rollRarity`, `rollAffixes`, `pickByLines`), the
  kinds' params for techniques (`kindParams`, `techniquesFor`), the setters (`setGem`, `unsetGem`, `socketPass`,
  `weaponSocketPass`), `affixFold`, `affixWeaponDamage` (the cap-free sum of `readLines`, ported as `weapon_damage_pct`).
- `lootPowers.js` beyond `foeGroup`: the blow, the strike, the fold through `equipTableOf` (`wornPieces`, `wornSum`).
- The RRI custom classes 513..=526 (`customItemClass`): not registered in the port (see R3b). `WEAPON_SKILL_USED` and
  `AMMUNITION_TEMPLATES` are probed with those ids excluded, so an RRI weapon's skill is not read here.
- The registries: `_gilded` (`registerGildedRecords`, module-private) is unset on this path, so `powerOf`'s third step is
  `undefined`; `registerLegendary` (custom legendaries) is empty. `allLegendaries()` is the shipped list (`LEGENDARIES`,
  `WARDROBE_LEGENDARIES`, `ARCANE_LEGENDARIES`), 39 records, and `legendaryById` is its first match per id.

### JS semantics decided here (review these)

- `Value::Str` is a Rust `String`: a lone surrogate is refused by the codec and the generator. A JS field that holds one would
  need a `Vec<u16>` variant; none of the vectors does. The one read that makes one is `prop` on a string at an index that
  is half of an astral character (`'😀'[0]`): the port gives `undefined` for it, and the generator skips that case rather
  than write it (`genValueFamily`, the `prop` loop). The `prop` count is therefore 2500 cases the Rust side sees.
- Inherited reads (settled, and no longer a panic): a JS read of a name the receiver does not own, but a built-in
  prototype does, yields a function or an object (`({}).constructor` is `Object`, `[].map` a function, `'a'.length` a
  number). A `Value` cannot hold a function, so the port reads those names as ABSENT (`value::inherited` plus the lists
  in `js_prototypes.rs`): `Value::prop` on an object, array, string, number or boolean; `obj_table_get`/`obj_table_has`
  on the object tables (`WEAPON_SKILL`, `PROFICIENCY_FLAG`, `RACE_NAMES`, `WEAPON_HANDS`, `WEAPONS`); `powerOf`;
  `skillName`. It used to panic by name (`value::refuse_inherited`, now gone), which a hand-edited save could trigger.
  Two exceptions are exact, not absent: an array's `length` is its length (`skillName('length')` is 35, a number), and a
  Map read (`map_table_get`, `WEAPON_SKILL_USED`) never sees a prototype. The label is the one residual
  (`skillName("constructor")` is `"constructor"` here where the JS prints the function's text). The vectors never pass
  an inherited name (the generator filters them), and `value.rs`'s unit test pins the absent read.
- `skillName`: `SKILL_NAMES` is an array: an index names a skill; `length` is 35; any other inherited name reads as
  absent (its own string); anything else is its string. (Returns a `Value`, since `length` is a number.)
- `powerOf` (settled, see `loot::power_of`): `LEGENDARY_POWERS[id]` first, then the legendary's own `power` (nine records), then
  null. `_gilded` is unset on this path. An inherited name in `LEGENDARY_POWERS` is the Object.prototype member (a function,
  or for `__proto__` the prototype object): read as absent (an empty power record). Reachable from a save whose legendary
  item carries such an id.
- `foeGroup` reads no object table.
- `addMap`'s guard (`save.js:184`): a `null` or `''` key, or a non-finite value, is skipped; `rebuildEnchantMods` keys by the
  number's string form (`number_to_string`, so `-0` is `"0"`).
- A stat or skill key is the property key of its param (`to_js_string`): an `undefined` param makes the key `"undefined"`, as
  the JS does (the valid lines always carry a param for these kinds).
- `readLines`: the gem-cap sum is kept per kind and param in the list's order; a line whose value does not change is the same
  record (the JS returns the same object).
- `laidLines` drops falsy entries only in the socketed case (the JS `.filter(Boolean)` runs on the concatenation); the
  unsocketed list is returned as it is (falsy entries kept).
- `skillValue` and `masterCappedSkill` coerce a raw skill with `Math.min` (a numeric string gives a number) but return a
  mastered raw unchanged (a string then reads 0 in `effectiveSkill`, as `Number.isFinite` says). Both are in the vectors.
- `socketCount` takes a number as a template and anything else as an item (`typeof itemOrTemplate === 'number'`): a string
  template reads as an item with no `templateIndex`, so 0 sockets (the vectors cover it).
- `characterFromSave` (`save::character_from_save`): `equipSlots` is trusted when it is truthy and `typeof 'object'` —
  an empty object counts — and its entries are the table's records with `Number(key)` on `equipSlot` (a non-index key
  keeps its fraction). Without a live table the worn list is `items` filtered to a `Number.isInteger` slot `>= 0`, so a
  fractional or string slot is not worn and a packed piece drops out. The three folds follow that choice: a live table
  re-folds the gear, a save with a truthy `_mods` keeps it (a missing `stats`/`skills` reads `{}`), otherwise the gear is
  re-folded. `_enchantMods` is copied with its `skillMods` (`{}` when missing) or rebuilt from the worn list. The spread
  is a JS spread: a primitive gives `{}`, an array its indices, a string its UTF-16 units (one half of an astral
  character is a lone surrogate, refused). `it !== right` is identity, so the off hand excludes the main hand entry by
  index. `opts` is the caller's own record: `online` is on unless exactly `false`, `martialPath` overrides the save's when
  present, and `slot`/`file` are the source metadata (the save object itself is never embedded).

### Vectors (`tools/rust-vectors.mjs`, R4a)

Every family is at least 2000 cases (the Rust tests assert it per kind; the generator prints the counts).

| File | Kinds (cases) | Inputs |
|---|---|---|
| `value.txt` | `value` 3000, `tonum` 2500, `tostr` 2500, `truthy` 2000, `prop` 2500 | random nested values (depth 3): undefined, null, booleans, the number pool (signed zeros, NaN, infinities, 5e-324, 2^53+2, 1e21, 1e-7, random bits), string pool (numeric forms, whitespace, astral, surrogate-free unicode, separators), keys (integer-like, the index limit, `ünï`, `x;y`) |
| `save.txt` | `eff` `msa` `mcs` `smo` `sv` `ls` `rem` `rm` `cl` `sn` `wsk` `pf`, 2000 each; `cfs` 2412, `cfsa` 5 | defs: 40 characters from `theoryCharacter` over the grid (levels 1/2/9/45, races 1..8, blades, gear and star lines, vampirism, mastery switches varied, mastered lists with odd entries) and 60 synthetic characters (effects of every kind with `ended`, missing and string fields); 80 item lists; 400 raw saves (offline shape with `items[].equipSlot`, live shape with `equipSlots`, either `_mods`/`_enchantMods` fold present or absent, an ignored top-level field) and 40 option records, plus 12 focused saves (empty live table, no slot, live/stale disagreement, the left-hand fall back, wraps) |
| `gear.txt` | `laid` `ril` `vil` `wdp` `bl` `fl` `sf`, 2000 each | defs: 400 items (every group and rarity, templates from the weapon table and the armour, sockets, gem lines with values past the cap, legendaries, imprints, enchantments with type 10); 80 lists with null entries |
| `sockets.txt` | `scount` `saff` `pgem` `psock`, 2000 each | the same items; templates and string templates |
| `loot.txt` | `rl` `va` `gl` `sg` `so` `sm` `cp` `pio` `po` `fg`, 2000 each | the same items and lists; affixes at each band's edges (`1`, `max-1`, `max`, `max+1`, the Rare top and its neighbours, `0`, `-1`, `1.5`, `NaN`, `'5'`, `undefined`), gem ids and junk, legendary ids; targets with odd affinity and career indices |

Inputs that are not in the vectors (a stat name outside the eight, a skill id above 35 with a `masteredSkills` hit, an RRI
template, a Map keyed by a string) are not proven.

### Run (R4a)

```
node tools/rust-data.mjs            # REQUIRED first: save_tables.rs, gem_grades.rs, item_facts.rs, the extended loot_rarity.rs
                                    # and loot_powers.rs (LEGENDARY_POWER_TOKENS)
node tools/rust-data.mjs --check
node tools/rust-vectors.mjs         # writes value.txt, save.txt, gear.txt, sockets.txt, loot.txt (and the earlier modules)
cd rust && cargo test && cargo fmt --check && cargo clippy --all-targets -- -D warnings
```

Until `node tools/rust-data.mjs` runs, the crate does not compile (the new generated modules are missing).

## R4b: combat cards and per-blow resolution

`model_blow.rs` builds weapon descriptors, cadence, hit and damage cards, and resolves the
damage distribution of one landed blow. `dual_wield.rs` supplies the two-hand timing and damage
law; `durability.rs` supplies wear and the fight-local break operation. This milestone does not
port `analyze`, its target builders, rankers or marginals (R5), or `blowOutcomes.js` and
`createBlowSampler` (R4c). `blow_distribution` is the deterministic, per-part landed-blow
distribution; it does not sample a hit, choose a struck part, or run a fight.

| Rust functions | JS source |
|---|---|
| `unity_round`, `swing_directions` | `model.js:57-63,77-78` (`round.rs`, generated click directions and direction map) |
| `weapon_of`, `synthetic_weapon`, `is_blade`, `is_blunt`, `weapon_to_hit` | `model.js:107-169` |
| `adrenaline`, `proficiency`, `racial`, `racial_modifiers`, `combat_stat`, `skill` | `model.js:186-378` |
| `martial_pace`, `mastery_pace`, `cadence`, `ranged_cadence`, `weapon_resist_factor`, `expected_capped` | `model.js:402-502`; Thunderlock reload `data.js:192` |
| `crit_model`, `hit_model` | `model.js:504-585` |
| `martial_blow_pct`, `mastery_pct` | `model.js:598-630` |
| `create_carry_state`, `carried_amount`, `finish_blow`, `condition_multiplier` | `model.js:642-673,690-713`; existing `damage.rs` implements the condition bands |
| `weapon_blow`, `loot_power_terms` | `model.js:725-831`; existing `loot::foe_group` supplies the target classification |
| `strikes_net`, `payload_rows`, `mobile_affinity_matches` | `model.js:838-846`, `enchants.js:49-70`, `systems/enchantments.js:414-423` |
| `bow_of`, `bow_blow`, `bow_fast_damage`, `backstab_damage` | `model.js:850-860`; `combat/bowBloom.js:73-79` |
| `resolve_blow`, `after_share`, `resist_blow` | `model.js:868-918`, `src/bossTraits.js:89-92`, `systems/bossTraits.js:192-224` (landed damage only) |
| `additions_to`, `weapon_powers`, `echo_chances`, `blow_distribution`, `damage_model` | `model.js:924-1051` |
| `average_off_hand_hold`, `dual_schedule`, `swings_ratio`, `damage_ratio` | `dualWield.js:46,58,78,84` |
| `strike_hand_of`, `off_hand_to_hit`, `off_hand_burden`, `off_hand_hold`, `off_hand_damage` | `combat/twoHands/handsLaw.js:144,253,261,273,281` |
| `wear_amount`, `dice100`, `blow_wear`, `cws_bill`, `make_owner`, `wear_item`, `condition_pct`, `clone_item` | `durability.js:41,44,51,58,65,73,78,81`; `itemTemplates.js:277-279` |
| `lower_condition`, `mint_condition` | `systems/equip.js:570-608,117-140`; `systems/item/itemTemplates.js:336-350` |

**Boundary.** Characters, descriptors, items and scenarios are `Value` records; hit math also
reads its target as `Value` for skill/passive/health fields. Damage, element, shield and armour
reuse the R3 typed `Target` and `Weapon` projection; `Target.warded` holds the live ward flag.
The damage card reads base/live STR, AGI, END, SPD, LUC and WIL, level, race, career bits, mastery,
martial path, skill and enchant deltas, health/maxHealth, item affixes, sockets, flags, condition
and damage limits. The target stages read armour by part, affinity/mobile ids, career, group,
relay and ward state. Carry and durability use caller-supplied stable item keys, not value
equality; a distinct but identical item needs its own key. `Carry` separates weapon and loot
identities and never mutates live remainders in the exact-share pricing pass. Backstab math
takes the already drawn `roll01`; the only draw in the durability module uses `Rolls`.

**Vendored scope.** No host callbacks, localised break text, collection removal or item hooks in
the synthetic owner's break operation. `repoolWeapon` is inert on the vendored graph:
`QUALITY_EFFECTS` is a poisoned proxy, so each old-row pool is `NaN` and cannot match by `===`.
The mint probes cover IDs 0..700 (the shipped combat equipment domain). `Value` represents an
owned clone and does not represent frozen records, functions, custom runtime registrations, or
JS prototype effects. String or object coercion on fields that normally carry numeric addends
is not a supported substitute for a game record.

**Vectors.** `tools/rust-blow-vectors.mjs` runs the real JS, called by `rust-vectors.mjs`, with
`encodeValue` for exact numeric bits and object order. It covers theory builds, test fixture
characters, R3 enemies and relay stand-ins, armour and shields, weapon classes, sockets,
affixes, powers, enchantment abort order, swing directions, carry across distinct identities,
and single/dual/fist/bow/gun paths. There are at least 2,000 cases per model family (`weapon`,
`scalar`, `cadence`, `hit`, `damage`, `live`, `loot`, `outcomes`, `misc`, `resist`), dual timing (`hands`),
and durability (`wear`, `break`). The wear vectors assert exact scripted roll consumption.

Mutation checks (seed 1, count 1000): model blow killed 708 of 731 (22 equivalent, 1 did not
compile); dual wield killed 43 of 45 (2 equivalent); durability killed 39 of 43 (4 equivalent).
The surviving changes have proofs at the affected code. The tool still prints `FAIL` for
proven-equivalent survivors.

## R4c: exact joint blow outcomes and sampling

`blow_outcomes.rs` ports `src/blowOutcomes.js:60–470`: full enumeration, fight and carry merges,
moments, and the cumulative sampler. It calls R4b's `damage_model` and `echo_chances`;
`blow_distribution` remains a separate R4b API. Nothing here runs the fight, schedules hands or
draws randomness. The sampler takes a roll; `outcome_at` checks `[0, 1)`, whereas `sample` trusts
the caller just like the JS stream entry point.

- Enumeration follows direction → facing/backstab → crit → part → whole → roll → defence/echo
  branch, then misses after the rolls of that whole branch. Each product keeps JS's left
  association and uses the reciprocal of the card count, not division of the final product.
  The full total is an ordinary left fold; the two merges, means, and CDF each use the JS
  Neumaier accumulator in their own traversal order.
- Defence uses the same per-part shield/armour functions as R3 only for geared overhaul targets;
  all other targets use intrinsic defence. The target projection preserves raw hit inputs and
  folds live stats only for defence. The omitted-target path constructs the fields read from
  the tough `referenceFoe` preset. Explicit null weapon and omitted weapon do not coincide.
- Merge keys are exact, not tolerance bins. Numeric keys identify both signs of zero and all
  NaNs, like JS string keys. Groups retain the first atom's non-key fields and insertion order
  before stable sorting. Sort fields are the JS lexicographic chain (never `p`); when subtraction
  yields NaN, skip that comparison as JS's `||` does. An inconsistent comparator on fabricated
  mixtures of NaN and finite damage has no specified cross-engine JS order.
- Carry retains the part, pre-percentage base, and defence branch; `CarryResolve::resolve`
  reruns the percentage channels with the caller's `Carry` item identities, then the finish and
  defence pipeline. It leaves a miss/nonpositive base unchanged and falls back to the original
  atom if the branch disappears. Rust represents the JS closure as an owned context and the
  frozen records as owned atoms; direction is held once in the tier and referenced by index.
- The CDF excludes nonpositive and NaN probabilities, uses its own total rather than the
  tier's, and binary-searches with strict `cdf[mid] > roll * total`. It returns the last live
  atom if rounding puts the product at or beyond the last prefix. `TOLERANCE` is an error
  bound on probability drift, not a rule that discards small probabilities or nearby damage.

`tools/rust-outcome-vectors.mjs` uses the real JS tier and sampler functions over the R4b
character/target grid. The streamed `blow_outcomes.txt` encodes every ordered atom, tier metadata,
means, and live carry traces. Each generated fight/carry CDF is checked at all normalized prefix
edges and neighboring doubles, plus the first representable roll whose product reaches the edge.
Synthetic tiers probe compensated prefixes, zero/NaN weights, short and empty CDFs, tolerance-scale
damage keys, signed-zero and NaN merge keys, stable ties, and invalid rolls. Tests enforce the
2,000-case floor per main family and fail on a missing file. Regenerate with `node tools/rust-vectors.mjs`.

Mutation gate (seed 1, count 1000): 146 candidates, 124 killed, 19 equivalent survivors
documented at the mutated expressions, and 3 invalid (did not compile). The gate reports `FAIL`
for equivalent survivors too.

## R5a: spells, enchantments and boss traits

- `spells.rs` ports `src/spells.js`: record decoding, effect/cast cost, saving throws, damage,
  cast rate, spell cards and rotations. `read_spells_std(&bytes)` emits records in file order;
  `spells_by_index_map(records)` makes a caller-owned `Spellbook` with first-record-wins lookup.
  Pass it explicitly to spell resolution and strikes calculations. The Rust core never reads
  launcher config, opens a game file, or keeps an ambient spellbook.
- The parser follows `DataView`: signed type/subtype bytes, unsigned element, range, effect
  parameters, icon and index, a **little-endian** `u16` cost, and up to 25 byte-valued name units
  terminated by NUL. The JS stride is **89 bytes**, including its unused suffix; a partial chunk
  (including 88 bytes) is not a record. The index-10 Free Action correction belongs to the file
  reader, not the single-record reader.
- `enchants.rs` ports the expected strikes walk, per-proc direct cap, aggregate DoT cap, affinity
  flat terms and condition bill capacity. It reuses R4's held fold, payload order and mobile
  affinity helper. `enchantData.js`'s parameter domains, price rows, and template enchantment
  points are generated by `tools/rust-data.mjs`; item-picker display helpers are not model inputs.
- `boss_traits.rs` ports the relay identity's deterministic trait draw, element proof mapping,
  and boss-strike/thorns adapter, reusing R4b's landed-blow resistance. The server/host ward
  scheduler is not part of this module. Race lookup and the vendored fighting climb share
  existing race and skill data; fighting climb is distinct from the report's raw-skill potency.
  Loot power lookup and target grouping still use `loot.rs`; the `cws.js` fight-local power and
  proc state machines remain R6.

`tools/rust-spell-vectors.mjs` writes `spells.txt` through `tools/rust-vectors.mjs`. It requires
the game installation: it uses `arena2Dir()` to find `SPELLS.STD`, prints the resolved path and
record count, and fails if the file cannot be read. The Steam copy used here has 7,921 bytes
and 89 complete records. Tests compare every raw stock record, every decoded book entry, the
ordered model outputs over theory builds, synthetic effect/range/flag cases, and weapons with
every catalogue parameter and stock spell index. They compare raw f64 bits and do not skip a
missing file or a family below 2,000 cases. APIs take game-shaped `Value` records (including
missing fields); arbitrary JS prototype effects and malformed string arithmetic are outside
the model boundary.

```
cargo xtask gate
cargo xtask gate --full                  # plus the opt-in slow tier (PLANNERS_SLOW=1: sampled loadout/real-dps)
cargo xtask gate --quick                 # the fast tier: the ten heavy suites are skipped by name
cargo xtask mutate spells.rs --tests spells --count 1000 --seed 1 --timeout 120
cargo xtask mutate enchants.rs --tests spells --count 1000 --seed 1 --timeout 120
cargo xtask mutate boss_traits.rs --tests spells --count 1000 --seed 1 --timeout 120
cargo xtask mutate generated/spell_tables.rs --tests spells --count 1000 --seed 1 --timeout 120
```

## R5b: analysis cards, target builders and what-if ranks

`dfo_core::analyze::analyze(&character, &scenario, &spellbook)` returns an `Analysis`.
`Analysis::to_value()` writes its enumerable shape in JS insertion order. The existing hit,
damage, cadence and proc records retain their `Value` encoding. The Rust `analyze_with` function
takes the original inputs and an edit, including appending an imprint; it is the equivalent of
JS's non-enumerable `with` closure, not part of the vector output.

| `src/model.js` | Field list (JS names) |
|---|---|
| 1583 | `core`, `weapon`, `target`, `swing`, `swingDirections`, `swingMix`, `hit`, `damage`, `cadence` |
| 1584–1585 | `perSwing`, `perSwingMin`, `perSwingMax`, `dps`, `dpsMin`, `dpsMax`, `cappedPerSwing`, `cappedPerSwingMin`, `cappedPerSwingMax`, `cappedDps`, `cappedDpsMin`, `cappedDpsMax`, `cap`, `capSource`, `capLoss` |
| 1586 | `enchantPerSwing`, `enchantDps`, `enchantDpsMin`, `enchantDpsMax`, `totalDps`, `totalDpsMin`, `totalDpsMax`, `enchantProcs`, `enchantDotDps`, `enchantDotDpsMin`, `enchantDotDpsMax`, `procsBeforeBreak`, `procsBeforeBreakBasis` |
| 1587 | `resist`, `health`, `ward`, `shields`, `ttk`, `ttkCapOnly`, `totalTtkCapOnly`, `allowance`, `wrath`, `wrathAt` |
| 1588 / 1386–1395 | `targetDefense` (`careerIndex`, `mobileType`, `natural`, `material`, `hideAt100`, `wornArmour`, `shield`, `combatLevel`) |
| 1589–1602 | `backstab` (`skill`, `chance`, `probability`, `toHit`, `multiplier`, `uptime`, `expectedMult`, `watchful`, `min`, `max`, `critMin`, `critMax`) |
| 1603–1609 | `traits`, `healthShare`, `notes` (`preWornArmor`, `targetIntrinsic`, `condition`, `softMaterial`) |
| 1246–1252 / 1287–1303 | Optional `dual`, `offHand` (a nested card), `schedule`; or `pair`. The cadence retains its original fields with the appropriate dual/pair overrides. |
| 1121–1135 | `carriedPerSwing`, `carriedCappedPerSwing`, `carriedDps`, `carriedCappedDps`, `ceilingTotalDps`, `ceilingTotalDpsMin`, `ceilingTotalDpsMax`, `ceilingTotalTtk`, `claimTotalTtk`, `claimSustainedDps`, `totalTtk` |

The single card keeps the exact order of the JS reductions: per outcome, roll, body part,
direction, then ordinary/back-facing blends. `patch_allowance` (1064–1089) runs the existing
claim and allowance engine separately for the weapon and combined proc lanes; when an allowance
run exists, sustained DPS replaces the reported total DPS, but the old band is still in the
ceiling fields. The dual card sequences the lead and off lanes, weighting direct off-hand procs
and assigning the DoT to one host. The pair card keeps the separate JS claim law. No call reaches
`src/fight.js`, so `fight`, `fightRelay` and `healthThresholds` remain out of scope.

`reference_foe`, `boss_target`, `GATE_BODY_LEVEL` and `gate_target` port 1614–1716. Stand-in
combat fields come from the R3 typed mint at the shipped boot; the `basics` object echoed by
the analysis uses ordered raw rows from `tools/rust-data.mjs`, which also probes `GATE_BODY_LEVEL`.
`marginals`, `rank_weapons`, `rank_affixes` and `current_weapon_row` port 1719–1842, keeping JS
weapon table order and stable ties. The two JSON-clone sites (1722,1782) use a recursive owned
clone over plain `Value`: undefined object keys are omitted, undefined array entries and
non-finite numbers become null, and both signs of zero become positive zero. Finite nonzero
numbers round-trip unchanged. Functions, custom prototypes and `toJSON` hooks are outside the
plain game-record boundary, as in R4a.

`tools/rust-analysis-vectors.mjs` generates `analysis.txt` using the actual JS functions, with a
required stock `SPELLS.STD` and three explicit proc probes. Reference, boss, gate and relay
families each have 2,048 cases, comparing the whole ordered card (including nested off cards,
cap-only and allowance numbers, target, hit/damage arrays and proc streams) as f64 bits.
The 525 focused probes cover adjacent doubles at the backstab, cap/curb/ward, material,
condition, and TTK boundaries, plus paired proc lanes with instant-only, DoT-only, and mixed
payloads. The generator asserts the stock book is nonempty and the strike probes actually
proc. The 28 what-if cases compare the full ordered rank results and `with` cards. Tests fail
on missing files, a missing book or missing families.

```
cargo xtask gate
cargo xtask mutate analyze.rs --tests analyze --count 1000 --seed 1 --timeout 120 --jobs 8
```

Mutation result (seed 1): 323 candidates, 303 killed, 7 invalid, and 13 equivalent survivors
with local proofs in `analyze.rs`. The mutation gate reports `FAIL` for equivalent survivors too.

## Frozen JS oracles: the dfo-core differentials without Node

`rust/tests/frozen/oracle/` holds the stdout of the three dfo-core scripts (`tests/planner_oracle.mjs`,
`tests/probe_oracle.mjs`, `tests/sidebar_oracle.mjs`), gzip -9, with a `MANIFEST` pinning each answer's gzip sha256,
decoded sha256, size and case count. `tests/common/oracle.rs` replays them; `DFO_CORE_ORACLE=live` spawns the scripts
again while `src/` and `vendor/` exist. A missing, corrupt or short answer fails the test, never skips it.

```
cargo xtask frozen                        # verify the sample against its MANIFEST (also a gate step)
cargo xtask frozen --oracle               # the same for the frozen oracle answers
cargo xtask gate --live                   # a gate over the frozen replay: a bad live flag fails loudly
node tools/gate.mjs rust --live           # the whole suite against the real JS, while src/ exists (needs Node)
```

`tests/frozen_oracle.rs` damages copies of the answers (missing file, truncated gzip, a byte that moved behind the
MANIFEST, a short answer, an empty MANIFEST) and proves each one fails loudly.

`cargo xtask gate` is the mechanical proof that the suite reads no JavaScript: every test runs with a PATH that holds
only `sh` and `head`, so a stray `node` spawn fails instead of passing, and the frozen answers are the only oracle.

## CLI snapshots: the differential tests without Node

`rust/dfo-cli/tests/snapshots/` holds the JS answers of the CLI differential tests, one `<test binary>.snap` per target
(gzip -9, read transparently by the harness) and a `MANIFEST` with each file's SHA-256 over those compressed bytes. The
test code is unchanged: where it asks the JS, the harness (`tests/common/snapshot.rs`) answers from the file. This is
the DEFAULT: `DFO_ORACLE` unset replays the snapshots and the gate's default run keeps `node` off the tests' PATH, so
nothing in the CLI suite spawns Node. `DFO_ORACLE=live` (or the older `off`) and `use`/`fresh` (with spot checks) stay
while the JS exists.

```
cargo xtask gate                         # replay: no `node` on the tests' PATH, and every stored call must be used
cargo xtask gate --full                  # the same, plus the opt-in PLANNERS_SLOW suites
cargo xtask bless --from js              # re-record from the live JavaScript (needs src/); print-only on an unchanged tree
cargo xtask bless --from rust            # re-record from the Rust binary (works after the JavaScript is gone)
cargo xtask snapshots check --from rust  # the same pass, writing nothing: fails if a stored answer would differ
cargo xtask bless --from rust --moved cli_scale,cli_spell::<test> --reason <changelog id>
```

Which recorder to use, and what each proves:

- **`--from js`** (the default while `src/save.js` exists) stores the real JavaScript CLI's answers: that is the parity
  evidence the snapshots were committed from, and it is what makes "Rust agrees with JS" a claim rather than an echo.
- **`--from rust`** (`DFO_ORACLE=record-rust` in the harness) runs the Rust binary through the same store: after the
  JavaScript is deleted this is the only recorder, and it re-records an INTENDED Rust behaviour change. It proves the
  store's contents, not parity with the JS — the old answers are gone, so a `--from rust` move always needs `--moved` and
  a reason.
- Both write only a changed decoded payload, so a run over an unchanged tree changes no file (the payload-identity proof
  in `rust/xtask/tests/cli.rs`).

- `record` writes only after every test of every selected target passed, so a stored answer agreed with the Rust binary
  (or with the test's own expectation of a deliberate difference). No test run writes the committed files.
- A changed or removed answer is refused unless `--moved` names it and `--reason` says why; a name under which nothing
  moved is refused too. New tests need no declaration. The reason is kept in the `MANIFEST`.
- A call is identified by test name and call number; its argv, cwd, extra env, stdin and fixture contents must match.
- Two recordings of the same tree produce the same PAYLOAD, not the same file: the answers replay identically, but the
  gzip container is the recorder's (Node zlib's `XFL=2, OS=3` versus `flate2`'s `OS=255`), and the MANIFEST digests the
  container. `record` therefore compares decoded per-test bytes and rewrites only a file whose payload changed: a run over
  an unchanged tree touches not one file. The first genuine rewrite of a changed file changes exactly one MANIFEST row.
  A test whose JS call writes a page must pass `--out` into its own fixture root: a call run from the repository cwd with
  no `--out` writes `graph.html` (or similar) into the checkout, where every concurrently recording test sees a new file
  in its writable window and stores it for whichever call was open. That was the one source of drift; `cli_scale` and
  `cli_imprints` now pin the path.
- Evidence class: a snapshot proves what the JS answered when recorded (parity), not what the game does.
- No game data: `record` runs with an empty `XDG_CONFIG_HOME`, no `DAGGER_USER_DATA`, and the synthetic `SPELLS.STD`
  (`tools/rust-synth-book.mjs`); a recorded answer naming the home directory aborts the run. The snapshots carry only
  made-up fixture names and spell names.
- Not covered: the golden vectors; the `dfo-core` JS probes have their own frozen answers
  (`rust/tests/frozen/oracle/`, replayed by `tests/common/oracle.rs`; `cargo xtask frozen --oracle` checks them against
  their MANIFEST) and `DFO_CORE_ORACLE=live` turns them back into live differentials. The `HOME`-unset save listing is a
  host-dependent answer: the replay asserts the frozen relation instead (unset reads the OS user database's home, never
  the working directory), and only a live run asks the JS at all.

## Plan after R2 (historical: every step shipped, kept as the record)

Order chosen by dependency; each step ships only with vectors (or the upstream goldens) that fail first.

1. **R2, data tables (done, see above).** It was the main blocker: the model reads `src/data.js` and the vendored upstream
   tables (`vendor/upstream/a3eb1605/src/...`), which are JS modules. Recommended: generate Rust
   `const` tables with a generator in the same style as `tools/rust-vectors.mjs` (import the real
   JS, emit `rust/dfo-core/src/generated/*.rs`, with a header and a `--check` mode that fails if
   the committed output is stale). Why: no JS runtime and no parser at run time, tables are
   reviewable, and the vendor hash check already pins the source. Reading the JS at run time would
   need a JS interpreter or an ad-hoc parser; a second hand-copy would break "one source of truth".
   Then port `swing*` (needs the `SWING_*` tables) and `classicStrength`.
2. **R3, target** (`src/target.js`): resistances, parts, `makeTarget`; pure given R2 tables.
3. **R4, blow outcomes and rolls** (`src/blowOutcomes.js`, the roll/crit/dodge stages of
   `src/model.js`): the first place `rng` streams and `damage` meet; differential against the JS
   with the same seeds (the JS `rng.js` is the generator, so sequences already match).
4. **R5, model analysis** (`src/model.js` `analyze`, gear lines `src/gearLines.js`, enchants,
   dual wield): the biggest module; split by stage with a vector set per stage.
5. **R6, fight loops** (`src/fight.js`, `src/simulateFight.js`, `src/cws.js`,
   `src/durability.js`): stateful, depend on R3-R5 and on `rng` traces.
6. **R7, relay fight and objectives** (`src/relay*.js`, objectives): depend on R6 plus the
   already ported `allowance`/`relay_claim`.
7. **R8, CLI and reports** (`src/cli.js`, `src/report.js`, `src/graph.js`): I/O last, once the
   core is proven; keep it a thin layer over the library.

Steps 2-7 are done; the sections above are the record of each, and the top of this file is the current `dfo-forge` state.

Open choices for the maintainer: whether the (6.8 MB) vector files are committed or regenerated in
CI, and whether `rust/` gets its own CI job (`cargo test`, `fmt --check`, `clippy -D warnings`).
