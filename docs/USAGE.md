# Usage

This is the long-form workflow guide for **DFO Forge**. The README is the quick
start; `--help` is the complete flag list.

Install once with Rust 1.88+ (nothing else is needed):

```bash
cargo install --locked --path dfo-forge
dfo-forge --help
```

From a checkout, `./dfo-forge.sh` does the same through the wrapper (it runs
`cargo build --release` first, a no-op when the binary is current). The
deliberate differences a user notices (pages are create-only, stricter flags,
no Firmament cache, `probe` needs a named file) are listed in
[`BEHAVIOUR.md`](BEHAVIOUR.md).

## 1. Saves and character input

```bash
./dfo-forge.sh saves
./dfo-forge.sh doctor
./dfo-forge.sh doctor --save SAVE4
```

`--save` takes a slot (`SAVE4`, `4`), a save folder, or a `SaveData.txt` path.
Without it the newest save is used. Save discovery uses `DAGGER_USER_DATA` when
set; otherwise it uses the client's platform user-data folder,
`Daggerfall JavaScript` under `%APPDATA%` on Windows,
`~/Library/Application Support` on macOS, and `$XDG_CONFIG_HOME` (default
`~/.config`) elsewhere. Saves are the folders under `Saves/` that hold a
`SaveData.txt`; the launcher's `config.json` (its `arena2Path` locates
`SPELLS.STD`) sits in the same user-data folder.

`doctor` prints the pinned model, the save it selected, the character and the
active rules (online/offline, path, mastered skills). Use it before reporting a
missing or surprising number.

A save is a snapshot. If the character's gear or gems changed in game, export a
live snapshot from the debug client and pass it as a JSON file:

```bash
./dfo-forge.sh build --save /tmp/live.json --first-blow
```

The live shape the importer understands uses `equipSlots` and `_enchantMods`.
The capture helper is part of a debug client, not this repository. The live
Combat Stats card can include opening effects such as Duelist's Vambrace First
Blood; the simulation excludes that effect (the `--first-blow` flag is the
separate Assassin/Opening Strike scenario).

## 2. Rules and targets

```bash
./dfo-forge.sh build --save SAVE4
./dfo-forge.sh build --save SAVE4 --target tough
./dfo-forge.sh build --save SAVE4 --target breach
./dfo-forge.sh build --save SAVE4 --target boss --health 20000 --armor 60 --traits curbing,warded
```

- `soft`, `tough`, `armoured`, `human` are reference foes.
- `boss` is a generic boss: pass `--health`, `--armor`, `--traits`, `--level`.
- `breach`, `gate`, `ruhn`, `skyketch` and `abyss` are the real relay bodies
  and their per-player allowances. Their default traits come from the game's
  relay selector.
- `breach`, `gate` and `ruhn` name the same body: Valkynaz Ruhn, the Breach
  boss.
- `skyketch` is the Sky-ketch Warden: 600 s share per player, a 6.6 s opening
  immunity and The Discord window.
- `abyss` is the Abyss Remnant: the clock puzzle and gold/silver split, with an
  uncalibrated share.
- `--players` and `--blow-x` apply to the relay targets.

Common combat switches:

```bash
./dfo-forge.sh build --save SAVE4 --core classic
./dfo-forge.sh build --save SAVE4 --offline
./dfo-forge.sh build --save SAVE4 --no-rri
./dfo-forge.sh build --save SAVE4 --swing StrikeUp
./dfo-forge.sh build --save SAVE4 --behind
./dfo-forge.sh build --save SAVE4 --backstab 0.5
./dfo-forge.sh build --save SAVE4 --health-share 0.4
./dfo-forge.sh build --save SAVE4 --self-health-share 0.4
```

`--swing` defaults to the game's six-way click/hold draw; a single direction
can still be pinned for an experiment. `--behind` is 100% back-facing uptime;
`--backstab <0..1>` is a fractional uptime. `--health-share` is the foe's
share for venom/execute and the 14512 Axe/Blunt half line; on the default
`14631` build Axe/Blunt share the sword's single climb term, so it changes
neither. `--self-health-share` is the wielder's share for Berserker/Orc Rage.

`--game-build <14512|14631>` selects the shipped build a weapon card or plan
is priced under (default `14631`, the 0.1.14631 build the model was audited
against; nothing here claims live-client parity). It is read by `build`,
`objective`, `rank`, `report`, `compare`, `scale`, `tradeoff`, `theory`, `graph`
and `enchant`, and by the PLANNERS that forge their own scenario: `imprints`,
`weapons`, `skills`, `enchant-plan`, `gear-plan`, `loadout` and `real-dps`.
Every other command (`firmament`, `probe`, `spells`, `spell`, `saves`,
`doctor`) rejects it rather than ignoring it. `14512` is the vendored cut the
port was first proved against: the weapon gear is a mastery percent, Axe/Blunt
keep their half-line branch, and the `brand` loot power adds nothing. `14631`,
the drift finding in [`BUILD-14631.md`](BUILD-14631.md), replaces that percent with a flat
add on the roll and has a `brand` loot-power formula. That `brand` arm is
modelled, but the one shipped item that carries it (the Gilded
`retributions-call`) is not modelled as an item, so a real wearer adds nothing
yet; set bonuses (the D4 defender set) are not modelled either. Because that
law re-prices every point, the legal-gear frontier can pick a DIFFERENT split
at either build (a flat add favours weapon-skill points over Critical Strike),
and the planner tables, imprint ratings and loadout rows move with it. The CLI
accepts only `14512` and `14631` and refuses any other value. `--build` is a different flag (the firmament build id). Pass
`--game-build 14512` to reproduce an older report or a recorded figure.

## 3. Build, rank, report, compare

```bash
./dfo-forge.sh build --save SAVE4 --target breach
./dfo-forge.sh build --save SAVE4 --target breach --json
./dfo-forge.sh rank weapons --save SAVE4 --target breach --top 10
./dfo-forge.sh report --save SAVE4 --target breach --out breach.html
./dfo-forge.sh compare --save SAVE4 --stat strength=110
./dfo-forge.sh compare --save SAVE4 --weapon 121:9
```

`build` prints the per-hit card, hit/crit, damage range, per-swing, DPS,
capped DPS, cap loss and TTK (where the target carries a pool). `rank weapons`
compares the melee templates and materials. `report` writes a standalone HTML
file (default `dfo-dps-report.html`). `compare` re-runs one stat/skill/weapon
change against the same scenario.

## 4. Scale and tradeoff

```bash
./dfo-forge.sh scale --save SAVE4 --stat strength
./dfo-forge.sh scale --save SAVE4 --skill 29 --from 100 --to 200 --step 10
./dfo-forge.sh scale --save SAVE4 --all
./dfo-forge.sh tradeoff --save SAVE4
```

`scale` walks one channel from its current value to its cap, or summarizes
every relevant channel with `--all`. `tradeoff` prints the speed-versus-damage
crossover and the best weapon at several Curbing boss health pools. These are
target-dependent; keep the same target when comparing runs.

## 5. Theory and the legal gear frontier

```bash
./dfo-forge.sh theory
./dfo-forge.sh theory --blade 121 --race redguard
./dfo-forge.sh theory --vampire
./dfo-forge.sh theory --firmament
./dfo-forge.sh theory --gear-lb 250 --gear-cs 370 --blade 123
./dfo-forge.sh theory --json
```

`theory` is a level-45 long-blade ceiling: attributes 100, raw weapon skill,
Critical Strike and Backstabbing 200 mastered, online rules and RRI weapon
balance. It prints the push stages, the cap sheet, the attribute, skill and gear
curves, the Firmament tables, the **legal gear frontier** with its default
maximum, the long-blade ranking and the gate result.

The maximised gear plan is not “30 points on every line”. It is constrained by
the game's line counts, skill kin, bands, Exalted law and the item slots; the
current default profile is shown by `theory --json` (`character.legal`,
`maxLb`, `maxCs`, `damage`). `--gear-lb` and `--gear-cs` take points, not line
counts. `--gear-lines` and `--line-points` are obsolete and only warn.

With the defaults (a Dark Elf with a Daedric Dai-katana against the level-45
gate: 12,000 HP, 600 per-hit cap), the legal maximum is 320 weapon skill /
282 Critical Strike / damage 38%, and the `Legal gear + damage line` stage
reports 1367.8 uncapped DPS, 821.2 capped DPS and a 76.0 s TTK. The exact
figures change with the blade, race, stars and target flags.

`--firmament`, `--star-stat name=n`, `--star-skill id=n`, `--star-damage n`
price the Firmament channels. The star page is a channel-coverage plan, not a
proof of the global optimum.

## 6. Weapon ceiling page

```bash
./dfo-forge.sh weapons
./dfo-forge.sh weapons --categories
./dfo-forge.sh weapons --vampire --firmament
./dfo-forge.sh weapons --out /tmp/weapons.html
./dfo-forge.sh skills                     # alias for the same page
```

The page compares every weapon template at the legal max profile, then shows
the family skill curves. It includes dual-wield pairs and the Hand Wraps fist
row. The default output is `weapons.html` (`skills.html` for `skills`).

The page is a ceiling model: the cap, the legal gear frontier and the planner
assumptions are visible in the columns and in [`METHOD.md`](METHOD.md).

## 7. Imprints and enchant planning

```bash
./dfo-forge.sh imprints
./dfo-forge.sh imprints --family LongBlade
./dfo-forge.sh imprints --sort uncapped
./dfo-forge.sh imprints --out /tmp/imprints.html

./dfo-forge.sh enchant-plan --weapon 123
./dfo-forge.sh enchant-plan --weapon 121 --soul-gem --out /tmp/enchant.html
./dfo-forge.sh enchant-plan --all --cap-aware --soul-gem
./dfo-forge.sh enchant-plan --all --uncapped --soul-gem
```

`imprints` ranks the Reforge's Rare imprint powers per weapon family. An
imprint is a Legendary power of the piece's group; the record's drop-template
list does not restrict which weapon can carry it. The table marks whether a
power is the same hit, an extra hit, another target, or utility.

`enchant-plan` reads the game's enchantment points and fills each piece inside
that budget. A single plan is cap-aware by default; `--uncapped` selects the
theory setup; `--all` prints the per-weapon-type matrix. `--soul-gem` adds the
5,000-point soul-gem channel to every piece. The weapon's condition also limits
how many Cast When Strikes bills it can pay in full; `procsBeforeBreak` reports
`floor(condition / 10)` and is labelled `procsBeforeBreakBasis: "cws-bill-only"`
in the JSON of both `build --json` and `enchant --json`. It ignores ordinary
weapon wear (paid first, every blow) and is not a count of casts before the
weapon breaks; no command prices break odds or a weapon's lifetime.

Pricing reads the **carried** metric when a piece carries a percentage line:
`analyze` reports `carriedPerSwing`, `carriedDps` and `carriedCappedDps` beside
the card's `perSwing`/`dps`/`cappedDps`. The carried figure is the held item's
long-run mean (the line's exact share); the plain card floors each blow.
`imprints`, `enchant-plan` and the real-build rows keep the two labelled apart
(`metric: "carried"`, `cardEnchDps`, `carriedBaseDps` / `cardPlanDps`), and the
`--json` output carries both names.

## 8. Firmament and real loadouts

```bash
./dfo-forge.sh firmament
./dfo-forge.sh firmament --build longblade
./dfo-forge.sh firmament --build bow,destruction --stars 60 --out /tmp/plans.html
./dfo-forge.sh firmament --refresh

./dfo-forge.sh loadout --uncapped
./dfo-forge.sh loadout --cap-aware
./dfo-forge.sh loadout --cap-aware --encounter skyketch
./dfo-forge.sh loadout --cap-aware --all-encounters
./dfo-forge.sh loadout --uncapped --shortlist 5 --trials 1000 --seed 0
./dfo-forge.sh loadout --cap-aware --encounter breach --shortlist 5 --json
```

`firmament` plans the real star tree for `longblade`, `shortblade`, `axe`,
`blunt`, `bow`, `fists`, `destruction` and `tank`. There is no disk cache:
every run recomputes (the card starts `Firmament plans`), and `--refresh` is
accepted but changes nothing.

`loadout` chains the real tree, the enchant plan and the best eligible
imprint. The capped side applies the encounter purse: depth `15 × ref`, refill
`3 × ref` per second, a `12 × ref` per-blow cap and a four-claims-a-second
hand. `ref = 5 + level`, with the level clamped to 1-60. The content names are **Breach**, **Sky-ketch** and
**Abyss**; the Abyss is marked uncalibrated.

`--shortlist K` takes the K highest deterministic **total-DPS** melee rows
per target (no bows, guns or fists). It keeps each row's enchant plan and
imprint, then reranks the candidates on the same seed list. Uncapped uses the
level-45 tough reference foe (100 HP) and defaults to `stochastic-ttk`; use
`--objective kill-probability` to rank by the fraction of trials that kill.
Capped uses the selected encounter's relay body and only `stochastic-relay`.
With both modes on, each uses its own default and is ranked separately;
select one mode when passing `--objective` explicitly.

Sampled kill rate is pool / mean TTK **of kills only**. The table shows kill
probability and a 95% interval for mean TTK (seconds) or kill probability,
depending on the objective. Paired separation compares adjacent rows (TTK on
seeds both kill, or kill indicators for `kill-probability`). If Wilson
intervals for kill probability don't overlap, kill rate is a tiebreaker
behind kill probability. `--trials` defaults to 1000 (the minimum), `--seed`
to 0, `--max-seconds` to 900 and `--max-blows` to 6000. An invalid K, trial
count or mode/objective pairing exits with status 2. `--shortlist 0` (default)
keeps the original table and HTML; a shortlist prints results only. `--json`
returns an array with one ranking per target; add `--samples` for per-seed data.

Both samplers include the melee blows and eligible Cast When Strikes direct
damage and supported Continuous Damage rounds. The relay applies its
allowance to those claims and tracks live Flow. The shortlist doesn't model
wear or phase-ward timing. Deterministic total DPS includes modeled proc DPS
(shown separately); in relay mode that figure is before the allowance. It's
not a prediction of sampled kill rate.

## 9. Spells and weapon enchantments

```bash
./dfo-forge.sh spell --save SAVE4 --spell Fireball
./dfo-forge.sh spell --save SAVE4 --spell Wildfire --seconds 60
./dfo-forge.sh spell --save SAVE4 --list
./dfo-forge.sh spell --save SAVE4 --all-spells
./dfo-forge.sh spells --save SAVE4 --out /tmp/spells.html
./dfo-forge.sh spells --theory --potency 30 --pierce 10 --cast-speed 15
./dfo-forge.sh enchant --save SAVE4
```

Spell records come from `ARENA2/SPELLS.STD` through the launcher's
`arena2Path` or `--data <dir>`. A usable launcher config wins: `--data` is read
only when the launcher has none. The page prices magnitude, saving throws,
school potency, cost, cast recovery and per-tick DoT damage. Mana is treated
as solved unless `--mana-limit` is passed.

`enchant` shows the equipped weapon's Cast When Strikes, Potent Vs and related
rows. CWS is an expected-value model, not a full proc scheduler; the ceiling and
the allowance-sustained figures are printed labelled apart. The procs are
priced from the launcher's `SPELLS.STD` (`enchant` does not read `--data`). See
the limits in [`BEHAVIOUR.md`](BEHAVIOUR.md) and the `W-PROC-BUDGET` waiver in
[`WAIVERS.md`](WAIVERS.md).

## 10. Graphs and the Combat Probe

```bash
./dfo-forge.sh graph --save SAVE4 --target breach \
  --series stat:strength,stat:speed --from 50 --to 100 --step 5 \
  --out /tmp/stats.html

./dfo-forge.sh graph --theory --series star:strength --from 0 --to 15 --step 1

./dfo-forge.sh probe some-capture.json
./dfo-forge.sh probe --data some-capture.json --json
```

`graph` writes a standalone SVG chart (default `graph.html`). Series syntax is
`stat:name`, `skill:id`, `gear:id` or `star:name`. The Y axis is capped DPS
unless `--uncapped` is passed.

`probe` reads ONE capture file that you name, produced by the separate Combat
Probe mod (not part of this project). There is no automatic discovery: pass the
path as the argument or with `--data <file>`, or the command refuses with exit
2. See `docs/METHOD.md` for the capture fields and the estimate rules.

## 11. Score one build with `objective`

```bash
./dfo-forge.sh objective --theory --target soft
./dfo-forge.sh objective --theory --target soft --health 12000 --objective stochastic-ttk --seed 7 --trials 1000
./dfo-forge.sh objective --theory --target breach --players 3 --health 36000 --objective stochastic-relay --json --samples
```

Choose `snapshot` (default), `fight`, `relay`, `relay-ceiling`,
`stochastic-ttk`, `kill-probability` or `stochastic-relay`. The three relay
objectives require a relay body (`breach`/`gate`/`ruhn`, `skyketch` or
`abyss`); use `stochastic-relay` to sample that target. `--health` is the **total** pool for this command, not a
per-player amount: `--players` does not multiply an explicit `--health`.
For `stochastic-relay` the sampled pool is one player's share, `--health`
divided by `--players`; the text output prints that share beside the total.
Without an override, the command uses the target's default pool.
With `--theory` the default target (`armoured`) is priced as the Breach, a
relay body; explicitly select a non-relay
target such as `soft` for `stochastic-ttk` or `kill-probability`. Those two
objectives (and `loadout --shortlist`) refuse a boss, gate or trait target:
the ordinary fight supports only `soft`, `tough`, `armoured` and `human`.

Sampled objectives default to `--trials 1000` (the minimum), `--seed 0`,
`--max-seconds 900` and `--max-blows 6000` per trial. The `--trials` flag check
accepts up to 1,000,000, but the sampler runs at most 100,000 trials
(`simulate_fight::MAX_FIGHT_SEEDS`) and refuses a larger count with exit 2.
`--seconds` is for
spell sustain, not fight simulation. The text reports kill probability with
a Wilson 95% interval and mean time to kill (TTK) with a 95% interval over
the trials that kill. The sampled kill-rate score is pool divided by that
conditional mean, not an unconditional fight rate. If no trial kills, there
is no mean TTK to report. The interval is a normal approximation (1.96 standard
errors): with fewer than 30 kills treat it as a rough guide only, since one kill
gives a zero-width interval. The text prints the kill count beside it. `--json` includes the
summary and target assumptions; add `--samples` for the per-seed rows.
Carry is on by default; `--no-carry` selects the stateless floor sampler. The
shortlist (`loadout --shortlist`) always samples with carry, so `--no-carry`
there exits with status 2. Deterministic objectives print `Carry: n/a`.

### What the sampled objectives model

The sampled objectives run the project's own seeded, blow-by-blow simulation over
the per-blow distribution. One fight is a sequence of blows at full-health-state
cost; a batch runs independent fights from one seed stream and reports the
distribution (`ttk.mean`, `median`, `p10`, `p90`, `ci95`, kills, censored,
`killProbability`, and the damage/overkill means). Summary conventions:

- `median`/`p10`/`p90` are order statistics; for an even count the median is
  the LOWER middle value, not the average of the two.
- `ci95` is 1.96 x standard error, a normal approximation that is too narrow
  with few kills.
- `health` is the pool fought AND the boss's maximum health for a per-hit
  curbing cap (a share of `health`), so keep it equal to the target's own
  `maxHealth`.
- A horizon-censored fight's `time` and `outputDps` run to its last blow
  (ordinary) or to `maxSeconds` (relay).
- Paired ranking runs two builds on the SAME seed list, so a difference is
  paired rather than independent noise.

The per-hit-capped blow is what the relay's own cap meets first; the un-capped
blow is the default for an ordinary fight. Seeded ordinary and relay fights carry
percentage remainders per item and channel, starting each fight at zero;
`--no-carry` selects the stateless floor stream. The deterministic objectives do
not track a live remainder. Axe/blunt mastery, venom and execute rebuild the blow
table when the foe's health crosses 0.5 or an execute threshold. A dual build
follows the exchange's schedule, and a Pistolet pair is refused rather than
approximated. CWS with a target per-hit cap or scenario boss traits is refused.
Ordinary wear is opt-in in the library; no CLI objective turns it on, and live
Flow, the relay bucket/ward and incoming damage are outside this simulator.

## 12. Relay claims, Flow and Many Endings

The relay objectives (`relay`, `relay-ceiling`, `stochastic-relay`) and the
loadout shortlist run the relay's per-player claim law: one claim at a time,
against the per-hit cap, the shared damage purse, the refill rate and the
four-token hand. A claim is a positive formula blow; a zero-damage miss is not a
claim and spends no token. `--players` sets the share; a phase shield is charged
as its full window, and only the claims that fall strictly inside it are lost.

**Flow** is global across hands and refreshes on a whole blow with pre-pull,
pre-trait positive formula damage; a non-whole off-hand blow does not charge it
and a warded attack neither charges nor claims. **Many Endings** is one echo roll
per power on a positive blow, resisted separately and, on a relay body, included
in the **same** claim. A synthetic two-echo build is refused. Bows and guns are
refused until their release/landing timing is modelled, and a build with Many
Endings requires a relay body before the first attack. The relay's own law, its
constants and the health-dependent claim are in [`METHOD.md`](METHOD.md); the model's
declared gaps are in [`WAIVERS.md`](WAIVERS.md).

## 13. Outputs and JSON

HTML pages default to the current directory:

| Command | Default file |
|---|---|
| `report` | `dfo-dps-report.html` |
| `weapons` | `weapons.html` |
| `skills` | `skills.html` |
| `imprints` | `imprints.html` |
| `enchant-plan` | `enchant-plan.html`; `--all` → `enchant-plans.html` |
| `loadout` | `loadouts.html` |
| `firmament` | `firmament.html` |
| `spells` | `spells.html` |
| `graph` | `graph.html` |
| `probe` | `probe.html` |

Use `--out <file>` to override. Every page write is **create-only**: an
existing path is refused with exit 2 and left untouched, so delete the old page
or choose a new name. Many table commands accept `--json`; use `--help` for the
exact command. With `--json` stdout is one JSON document with no text card
before it, so `enchant`, `scale`, `spell` and `tradeoff` (which once printed
the text table first) can be parsed directly. The one exception is
`spell --all-spells --json`, which keeps the reference tool's output: the price
table, then the document. A command that writes no file or has no JSON form
rejects `--out` / `--json` with exit 2, and so do `scale --all --json` and
`spell --list --json`.

`build --json` and `enchant --json` carry the **ceiling vs claim** split in
`result`. These commands use the plain card and its deterministic
claim estimate, not seeded fights. On a target with an allowance, `totalTtk` is
`claimTotalTtk`: null if the run cannot kill or was unavailable, never a
ceiling fallback. `totalDps` is `claimSustainedDps` if there is a run, even on a
no-kill result; otherwise DPS stays on the ceiling. Ordinary foes retain the
old totals. Use `ceilingTotalDps` and `ceilingTotalTtk` for the pre-budget
figures (`build` also exports the `totalTtkCapOnly` alias). `build` exports the
unchanged band as `ceilingTotalDpsMin`/`ceilingTotalDpsMax`; its default
`totalDpsMin`/`totalDpsMax` are null when the default is sustained.

The text distinguishes `no kill` (censored run) from `no allowance run`.
`build` names the ceiling beside the allowance TTK and shows a direction-aware
`Ceiling vs allowance` note for gaps over 1% or when only the ceiling has a kill.
Without an allowance the row is labelled `Time to kill (per-hit-capped ceiling)`.

## 14. First-run troubleshooting

- **`cannot write <file>`**: page writes are create-only. Delete the old page
  or pass a new `--out`; the Rust CLI never truncates an existing file.
- **`cargo: command not found`**: install Rust 1.88+ (`https://rustup.rs`) to
  build the CLI.
- **No saves found**: set `DAGGER_USER_DATA` or pass `--save` explicitly;
  `doctor` prints the path it used.
- **Spell page is empty**: `ARENA2/SPELLS.STD` is not configured; set
  `arena2Path` in the launcher config or pass `--data` (read only when the
  launcher has no usable config).
- **The live card and the tool differ**: the live card can include opening
  effects and a different gear state; use a fresh snapshot and compare the
  same target/uptime.
- **A planner or spell number is unverified**: check
  [`WAIVERS.md`](WAIVERS.md) before relying on it for a decision.
