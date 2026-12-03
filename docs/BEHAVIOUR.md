# Behaviour and known differences

The CLI's contract: deliberate refusals, documented edges, and the model's
limits. Each item is a decision, not an accident; where an item differs from the
reference tool it says so and why.

## Reports and flags

- **Reports are create-only.** Every page command (`probe`, `graph`, `report`,
  `firmament`, `imprints`, `enchant-plan`/`gear-plan`, `spells`,
  `weapons`/`skills`, `loadout`/`real-dps`) uses `O_CREAT|O_EXCL`: an existing
  file is refused with exit 2 and left untouched, including a hard, symlink or
  dangling alias. Delete the old page or pass a new `--out`.
- **Extra positionals are refused (exit 2), and so is a flag whose name the
  command would silently drop.** Many shared flags are accepted and ignored, so
  a shared command line moves between commands.
- **An invalid `--core`, `--target`, `--star-stat` or `--star-skill` is refused
  globally (exit 2),** even by a command that never reads it (`saves`, `doctor`).
- **`--data` is read only by `probe`, `spell` and `spells`.** Any other command
  refuses it by name.
- **No Firmament disk cache.** A plan is a pure function of build and purse, so
  every run replans, `--refresh` changes nothing, and the card reads the bare
  `Firmament plans` line.
- **`probe` requires an explicit capture file.** Pass the path as the argument or
  with `--data <file>`; a run with neither refuses with exit 2 and one message.
  There is no automatic discovery of a capture folder, so `--old` is accepted
  and ignored. This is a deliberate behaviour change from the reference tool,
  which scanned a fixed folder for the newest capture.

## Save and JSON reading

- **The JSON decode is lossy UTF-8 with repaired surrogate escapes.** An invalid
  byte is U+FFFD, as Node reads a file; a `\uXXXX` escape for an unpaired
  surrogate becomes U+FFFD before `serde_json` parses it. A valid pair and an
  escaped backslash are untouched. Residual: a name carrying a lone surrogate
  loads on both sides and moves no number, but the reference page printed the raw
  unit where this CLI prints U+FFFD.
- **`serde_json` is the parser.** A malformed document's message is the
  parser's, not V8's, and a number past f64 (`1e400`) is a parse error where
  `JSON.parse` gives `Infinity`. Exit codes match.
- **A malformed record stays lenient.** A hand-edited record that a strict reader
  refuses loads here (for example a null entry in an enchantment's `effects`, or
  a non-array `enchantments` read as absent) and the card prints. A save reader
  refusing a file the game's own loader tolerates would be the bug.
- **An inherited name reads as absent, not a panic.** A property read of
  `constructor`, `__proto__`, `toString` and the like answers an absent property
  (and `loot::power_of` an empty power record). Reachable from hand-edited save
  data. Only the label differs where the reference printed a function's text.
- **A field-type magnitude follows the JS chain exactly.** `cws::roll_magnitude`
  returns a `Value`: `?? 0` reads the raw field, every `+` is an ECMAScript `+`
  (so `{10, "20"}` is the number 105), and `-`/`*`/`/` coerce. Every numeric case
  is exact; the all-string case only a synthetic spellbook record can produce is
  the residual.
- **A hand-built Firmament plan pays its keystone prices only when its `totals`
  are the tree's.** The reference attaches the price table to a planner's totals
  object as a hidden symbol. The port re-derives the prices whenever the entries
  equal `treeStats(plan.tree)`; a copied planner totals object that kept the
  entries but lost the symbol would pay prices the reference copy does not - the
  one residual. An empty `totals: {}` adds nothing on both sides.
- **A NaN rank row keeps its generated position.** The reference sorts on a
  comparator that is not a transitive order when a row's `cappedDps`/`dps` is
  NaN, so its own order among the NaN rows is implementation-defined. The port
  sorts the finite rows stably into the slots they held and leaves each NaN row
  where it was generated: the finite rows are the reference's exact order, and
  it cannot panic.
- **A save whose `_mods` channel or `_enchantMods.skillMods` entry is not a
  number is refused by name (exit 2).** A string there would concatenate and a
  boolean would add as 1/0; the port names the offending field instead.
- **Two-nullish DoT settings are "no element", not Fire.** A `continuousDamage`
  entry's `element`/`flag` go through the `=== 0..4` compares and the
  `Number.isFinite(flag)` fallback (`src/cws.js:486-489`, `src/spells.js:285`);
  a nullish element matches no `spellHasFlags` arm (no Fire resistance, no race
  tolerance) and a nullish flag takes the element's own flag. `cws::dot_round`
  models a non-numeric value as NaN so `to_number`'s `null -> 0` cannot turn it
  into Fire.
- **A relay test event's `whole` defaults to true.** `flow.hit(t, { whole:
  outcome.whole, ... })` (`src/relayFight.js:352`, `src/flowState.js:24`) is a
  destructuring default, so an event outcome with no `whole` key is a whole blow.
- **A break runs no visible Breaks payload.** The only `PAYLOAD.Breaks` arm is
  SoulBound's (`systems/enchantments.js:828-840`), whose body calls `ctx.spawnFoe`
  - a host seam the fight's synthetic owner does not carry (`src/durability.js`
  `makeOwner`). The break itself (unequip, the `breaks` record, the survivor
  promotion) is modelled; a host that spawns a foe is outside these vectors.
- **Custom spell records in a save are read by `spell` and `spells` only.** A
  save's `spells` entries are read as the reference reads them: a number is a
  stock index, any other entry is kept whole (a shallow copy, `save.js:283`) and
  priced only when it has an `effects` array (`resolveSpells`, `spells.js:97-104`).
  Cast When Strikes never reads them: its rows price through the launcher's
  `SPELLS.STD` (`src/cws.js`).
- **A weapon `minDamage`/`maxDamage` (or a gear add) at or past 2^53 is refused.**
  Such a range is an `x += 1` loop that can never leave, so the port raises the
  same `RangeError: Invalid array length` (`model_blow::check_stepped_range`, in
  `check_enumeration` and `expected_capped`) before either loop runs, where the
  reference hangs.
- **The program name is `dfo-forge`.** The `doctor` pin line and the report footer
  say `dfo-forge`; the reference says `dfo-dps`. The CLI tests normalise exactly
  that token (`common::product_name`) and compare every other byte. The default
  report page name stays `dfo-dps-report.html`.
- **Hostile input is bounded.** The save read is capped at 64 MiB, the document
  at `js_json::MAX_JSON_NODES` and `value::MAX_PARSE_DEPTH`, and a probe capture's
  per-fight copies at `probe::MAX_PROBE_COPY_BYTES`. `--out` refuses a path
  inside the game's data (`Saves/**` or the launcher's `config.json`).
- **Read-only saves.** There is no game-save writer. `import` is read-only and
  keeps no copy of the save bytes after the character is built.

## Formatting and output

- **Number grouping is en-US, pinned.** Values group with commas; the reference
  followed the host locale. A non-finite value prints `∞`, `-∞` or `NaN`.
- **Pages escape save- and capture-derived text** (the probe, report,
  firmament, spells and graph pages). A safe name's page is byte-identical; a
  hostile name is shown as text.
- **`fmt`/`fmt2`/`pc` reproduce JS `toFixed`/`String`** (a rounded `-0` prints
  unsigned), and `table` measures widths in UTF-16 code units.

## The model's deliberate behaviour

- **A `--save` argument is resolved like `path.resolve`.** `.` components and
  `..` segments are folded lexically, so the same folder is found regardless.
- **`theory` on a reference foe is refused in text mode (exit 2).** The
  reference text card had no HP line for a non-boss target; this CLI prints one
  message and exits 2 before any card. `--json` has no HP line, so it prints the
  document.
- **`--dual` with an off-hand template the game does not know prices the main
  hand alone**, on both the pricing path and the sampled-fight path, rather than
  throwing.
- **A non-integer player count in a probe capture is a `RangeError` (exit 1),**
  the same message a bad fill count raised.
- **An inherited name in `--race`, `--passive` or `--swing` is refused (exit 2)**
  with the same message an unknown value gets.
- **The default build is 0.1.14631** (the audited build, not a live-client
  parity claim); `--game-build 14512` selects the older cut. 14631 changes the
  weapon gear law to a flat add on the roll, removes the axe/blunt half line and
  adds the `brand` loot power. Unmodelled on 14631: the carried-chain ratio
  `e/(1+e+a)`, `duelGearAdd`, the `sigilDueling()` gate, the Gilded item that
  carries `brand` and the defender sigil set.
- **A gear line past the enumeration limit raises a `RangeError` first** instead
  of running to an OOM, so it prices exactly the cards the reference prices.
- **The JSON clone of a scenario omits undefined object keys** and reads
  undefined array entries and non-finite numbers as null; both signs of zero
  become positive zero.

## Limits and unmodelled mechanics

- **Snapshot, fight, relay, relay-ceiling, carried and sampled metrics** are
  named apart. The sampled three (`stochastic-ttk`, `kill-probability`,
  `stochastic-relay`) use seeded fights at the 1,000-trial floor the code
  enforces; their 95% interval is on the mean TTK, not the kill-rate score, and
  ranking pairs seeds with a censoring guard.
- **W-PROC-BUDGET**: the relay fight bills each submitted proc and DoT round as
  its own claim. The card's explicit ceiling and `enchantDps` still price expected
  proc damage before the shared token and purse limits; use the seeded relay
  fight for per-event billing.
- **W-LOOT-CARRY**: the plain card and its deterministic estimates omit the held
  item's percentage remainders. Pricing reads the carried mean; sampled ordinary
  and relay fights track live remainders by default.
- **One 14631 assumption**: the carried-chain ratio a later blow of a chain
  reads is not traced, so the model applies only the flat gear add.
- **Not modelled**: loot set powers and sigils, armour/jewellery powers, Gilded
  records, First Blood, PvP and incoming damage, ordinary wear in the default
  card, geometry, stun, Sundered halves, the multi-body spend sequence and the
  phase-ward lifecycle. A synthetic two-echo build, an unarmed build and bow/gun
  builds are refused by the fight APIs rather than approximated.
- **Relay bodies take no wear** (a relay body is spare gear).
- **The three relay bodies** differ in calibration: the Breach is calibrated,
  the Sky-ketch comes from one solo capture, the Abyss is marked uncalibrated.
  The 3-second phase shield is a declared model parameter, and the 75-second
  Wrath is reported but does not terminate the modelled fight.
- **The paperdoll's `(100 - av) / 5` term** is documented from a vendored
  comment, not executable here; `renownBonus` is an inert stub, so the sidebar
  takes Renown from the caller; a Firmament allocation in a real save is a
  guess; conditional Spell Points after a gear edit are `Unknown` until the save
  is re-read. See [`FORGE-API.md`](FORGE-API.md) for the GUI-facing list.

Treat a number as a game measurement only where the differential and golden
suites cover it.
