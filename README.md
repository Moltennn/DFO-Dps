# DFO Forge

A standalone, read-only combat DPS and build lab for **DFO Online**. It reads a
normal save or a live character snapshot, models the game's combat core against
the pinned upstream client, and helps answer:

- what a build does against a monster, a human, a boss, or the Breach;
- which stats, skills, weapons and materials still matter;
- what an enchant, imprint or Firmament plan is worth;
- how a whole fight and the relay's allowance change the answer.

It is **not a mod**. It does not write to the game, the save, or the store.
It prints tables and writes standalone HTML/JSON files.

> Current source of truth: `Lattymoy/daggerfall-js-source` at
> `a3eb1605ea1dc391b691fe314377458a7e63e483` (2026-11-02). See
> [`docs/SOURCES.md`](docs/SOURCES.md). The JavaScript and the vendored copy of
> that source were removed from this repository; `@a3eb1605` citations in the
> code and docs name that snapshot, and the `last-js` tag (the last revision
> before the removal) still carries the tree they were read from.

## Requirements and installation

- **Rust 1.88 or newer** to build the CLI (`cargo install`). The built
  `dfo-forge` is a single binary with no runtime dependencies; nothing else is
  needed to use it.
- A DFO save is optional for demoing: without `--save`, the newest save under
  the client's user-data folder is used.
- Spell commands need the client's `ARENA2/SPELLS.STD`, found through the
  launcher's `arena2Path` or `--data <dir>`. Without it the spellbook is empty.
- `probe` reads captures from the separate Combat Probe mod; the mod is not in
  this repository.

Install the CLI:

```bash
git clone https://github.com/Moltennn/DFO-Dps.git
cd DFO-Dps
cargo install --locked --path rust/dfo-cli
dfo-forge --help
```

`cargo install --locked` reads the committed `rust/Cargo.lock`, so the build is
reproducible; it compiles `dfo-core` and `dfo-cli` and puts `dfo-forge` in
`~/.cargo/bin`. Nothing is downloaded at run time and no data files are read
from the checkout: the tables are compiled into the binary. The build and its
dependencies are MIT (plus the per-crate licences in `THIRD-PARTY-NOTICES`);
see `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES`, which must travel with any
binary you redistribute.

From a checkout, `./dfo-forge` is a wrapper that runs
`cargo build --release` when the binary is missing or stale, then executes
`rust/target/release/dfo-forge` in your current directory (so a relative `--out`
stays relative to where you ran it). Quiet unless it builds or fails; exit
codes are the CLI's.

```bash
./dfo-forge doctor
```

### Behaviour you will notice

These are deliberate, documented choices, not accidents:

- **Pages are create-only.** Every page command (`probe`, `graph`, `report`,
  `firmament`, `imprints`, `enchant-plan`/`gear-plan`, `spells`,
  `weapons`/`skills`, `loadout`/`real-dps`) refuses an existing output path
  with exit 2 and leaves the file untouched. Delete the old page or pass a new
  `--out`.
- **Strict flags.** Extra positional arguments and flags a command never reads
  are refused by name with exit 2. An invalid `--core`, `--target`,
  `--star-stat` or `--star-skill` is refused even by a command that does not
  use it.
- **`--data` is read only by `probe`, `spell` and `spells`.**
- **No Firmament disk cache.** Plans are recomputed every run, so the card says
  `Firmament plans`, and `--refresh` changes nothing.
- **`theory` on a reference foe exits 2** with one message.
- **Number grouping is always en-US** (commas).
- **Save/config parsing uses `serde_json`**, so a malformed document's message
  is the parser's, and a number past f64 (`1e400`) is a parse error.
- **Probe pages escape capture-derived text.**
- **A malformed save record is read leniently** where a strict reader would
  refuse a file the game's own loader accepts; `tests/save_text_edges.rs` and
  `tests/cli_hardening.rs` pin those edges.

Paths that keep an old name (renaming them would break existing users; they
are left alone):

- The default report page stays `dfo-dps-report.html`.
- The probe mod's capture folder is `~/.local/share/dfo-tools/probe-mod` (the
  mod is not part of this repository).
- The benchmark schema id stays `dfo-dps-benchmark/1` in the historical
  `docs/benchmark/results.json` (deleted with the JavaScript; the id was kept as
  a record in the `last-js` tag, and no Rust command ever read it).

`--save` accepts a slot (`SAVE4`), a save folder, or a path to `SaveData.txt`.
Save discovery honours `DAGGER_USER_DATA`; otherwise it uses the client's
platform user-data location.

## Quick start

```bash
./dfo-forge saves
./dfo-forge doctor --save SAVE4
./dfo-forge build --save SAVE4
./dfo-forge rank weapons --save SAVE4 --target boss --traits curbing --health 5000
./dfo-forge report --save SAVE4 --target breach --out build.html
```

- `saves` lists the saves the client can see.
- `doctor` prints the pinned model, save path, character and active rules.
- `build` is the one-build, one-target card. Its default target is `armoured`.
- `rank weapons` compares weapon templates/materials for this character.
- `report` writes a single-file HTML report.

`--target` accepts the reference foes `soft`, `tough`, `armoured` and `human`,
the synthetic `boss`, or the real relay targets `breach`, `gate`, `ruhn`,
`skyketch` and `abyss`. `--target breach` uses the Breach body at the selected
level (the character's level by default; `--level` overrides it) and its
per-player allowance. `gate` and its alias `ruhn` are the solo gate boss,
Valkynaz Ruhn; `skyketch` is the Sky-ketch Warden (600 s share per player, one
6.6 s opening immunity and The Discord window); `abyss` is the Abyss Remnant
(clock puzzle, gold/silver split, uncalibrated share). `boss` is a generic boss
with the health, armour and traits you pass.

## Commands at a glance

| Command | Purpose |
|---|---|
| `build` | One build against one target; the default command. |
| `objective` | Score one build on a named deterministic or sampled objective. |
| `rank weapons` | Rank melee templates and materials. |
| `report` | HTML report for one build and target. |
| `compare` | Baseline versus one stat, skill or weapon change. |
| `scale` | Stat/skill curve to the caps, or `--all` channels. |
| `tradeoff` | Speed versus damage, and Curbing-boss crossovers. |
| `theory` | Level-45 long-blade ceiling and gear frontier. |
| `weapons`, `skills` | HTML weapon ceiling page; `skills` is an alias. |
| `imprints` | Rank Rare imprints by weapon family. |
| `enchant-plan` | Per-piece enchant budget and priority plan. |
| `loadout` | Tree + enchants + best imprint, per weapon/hold; `--shortlist K` reranks the top melee builds on shared fight seeds. |
| `firmament` | Star-tree plans for the supported builds. |
| `spell`, `spells` | One spell, or an HTML page of damaging spells. |
| `graph` | Standalone SVG line chart of stats, skills or stars. |
| `probe` | Read a Combat Probe capture. |
| `saves` | List saves under the client's user-data folder. |
| `doctor` | Show save, build, ruleset and model information. |

Use `./dfo-forge --help` for every flag, or see
[`docs/USAGE.md`](docs/USAGE.md) for complete workflows and output defaults.

## What is supported

**Supported and exercised by the test suite**

- Save import, live-snapshot import, and the game's combat card model.
- Classic `FormulaHelper` and the PCAAO overhaul, including hit/crit,
  body-part armour, weapon damage, Strength, proficiency, race, two-handed,
  condition, backstab, bows, guns and dual wield.
- Online past-100 weapon mastery, gear skill lines, `damage`/`skill`/`stat`/
  `slayer`/`elemental` lines, and weapon Legendary powers/imprints.
- The six-way swing-direction draw is the default, enumerated exactly.
- Boss traits Curbing, Warded, Bladeturning, Stoneskin, Thorned and the
  elemental proofs, where the target carries them. Wrathful is reported but
  does not terminate the modelled fight.
- Snapshot, whole-fight, relay, relay-ceiling, carried and sampled
  (`stochastic-ttk`, `kill-probability`, `stochastic-relay`) metrics, with
  explicitly named targets. The sampled three use seeded fights at the code's
  1,000-trial floor (the only count enforced; 10,000 is a recommendation for a
  reported mean and 100,000 for a close ranking), carry their horizon and a 95%
  interval on the **mean TTK** (not on the kill-rate score), and rank with
  paired seeds, a censoring guard and a separation flag rather than independent
  noise. Carried is a held item's long-run mean: the percentage lines (mastery,
  slayer/loot powers, the martial path, the Firmament) carry their fraction
  between blows, so pricing reads the exact share rather than the card's
  per-blow floor.

**Supported with important approximations**

- **Cast When Strikes and DoTs.** A CWS row's direct damage is resolved per blow
  in the ordinary fight, with its condition bill when durability is on; in the
  relay fight every proc and every DoT round is its own claim, compared claim
  for claim against the vendored compositor. The card defaults to the
  expected-value allowance run where available and still shows the pre-budget
  `ceilingTotalDps` and `ceilingTotalTtk` separately; see `W-PROC-BUDGET`.
- **Spells** use the live `SPELLS.STD` records, saving throws and school
  potency. Reflection/absorption and some effect families are not modelled.
- **Firmament, enchant-plan, imprint and loadout** are supported planner
  heuristics based on the game's trees/budgets. They are not global-optimum
  proofs and do not all have differential stages.
- **Breach, Sky-ketch and Abyss TTK**: the Breach is calibrated; the Sky-ketch
  comes from one solo capture; the Abyss is marked uncalibrated. The 3-second
  phase shield is a declared model parameter (`A8`), and the 75-second Wrath is
  reported but does not terminate the fight in the model.
- **Live snapshot import** depends on the debug-game shape and is not a
  guarantee against every live-client change.

**Not supported**

- Loot set powers and sigils, armour/jewellery powers, Gilded records.
- Techniques and spells/effects outside the supported spell and CWS paths.
- Duelist's Vambrace **First Blood** (the `--first-blow` flag is the separate
  Assassin/Opening Strike scenario).
- PvP/peer fights, incoming damage and player death.
- Ordinary wear in the default card: durability is an opt-in scenario input,
  and the card's condition bill is the CWS bill only. CWS direct damage and
  supported DoTs are modelled; dynamic Flow stack increments, the relay
  bucket/ward and incoming damage are not, and a Pistolet pair is refused rather
  than approximated. Ranged builds are refused by the fight APIs. Censored runs
  report a kill probability and a conditional TTK; no Kaplan-Meier estimate is
  made.
- The relay fight does not model geometry, Sundered halves, stun/profile hit
  multipliers, Wrath, host/crystal claims, the multi-body spend sequence, or the
  phase-ward lifecycle (a fixed `shieldUntil` is the caller's). Wear needs no
  model (a relay body is `spareGear` and the game wears nothing on it:
  `formulas.js:574`, `enchantments.js:1066-1072` at `last-js`). A
  synthetic two-echo build, an unarmed build, and bow/gun builds are refused
  rather than approximated.
- The full proc/DoT budget. Per-blow ward suppression is the caller-set
  `target.warded` flag, not a derived ward state.
- Elite Breach, and non-English boss-trait seeding.
- Exact reproduction of a live client's frame timing or RNG sequence.

### Unverified mechanics

The pinned source shows the rules below, but live-client parity is unverified.
Source paths are relative to `vendor/upstream/a3eb1605/src/` as it stood at the
pinned snapshot, which is the `last-js` tag (that copy is no longer in this
tree).

- **Missed-frame catch-up:** `scenes/gate/standInSpell.js:122-150` resets the
  clock on idle or backwards frames and bundles due DoT ticks into one claim
  per body per frame. The local relay bills one claim per round. See
  `test/standInSpellCatchUp.test.js` at `last-js` for the oracle cases and the
  known difference; actual frame delivery is unvendored.
- **Round phase and ties:** `scenes/gate/standInSpell.js:115,122` uses
  `Math.floor(now() / COURT_ROUND_MS)` on a 5-second grid
  (`scenes/gate/gateCourt.js:159`, `net/wire.js:240`). The simulator anchors
  rounds at fight `t = 0` (`src/simulateFight.js:447-452` at `last-js`); the
  unvendored host determines the order of a blow and a round due at the same
  time.
- **Stun:** Breaking Dagon's Reckoning sets an 8-second stun; the relay applies
  a 1.5× pre-cap hit multiplier to the stunned whole Warden
  (`net/gate/gateBrain.js:929-930,1331,2106-2109`). The model omits it; the host
  code that times client actions and claim delivery is not vendored.
- **Geometry:** `scenes/gate/gateCourt.js:889-894,1163` checks the player's feet
  against the boss's court. `net/gate/gateBrain.js:1313-1320` checks the incoming
  pose, floor, court and melee reach. The model omits geometry; the live host
  that supplies player positions and detects contact is not vendored.

## Data, outputs and rules

- `build`, `rank`, `compare`, `scale` and `tradeoff` print tables; many also
  accept `--json`.
- HTML pages default to the current directory (`dfo-dps-report.html`,
  `weapons.html`, `skills.html`, `imprints.html`, `enchant-plan.html`,
  `loadouts.html`, `firmament.html`, `spells.html`, `graph.html`,
  `probe.html`). Use `--out <file>` to choose another path.
- The online rule set is on by default; `--offline` uses the offline rules.
  `--core classic` selects the classic combat core.
- A save is a snapshot; live gear and gems can differ. `--save /tmp/live.json`
  accepts a live character snapshot with `equipSlots` and `_enchantMods`.
- No command modifies a game file. Output files are the only writes.

## How it works and how it is checked

The model follows the pinned client's combat code, not a reimplementation from
memory. The per-hit model mirrors the game's Combat Stats card; verification
uses the vendored source's own functions as the oracle, with differential and
golden fixtures recorded while that source was in the tree. The live card is a
useful comparison, not the oracle.

The project names its metrics rather than treating every “DPS” as one number:
**snapshot** (full-health card), **fight** (whole-fight kill rate),
**relay** (allowance applied), **relay-ceiling** (capped offered rate),
**carried** (a held item's long-run mean: the percentage channels' exact share,
which pricing uses), and the sampled **stochastic-ttk** / **kill-probability** /
**stochastic-relay** (seeded fights at the 1,000-trial first-pass floor; the 95%
interval is on the mean TTK, not on the kill-rate score, and ranking pairs the
seeds with a censoring guard). On a target with an allowance, the card also
separates the **ceiling** (`ceilingTotalDps`, `ceilingTotalTtk`: capped weapon
plus the proc sum before the shared budget) from the **allowance-sustained** run
(`claimTotalTtk`, `claimSustainedDps`). `totalTtk` stays null if there is no kill
or no run; `totalDps` uses sustained DPS when the run exists. Ordinary foes keep
their previous totals. See [`METHOD.md`](METHOD.md) for formulas and the
limitations below for what is not verified.

What proves it now, without the JavaScript:

- `cargo xtask gate` runs the whole Rust suite against **committed answers**:
  the frozen golden sample, the three frozen `dfo-core` oracle answers, and one
  CLI snapshot per differential target. Every test runs with a PATH holding only
  `sh` and `head`, so a stray `node` spawn fails instead of passing.
- A snapshot proves what the reference answered when it was recorded (parity
  with that revision), not what the game does. `cargo xtask bless --from rust`
  re-records an intended change and requires a reason for every moved answer.

## Limitations and known gaps

These are recorded as waivers or assumptions, not hidden:

- `W-PROC-BUDGET`: the relay fight bills each submitted proc and DoT round as
  its own claim. The card's explicit ceiling and `enchantDps` still price
  expected proc damage before the shared token and purse limits. The defaults
  on allowance targets use the existing claim schedule, not the sampled proc
  lifecycle; use the seeded relay fight for per-event billing.
- Ward: the `warded` boss trait is a health pool the owner takes first (`bossTake`),
  priced as `WARD_SHARE` of health and checked against the vendored pool and drain; it
  is not the per-blow `target.warded` flag, which is the relay referee's turned blow and
  suppresses the blow powers when a caller sets it. No known divergence is waived here.
  Open and unverified: whether the unvendored host ever copies the trait ward onto
  `target.warded`, and the Firmament's gate (its sky law is a vendored stub).
- `W-LOOT-CARRY`: the plain card and its deterministic estimates, including
  the CLI ceiling, omit the held item's percentage remainders. Pricing reads
  the carried mean; sampled ordinary and relay fights (including sampled
  objectives) track live remainders by default, starting at zero for each fight.
  The carried tier can map the same seed to a different trace.
- Phase-ward duration, Wrath termination and some encounter windows are model
  parameters or uncalibrated.
- Spells, procs, the Firmament application and the planners do not all have
  differential stages yet.

Treat a number as a game measurement only where the differential and golden
suites cover it.

## Development

The Rust workspace is the product; the tooling is a workspace member too, so
development needs Rust and nothing else.

```bash
cd rust
cargo xtask gate            # fmt, clippy, generated lock, manifests, snapshots, the suite (no Node)
cargo xtask gate --quick    # the fast tier: ten heavy suites skipped by name
cargo xtask gate --full     # plus the opt-in slow tier (PLANNERS_SLOW: sampled loadout/real-dps)
cargo xtask bless --from rust          # re-record the CLI snapshots from this binary
cargo xtask snapshots check --from rust  # the same pass, writing nothing
cargo xtask frozen          # verify the committed golden sample against its MANIFEST
cargo xtask data --check    # the generated tables match their lock
cargo xtask dist --check    # the dist pin records and the citations that use them
cargo xtask mutate <file> --tests <suite>   # the mutation run, memory-capped
```

`rust/gate-timings.json` is the gate's own input: it orders the test queue
longest-first and `--record-timings` rewrites it.

The suite covers the combat model, the per-blow distribution, the seeded RNG, the
recorded differential/golden/vendor answers, and the distribution and fight
oracles. Because the reference is committed rather than run, a change to an
answer is a review decision: the gate fails, and only an explicit recorder run
with a reason writes.

`cargo xtask gate --quick` is a quick iteration pass only: it skips ten heavy
suites by name (printed by the run). `cargo xtask gate` is the gate and runs
everything.

## Documentation map

- [`docs/USAGE.md`](docs/USAGE.md) — complete command workflows and examples.
- [`rust/README.md`](rust/README.md) — the Rust port, its milestones, its
  behaviour decisions and the evidence behind each stage.
- [`METHOD.md`](METHOD.md) — combat formulas, cadence, planners and theory.
- [`docs/SOURCES.md`](docs/SOURCES.md) — the upstream pin and provenance.
- [`docs/LOADOUT-BENCHMARK.md`](docs/LOADOUT-BENCHMARK.md) — the loadout
  benchmark as it stood under the JavaScript. **Historical**: it is not ported,
  and its result files and charts were deleted with the JavaScript at the
  `last-js` tag; only the method and `docs/benchmark/HISTORICAL.md` remain.

## License and credits

MIT. See [`LICENSE`](LICENSE), [`NOTICE`](NOTICE) and
[`THIRD-PARTY-NOTICES`](THIRD-PARTY-NOTICES). The combat model follows the
open-source DFO Online client by Lattymoy and Daggerfall Unity's
`FormulaHelper` (MIT, Daggerfall Workshop). Installing the CLI from source needs
nothing beyond Rust and the crates in `rust/Cargo.lock`; if you redistribute a
built `dfo-forge` binary, ship `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES`
with it; `THIRD-PARTY-NOTICES` also says how the statically linked Rust
standard library's own notices are carried.
