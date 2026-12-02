# Usage

This is the long-form workflow guide for **DFO Forge**. The README is the quick
start; `--help` is the complete flag list.

Install once with Rust 1.88+ (no Node needed to use the CLI):

```bash
cargo install --locked --path rust/dfo-cli
dfo-forge --help
```

From a checkout, `./dfo-forge` does the same through the wrapper (it runs
`cargo build --release` first when the binary is missing or stale). The
`node bin/dfo-dps.js` form is the JavaScript **test reference** for the Rust
port; the `import ... from './src/...'` library examples in sections 11-13 are
that reference too, not a supported API. Differences a user notices are listed
in the README (`Pages are create-only`, stricter flags, no Firmament cache).

## 1. Saves and character input

```bash
./dfo-forge saves
./dfo-forge doctor
./dfo-forge doctor --save SAVE4
```

`--save` takes a slot (`SAVE4`, `4`), a save folder, or a `SaveData.txt` path.
Without it the newest save is used. Save discovery uses `DAGGER_USER_DATA` when
set; otherwise it uses the client's platform user-data folder.

`doctor` prints the pinned model, the save it selected, the character and the
active rules (online/offline, path, mastered skills). Use it before reporting a
missing or surprising number.

A save is a snapshot. If the character's gear or gems changed in game, export a
live snapshot from the debug client and pass it as a JSON file:

```bash
./dfo-forge build --save /tmp/live.json --first-blow
```

The live shape the importer understands uses `equipSlots` and `_enchantMods`.
The capture helper is part of a debug client, not this repository. The live
Combat Stats card can include opening effects such as Duelist's Vambrace First
Blood; the simulation excludes that effect (the `--first-blow` flag is the
separate Assassin/Opening Strike scenario).

## 2. Rules and targets

```bash
./dfo-forge build --save SAVE4
./dfo-forge build --save SAVE4 --target tough
./dfo-forge build --save SAVE4 --target breach
./dfo-forge build --save SAVE4 --target boss --health 20000 --armor 60 --traits curbing,warded
```

- `soft`, `tough`, `armoured`, `human` are reference foes.
- `boss` is a generic boss: pass `--health`, `--armor`, `--traits`, `--level`.
- `breach`, `gate`, `ruhn`, `skyketch` and `abyss` are the real relay bodies
  and their per-player allowances. Their default traits come from the game's
  relay selector.
- `gate` and its alias `ruhn` are the solo gate boss, Valkynaz Ruhn.
- `skyketch` is the Sky-ketch Warden: 600 s share per player, a 6.6 s opening
  immunity and The Discord window.
- `abyss` is the Abyss Remnant: the clock puzzle and gold/silver split, with an
  uncalibrated share.
- `--players` and `--blow-x` apply to the relay targets.

Common combat switches:

```bash
./dfo-forge build --save SAVE4 --core classic
./dfo-forge build --save SAVE4 --offline
./dfo-forge build --save SAVE4 --no-rri
./dfo-forge build --save SAVE4 --swing StrikeUp
./dfo-forge build --save SAVE4 --behind
./dfo-forge build --save SAVE4 --backstab 0.5
./dfo-forge build --save SAVE4 --health-share 0.4
./dfo-forge build --save SAVE4 --self-health-share 0.4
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
the drift finding in CHANGELOG-MECHANICS.md, replaces that percent with a flat
add on the roll and has a `brand` loot-power formula. That `brand` arm is
modelled, but the one shipped item that carries it (the Gilded
`retributions-call`) is not modelled as an item, so a real wearer adds nothing
yet; set bonuses (the D4 defender set) are not modelled either. Because that
law re-prices every point, the legal-gear frontier can pick a DIFFERENT split
at either build (a flat add favours weapon-skill points over Critical Strike),
and the planner tables, imprint ratings and loadout rows move with it. Only
the exact string `14512` selects the cut; any other value is refused by the
CLI. `--build` is a different flag (the firmament build id). Pass
`--game-build 14512` to reproduce an older report or a recorded figure.

## 3. Build, rank, report, compare

```bash
./dfo-forge build --save SAVE4 --target breach
./dfo-forge build --save SAVE4 --target breach --json
./dfo-forge rank weapons --save SAVE4 --target breach --top 10
./dfo-forge report --save SAVE4 --target breach --out breach.html
./dfo-forge compare --save SAVE4 --stat strength=110
./dfo-forge compare --save SAVE4 --weapon 121:9
```

`build` prints the per-hit card, hit/crit, damage range, per-swing, DPS,
capped DPS, cap loss and TTK (where the target carries a pool). `rank weapons`
compares the melee templates and materials. `report` writes a standalone HTML
file (default `dfo-dps-report.html`). `compare` re-runs one stat/skill/weapon
change against the same scenario.

## 4. Scale and tradeoff

```bash
./dfo-forge scale --save SAVE4 --stat strength
./dfo-forge scale --save SAVE4 --skill 29 --from 100 --to 200 --step 10
./dfo-forge scale --save SAVE4 --all
./dfo-forge tradeoff --save SAVE4
```

`scale` walks one channel from its current value to its cap, or summarizes
every relevant channel with `--all`. `tradeoff` prints the speed-versus-damage
crossover and the best weapon at several Curbing boss health pools. These are
target-dependent; keep the same target when comparing runs.

## 5. Theory and the legal gear frontier

```bash
./dfo-forge theory
./dfo-forge theory --blade 121 --race redguard
./dfo-forge theory --vampire
./dfo-forge theory --firmament
./dfo-forge theory --gear-lb 250 --gear-cs 370 --blade 123
./dfo-forge theory --json
```

`theory` is a level-45 long-blade ceiling: attributes 100, raw weapon skill and
Critical Strike 200 mastered, online rules and RRI weapon balance. It prints
the stages, cap sheet, stat/skill curves, the long-blade ranking and the best
split of the **legal gear frontier**.

The maximised gear plan is not “30 points on every line”. It is constrained by
the game's line counts, skill kin, bands, Exalted law and the item slots; the
current default profile is shown by `theory --json` (`character.legal`,
`maxLb`, `maxCs`, `damage`). `--gear-lb` and `--gear-cs` take points, not line
counts. `--gear-lines` and `--line-points` are obsolete and only warn.

The current `theory` example at the default Dai-katana is roughly 1066.6
uncapped DPS, 815.4 capped DPS and a 76.0 s relay TTK; the exact figure changes
with the blade, race, stars and target flags.

`--firmament`, `--star-stat name=n`, `--star-skill id=n`, `--star-damage n`
price the Firmament channels. The star page is a channel-coverage plan, not a
proof of the global optimum.

## 6. Weapon ceiling page

```bash
./dfo-forge weapons
./dfo-forge weapons --categories
./dfo-forge weapons --vampire --firmament
./dfo-forge weapons --out /tmp/weapons.html
./dfo-forge skills                     # alias for the same page
```

The page compares every weapon template at the legal max profile, then shows
the family skill curves. It includes dual-wield pairs and the Hand Wraps fist
row. The default output is `weapons.html` (`skills.html` for `skills`).

The page is a ceiling model: the cap, the legal gear frontier and the planner
assumptions are visible in the columns and in `METHOD.md`.

## 7. Imprints and enchant planning

```bash
./dfo-forge imprints
./dfo-forge imprints --family LongBlade
./dfo-forge imprints --sort uncapped
./dfo-forge imprints --out /tmp/imprints.html

./dfo-forge enchant-plan --weapon 123
./dfo-forge enchant-plan --weapon 121 --soul-gem --out /tmp/enchant.html
./dfo-forge enchant-plan --all --cap-aware --soul-gem
./dfo-forge enchant-plan --all --uncapped --soul-gem
```

`imprints` ranks the Reforge's Rare imprint powers per weapon family. An
imprint is a Legendary power of the piece's group; the record's drop-template
list does not restrict which weapon can carry it. The table marks whether a
power is the same hit, an extra hit, another target, or utility.

`enchant-plan` reads the game's enchantment points and fills each piece inside
that budget. A single plan is cap-aware by default; `--uncapped` selects the
theory setup; `--all` prints the per-weapon-type matrix. `--soul-gem` adds the
5,000-point soul-gem channel to every piece. The weapon's condition also limits
how many Cast When Strikes bills it can pay in full; `procsBeforeBreak` reports `floor(condition / 10)` and is labelled
`procsBeforeBreakBasis: "cws-bill-only"` in the JSON of both `build --json` and `enchant --json`. It ignores ordinary weapon wear (paid first, every blow) and is not a count of casts
before the weapon breaks; take break odds and lifetimes from `simulateFights({ durability: true })`.

Pricing reads the **carried** metric when a piece carries a percentage line:
`analyze` reports `carriedPerSwing`, `carriedDps` and `carriedCappedDps` beside
the card's `perSwing`/`dps`/`cappedDps`. The carried figure is the held item's
long-run mean (the line's exact share); the plain card floors each blow.
`imprints`, `enchant-plan` and the real-build rows keep the two labelled apart
(`metric: "carried"`, `cardEnchDps`, `carriedBaseDps` / `cardPlanDps`), and the
`--json` output carries both names.

## 8. Firmament and real loadouts

```bash
./dfo-forge firmament
./dfo-forge firmament --build longblade
./dfo-forge firmament --build bow,destruction --stars 60 --out /tmp/plans.html
./dfo-forge firmament --refresh

./dfo-forge loadout --uncapped
./dfo-forge loadout --cap-aware
./dfo-forge loadout --cap-aware --encounter skyketch
./dfo-forge loadout --cap-aware --all-encounters
./dfo-forge loadout --uncapped --shortlist 5 --trials 1000 --seed 0
./dfo-forge loadout --cap-aware --encounter breach --shortlist 5 --json
```

`firmament` plans the real star tree for `longblade`, `shortblade`, `axe`,
`blunt`, `bow`, `fists`, `destruction` and `tank`. The Rust CLI keeps no
disk cache: every run recomputes (the card starts `Firmament plans`, not the
JavaScript's `N cached, M computed`), and `--refresh` is accepted but changes
nothing. The JavaScript reference caches in `.cache/firmament-plans.json`.

`loadout` chains the real tree, the enchant plan and the best eligible
imprint. The capped side applies the encounter purse: depth `15 × ref`, refill
`3 × ref` per second, a `12 × ref` per-blow cap and a four-claims-a-second
hand. `ref = 5 + level`. The content names are **Breach**, **Sky-ketch** and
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
./dfo-forge spell --save SAVE4 --spell Fireball
./dfo-forge spell --save SAVE4 --spell Wildfire --seconds 60
./dfo-forge spell --save SAVE4 --list
./dfo-forge spell --save SAVE4 --all-spells
./dfo-forge spells --save SAVE4 --out /tmp/spells.html
./dfo-forge spells --theory --potency 30 --pierce 10 --cast-speed 15
./dfo-forge enchant --save SAVE4
```

Spell records come from `ARENA2/SPELLS.STD` through the launcher's
`arena2Path` or `--data <dir>`. The page prices magnitude, saving throws,
school potency, cost, cast recovery and per-tick DoT damage. Mana is treated
as solved unless `--mana-limit` is passed.

`enchant` shows the equipped weapon's Cast When Strikes, Potent Vs and related
rows. CWS is an expected-value model, not a full proc scheduler; the ceiling and
the allowance-sustained figures are printed labelled apart. See the
limitations in the README and the `W-PROC-BUDGET` waiver.

## 10. Graphs and the Combat Probe

```bash
./dfo-forge graph --save SAVE4 --target breach \
  --series stat:strength,stat:speed --from 50 --to 100 --step 5 \
  --out /tmp/stats.html

./dfo-forge graph --theory --series star:strength --from 0 --to 15 --step 1

./dfo-forge probe
./dfo-forge probe some-capture.json
./dfo-forge probe --old
```

`graph` writes a standalone SVG chart (default `graph.html`). Series syntax is
`stat:name`, `skill:id`, `gear:id` or `star:name`. The Y axis is capped DPS
unless `--uncapped` is passed.

`probe` reads a capture produced by the separate Combat Probe mod under
`~/.local/share/dfo-tools/probe-mod`. It is not shipped in this repository.
`--old` reads `captures/old/`; the default reads only the live capture folder.
See `METHOD.md` for the capture fields and the estimate rules.

## 11. Score one build with `objective`

```bash
./dfo-forge objective --theory --target soft
./dfo-forge objective --theory --target soft --health 12000 --objective stochastic-ttk --seed 7 --trials 1000
./dfo-forge objective --theory --target breach --players 3 --health 36000 --objective stochastic-relay --json --samples
```

Choose `snapshot` (default), `fight`, `relay`, `relay-ceiling`,
`stochastic-ttk`, `kill-probability` or `stochastic-relay`. The three relay
objectives require a relay target (`breach` or `gate`); use `stochastic-relay`
to sample that target. `--health` is the **total** pool for this command, not a
per-player amount: `--players` does not multiply an explicit `--health`.
For `stochastic-relay` the sampled pool is one player's share, `--health`
divided by `--players`; the text output prints that share beside the total.
Without an override, the command uses the target's default pool.
With `--theory` the default target is `gate`; explicitly select a non-relay
target such as `soft` for `stochastic-ttk` or `kill-probability`. Those two
objectives (and `loadout --shortlist`) refuse a boss, gate or trait target:
the ordinary fight supports only `soft`, `tough`, `armoured` and `human`.

Sampled objectives default to `--trials 1000` (the minimum), `--seed 0`,
`--max-seconds 900` and `--max-blows 6000` per trial; `--trials` is capped at
1,000,000. `--seconds` is for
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

### Stochastic fight simulation (test reference)

The library API also exposes the seeded, blow-by-blow simulation over the
Stage 3.1 per-blow distribution.

```js
import { simulateFight, simulateFights, simulatePairedFights, pairedFightSeeds } from './src/simulateFight.js';

// ch, target and item are your build, foe and weapon (weaponOf comes from src/model.js)
const scenario = { target, health: 12000, weapon: weaponOf(item), seed: 1 };

// one fight (add trace: true to inspect every blow)
const one = simulateFight(ch, scenario);
one.ttk; one.damageDealt; one.overkill; one.remainingHealth; one.blows;

// a distribution: 2,000 independent fights from one seed stream
const many = simulateFights(ch, { ...scenario, trials: 2000 });
many.ttk.mean; many.ttk.median; many.ttk.p10; many.ttk.p90; many.ttk.ci95;
many.kills; many.censored; many.killProbability; many.damageDealt.mean; many.overkill.mean;
// Summary conventions: `median`/`p10`/`p90` are order statistics (for an even count the median is the LOWER
// middle value, not the average of the two); `ci95` is 1.96 x standard error, a normal approximation that is
// too narrow with few kills. `health` is the pool fought AND the boss's maximum health for a per-hit curbing
// cap (a share of `health`), so keep it equal to the target's own `maxHealth`.
// A horizon-censored fight's `time` and `outputDps` run to its last blow (ordinary) or to `maxSeconds` (relay).

// two builds on the SAME seed list
const seeds = pairedFightSeeds(2000, 7);
const paired = simulatePairedFights([{ id: 'a', ch: a }, { id: 'b', ch: b }], { ...scenario, seeds });
```

- `damageMode: 'capped'` samples the per-hit-capped blow; the default is
  `uncapped`, matching `fight()`.
- Seeded ordinary and relay fights carry percentage remainders per item and
  channel, starting each fight at zero. The sampled objectives forward the
  same scenario: use `carry: false` for the old floor stream. The deterministic
  `fight()` and `fightRelay()` estimates do not track a live remainder. The
  carried tier can map the same seed to a different trace, even on a build
  without a percentage bonus.
- `simulateFight` reports `killDps = health / ttk` and
  `outputDps = damageDealt / time`; a run that reaches `maxSeconds` (or
  `maxBlows`) with the pool alive is **censored** (`ttk: null`).
- `simulateFights` returns `ttk`/`ttkConditional` and `killDps` **conditional
  on a kill**, plus `killProbability` (a Wilson interval) and
  `horizonSeconds`. With censoring, do not read the conditional TTK as an
  unconditional one; the per-trial `rows` keep `kill`, `ttk` and `time`, so a
  Kaplan-Meier fit can be made by the caller if needed.
- A ranged first hit is the upstream machine's: a gun on frame 1 of its 14 fps
  clock, a bow on frame 5 of the classic draw clock (2 when it starts drawn,
  5 with BowDrawback). Stage 3.4.2 refuses bow and gun builds in
  `simulateFight` and `simulateRelayFight`; only the schedule helper still
  resolves the frame for the machine-clock test.
- Axe/blunt mastery, venom and execute rebuild the blow table when the foe's
  health crosses 0.5 or an execute threshold.
- Dual builds follow `dualSchedule`; a Pistolet pair throws instead of being
  approximated. The ordinary sampler includes eligible Cast When Strikes
  direct damage and supported Continuous Damage; CWS with a target per-hit
  cap or scenario boss traits is refused. Ordinary wear is opt-in; live Flow,
  the relay bucket/ward and incoming damage are outside this simulator.
- 1,000 fights at a 12,000 pool take about 3 seconds in Node 22.

## 12. Relay claim engine (test reference)

Stage 3.3 adds a streaming implementation of the relay's per-player claim law. It consumes one claim at a time; it
does not precompute a DPS approximation and keeps no claim history.

```js
import { createRelayClaimEngine } from './src/relayClaim.js';
import { simulateRelayFight, simulateRelayFights } from './src/relayFight.js';

const engine = createRelayClaimEngine({ level: 45, share: 12000 });
const r = engine.claim({ t: 0.5, damage: 700 });
r.accepted; r.got; r.reason; r.capClip; r.bucketClip; r.healthClip;
r.bucketAfter; r.tokensAfter; r.hpAfter;
engine.summary(); // counters + remaining bucket/token state, no history

// a seeded relay fight: Stage 3.2's schedule and Stage 3.1's tier, with the relay's cap/bucket
const fight = simulateRelayFight(ch, {
  target: gateTarget(45, { health: 2000 }), health: 2000, weapon, seed: 7, trace: true,
});
fight.claims; fight.accepted; fight.refused; fight.damageDealt; fight.overkill;
fight.offered; fight.clipped; fight.refusedDamage;
fight.saturated; fight.dryAt; fight.bucket; fight.ttk; fight.killDps;
fight.time; fight.claimTime; fight.lastAttackAt; fight.termination; fight.censored; fight.censoredAt;
```

- `claim({t, damage})` takes `t` in seconds (the source uses milliseconds). A claim is a positive formula blow; a
  zero-damage miss is not a claim and spends no token. The claim is the uncapped sampled blow: the relay's
  `12 x ref` cap is the first cap it meets. Stage 3.4 adds the Potent Vs-miss, Flow and Many Endings cases in §13.
- `fresh: false` models a join to a wounded boss (empty damage bucket). `shieldUntil` is a fixed window in seconds;
  a claim at exactly its end is accepted. Phase-ward lifecycle is not scheduled.
- The engine refuses an unarmed build (the Stage 3.2 schedule guard). Flow and one Many Endings power are added in
  §13; a synthetic two-echo build is refused. Geometry, Sundered halves, Wrath, host/crystal claims, CWS/DoTs, ward
  lifecycle and wear are outside this stage.
- `time` is the fight's elapsed time, independent of the claim clock: the killing claim on a kill, `maxSeconds` when
  the horizon censors the fight, and the last simulated attack when `maxBlows` stops it earlier (a blow-budget stop is
  not reported as the horizon). `claimTime` is the engine's last claim timestamp. `outputDps = damageDealt / time`
  covers every trial (0 when no damage landed, null at zero elapsed); `killDps` remains conditional on a kill. On a
  kill the relay deals exactly the pool, so `outputDps = killDps`; `overkill` is the killing claim's health clip.
- `simulateRelayFights` reports the conditional TTK, `killProbability`, accepted/refused claims, damage, clipping,
  saturation, elapsed time and termination counts across seeded trials. `offered = dealt + clipped + refusedDamage`; a refused
  claim's damage is not in `clipped` because the game never reached the purse.

## 13. Flow and Many Endings in relay fights (test reference)

Stage 3.4 adds the two loot mechanics to `simulateRelayFight`; the claim engine is unchanged.

- **Flow** is global across hands. Stacks expire strictly at `flowUntil`, a whole blow with pre-pull, pre-trait positive formula damage refreshes them for 6 s,
  and the cap is the power's `max` (5). The stack count is read before the blow and passed through
  `blowFightTier`'s `flowStacks` option, which applies it inside `lootBlow`'s percentage. A non-whole off-hand blow
  does not charge Flow; a warded attack neither charges nor claims. A Flow power only rides the hand whose weapon
  carries it.
- **Many Endings** is one echo roll per power on a blow whose final formula damage is positive, at the power's chance
  (10%). The echo is `max(1, round(damage))`, resisted separately from the original blow, and on a relay body it is
  included in the **same** claim (`outcome.blow`), not sent as a second claim. A synthetic two-echo build is refused.
- Claims are sent when the host damage is positive and `Math.round(blow) >= 1`; a Potent Vs miss is a 5-point
  claim, while zero damage sends nothing. The Flow/echo listener gate is the earlier pre-pull, pre-trait formula
  damage (`formulaPositive`), not the rounded/post-trait blow. A warded attack (`t < shieldUntil`) is sampled and discarded; at exactly
  `shieldUntil` it is accepted.
- `simulateRelayFight` returns `flow` (`stacks`, `held`, `until`, `max`, `seconds`), `flowBuilds`, `wardedAttacks`,
  `zeroDamage` and `roundedZero`; each trace claim carries `hit`, `whole`, `echoMask`, `echoHits`, `stacksBefore`,
  `stacksAfter`, `flowUntil` and `flowBuilt`.
- The flow is deterministic (no RNG stream); the echo is part of the existing single `blow` sampler draw, so a build
  with neither mechanic keeps its Stage 3.3 draw sequence.
- Bows and guns are refused until their release/landing timing and ward/Flow behaviour are modelled. A build with
  Many Endings requires `target.relayBody` before the first attack; the check is not deferred to an RNG-dependent
  event.

```js
const r = simulateRelayFight(ch, {
  target: gateTarget(45, { health: 2000 }), health: 2000, weapon, seed: 7, trace: true,
});
r.flow; r.flowBuilds; r.trace[0].stacksBefore; r.trace[0].echoHits;
```

## 14. Outputs and JSON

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

Use `--out <file>` to override. The Rust CLI's page writes are **create-only**:
an existing path is refused with exit 2 and left untouched (the JavaScript
reference truncates it), so delete the old page or choose a new name. Many table
commands accept `--json`; use
`--help` for the exact command. With `--json` stdout is exactly one JSON document
(no text card before it). `enchant`, `scale`, `spell` and `tradeoff` used to print the
text table first and then the JSON; parse their stdout directly now. A command that
writes no file or has no JSON form rejects `--out` / `--json` with exit 2.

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

## 15. First-run troubleshooting

- **`cannot write <file>`**: page writes are create-only. Delete the old page
  or pass a new `--out`; the Rust CLI never truncates an existing file.
- **`cargo: command not found`**: install Rust 1.88+ (`https://rustup.rs`) to
  build the CLI. The JavaScript reference still runs with Node 18+.
- **No saves found**: set `DAGGER_USER_DATA` or pass `--save` explicitly;
  `doctor` prints the path it used.
- **Spell page is empty**: `ARENA2/SPELLS.STD` is not configured; set
  `arena2Path` in the launcher config or pass `--data`.
- **The live card and the tool differ**: the live card can include opening
  effects and a different gear state; use a fresh snapshot and compare the
  same target/uptime.
- **A planner or spell number is unverified**: check
  the waivers before relying on it for a decision.
