# Mechanics changelog

Every change to a calculation goes here: what the game does (with a source
reference), what changed, which test proves it, and which outputs moved.

Format: newest first. A change that only refactors code without moving a number
does not belong here (use the commit message).

This changelog records the Rust port onward. Entries for the earlier JavaScript
tool are at the git tag `last-js`. Citation paths resolve as
[`docs/SOURCES.md`](docs/SOURCES.md) describes.

## CLEANUP-TEXT: `probe` needs a named capture, and the help text names the product (2026-12-03)

**No number moved.** Two user-facing text decisions:

- **`dfo-forge probe` now requires an explicit capture file.** The automatic
  discovery of the newest capture under `~/.local/share/dfo-tools/probe-mod` is
  gone (with its folder scan and `capturedAt` ordering). A run with no argument
  and no `--data` exits 2 with `probe: a capture file is required: pass the path
  as the argument or with --data <file>`. `--old` is accepted and ignored. This
  is a deliberate behaviour change from the reference CLI; the port no longer
  scans a private folder. Pinned by
  `dfo-forge/tests/probe.rs::probe_requires_a_capture_file`; the old discovery
  tests now replay the recorded reference answers and assert the refusal.
- **The `--help` text and the module docs name the product, not the reference.**
  The strings that said "the JS `printBuild` card", `src/report.js`, the
  `.cache/firmament-plans.json` disk cache and the probe capture folder are
  rewritten in product terms (the one-build card, the single-file report page,
  "no cache counts", "the capture file you name"). No runtime line a user sees
  besides the probe requirement changed; the page-write and refusal lines are
  unchanged.

**Outputs moved: none.** No stored answer changes. The probe tests keep replaying the recorded reference calls (the
folder scan's answers) and assert the new refusal on the Rust side; the `--help` text is only ever replayed inside a
stored `js` call whose value is not compared, so the snapshots and the frozen answers stay byte-identical. Pinned by
`dfo-forge/tests/probe.rs::probe_requires_a_capture_file` and the rewritten discovery tests.

## TEXT-14631: the gear-law labels and the build id a card shows (2026-12-02)

**No number moved.** This entry records user-facing TEXT, because the audit found the notes describing the shipped
gear law were wrong. The formulas were right; the labels were not.

- **The gear add IS scaled by percentages.** `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:234707@0.1.14631` is
  `wy(r,Sy(s+Math.floor(i()*(c+1-s)),e,r,t,i))+n`: the weapon damage percent wraps roll+add
  (`Math.trunc(t*(1+n/100))`, `dist:lootRarity-B3D_-YTh.js:153d9b8d3930c25d:87545@0.1.14631`), and mastery
  (`dist:weaponMastery-AR4ipaqT.js:9f201d8ae37fa0b8:1760@0.1.14631`) and loot
  (`dist:lootPowers-Dm823tWJ.js:f7eb7a0c6af4da01:3835@0.1.14631`) each take their percent of the running blow. The old
  "no percent scales it" note was wrong about the game AND about this model, which always applied them.
- **`Sy` has two call sites, one per core** (`Ob` classic, `wSt` PCAAO via its import `Eee`), not one. The old "only
  call site" note was wrong; the behaviour (per blow, both cores) is unchanged.
- **The breakdown row is `Mastery`, for both builds.** It was `mastery / gear`; at 14512 it is the mastery percent
  including the gear channel, at 14631 the past-100 climb alone (the gear is its own flat-add row). One wording, or the
  JS and the Rust labels disagreed in one of the two cases.
- **`build --json` carries `ruleset.build`**, the report ruleset ends ` / build N`, and `doctor`'s pin line ends
  ` | build N`, so a number's build is visible without re-running with `--game-build`.
- **Theory text**: the "formula cap" sentence now says the 14631 build has no 320% cap (the row is omitted) instead of
  the old phrasing, and the gear-skill sentence no longer claims a percent is "gone" on one build while converting on
  the other; `live build` became `14631 build`/`audited build` everywhere a user reads it.
- **Set bonuses are not modelled** (the D4 defender set), now said in `docs/BUILD-14631.md`, `model_blow.rs` and
  `docs/USAGE.md`.

**Outputs moved.** The CLI snapshots were re-recorded from the JavaScript with
`cargo xtask bless --moved build,cli_audit_edges,cli_firmament,cli_flag_matrix,cli_graph,cli_imprints,cli_report,cli_scale,cli_theory,doctor,game_build,report,save_text_edges,weapons --reason TEXT-14631`:
14 targets, 55 test cases (396 calls). Decoded comparison against the previous commits shows the only changes
are the `Mastery` label, the `ruleset.build` key, the report ` / build N` suffix, the doctor ` | build N` suffix, the
`--game-build` help line and the two theory sentences (the formula-cap one, and the gear-skill one which has a variant
per build); every number is identical. 14512 output moved COSMETICALLY
only (the label, the new keys/suffixes and the help line), by the owner's decision; the 14512 text digest moved for the
label alone (`271f99f4…489c` -> `a95ba758…a9b7`, the JS's own bytes), and the JS's own
`test/fixtures/defaultFlip14512.json` re-captured its four label/page cases. Eight recorded files hold a 14512 call (37
calls, 17 cases). Four moved, only by those labels/keys: `build` (the two `--game-build 14512` theory tests),
`cli_theory::the_shipped_build_moves_the_cap_sheet_and_the_formula_cap_row`,
`cli_report::report_threads_the_shipped_build_into_the_page` and three `game_build` cases. Four are byte-identical:
`objective::the_shipped_build_reaches_the_objective_scenarios`, two `planner_shortlist` cases, four `planners` and three
`planners_slow`, so their numbers are provably untouched. The other 29 recorded targets read no 14512 call.

## WEAR-14631: the weapon wears on `trunc(T * s)`, and Retribution's Call resolves to its brand (2026-11-30)

**Source.** Readable only in the shipped 0.1.14631 build, so cited `dist:` (the weaker class) and a
**drift finding**, valid for local-invariant tests only. Every offset below is a **character** offset (the chunks are one
minified line; some byte offsets were mistaken for character ones in the sandbox report and are corrected here).

- `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:229764@0.1.14631`
  `Sy()`: `a=by(...); xy=a>0?Math.max(0,e)/Math.max(1,e+a):1` - the ratio `s = a > 0 ? max(0, raw)/max(1, raw+a) : 1`
  on the RAW roll (before `damagePct`, `bonusDamage`, Strength and the material).
  `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:229855@0.1.14631`
  `Cy()` reads and resets it to 1.
- `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:235370@0.1.14631`
  `Pb()`: `l(r,e,Math.trunc(n*s))` for the attacker's weapon, `n` the blow `T`; the shield/armour arms get `T`.
  `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:235735@0.1.14631`
  is that hand-off. The leaf's floor is
  `dist:spellcast-EF3EGbYP.js:03aaae5902c8daf4:235693@0.1.14631`
  `r===0&&Py(20,a())&&(r=1)`, with no check on `n`; `Pb` returns early only for no weapon or `T<=0`, so the floor's gate
  is **`T > 0`**, not `trunc(T*s) > 0`.
- `dist:worldTick-BQ30mT63.js:2c6e1abc9d3d4e8c:5947223@0.1.14631`
  `wSt()` is the live tail;
  `dist:worldTick-BQ30mT63.js:2c6e1abc9d3d4e8c:5959082@0.1.14631`
  passes `Cee(e,t,x,te,ne,…)` the POST-armour, POST-off-hand-share blow (`x=le(x)`), so `T` is after the target's
  defence and the off-hand share - unchanged behaviour. (These two were byte offsets 5947282/5959141 in the report; the
  character offsets are these.)
- **Retribution's Call:**
  `dist:gilded-Y3NI2aeu.js:929d29ab11db7597:34919@0.1.14631`
  `Gn` is the Gilded record `retributions-call`'s power: `{name:'Retribution', kind:'brand', element:'fire', flat:8}`.
  `powerIdsOf` already requires the gilded rarity and the `brand` damage arm is 14631-only, so 14512 cannot move.

**What changed.** `durability.blowWearScaled(T, wd, rolls)` wears on `wd` but floors on `T > 0`; `blowWear` delegates
with `wd = T`. `model.gearWearRatios` gives one ratio per (add, roll) PAIR; `blowOutcomes` reads a blow's pair with
`floor(r / (cards.length / ratios.length))` (the enemy-type bonus is the card's innermost fold) and puts the ratio on each
landed atom (`wearRatio`, null on a miss / 14512 / no add). `mergeToFightTier`/`mergeToCarryTier` take `{ wearSplit }`
(set only by `simulateFight` for durability): after the ordinary merge and sort each row splits into sub-rows grouped by
wear key across the whole row (`(T, trunc(T*s))`, or `(T, s)` for carry) in first-appearance order. `simulateFight` keeps
the `T > 0` gate and computes `wd = wearRatio === null ? T : trunc(T*s)`. The JS oracle (`src/`) got the same change, so
the differential, frozen vectors and snapshots stay valid. `loot::power_of` maps `retributions-call` before its `Null`
fallback.

**No 14512 or no-gear number moves:** with no gear add the ratio is null, the split is skipped and the fight wears on
`T` as before; the brand arm is 14631-only.

**Tests (red first).** JS `test/weaponWear14631.test.js` (12 cases) and `test/build14631.test.js` "Retribution's Call
resolves to its brand power"; Rust `dfo-core/tests/ported_weapon_wear.rs` (9 cases) plus the vector families
`fight_split`/`carry_split`/`merge_wear*` in `dfo-core/tests/blow_outcomes.rs` and the wear fight cases in
`dfo-core/tests/simulate_fight.rs`. Red: with the old sources the ratio/merge/fight tests fail (`wearRatio` absent,
`roll 0.99 wears nothing` → `237`, an enemy-type bonus wider than one panics the port on an out-of-bounds ratio index,
A/B/A splits into three runs); the fight's only-old-wear line fails `a scaled fight wears on trunc(T*s)`; the
Retribution case fails outright. Green after: JS 913 pass; Rust gate `747 passed`.

**Spec cases (T, raw roll, add → wd, wear).** T=120 r=10 a=37 → wd 25, wear 3 (was 12); T=24 → wd 5, wear 1, no draw;
T=23 [0.199/0.2] → wd 4, wear 1/0; T=120 r=1 a=250 [0.0/0.99] → wd 0, wear 1/0 (was 12); T=0 → nothing, no draw.

**Outputs moved.** Rust frozen sample: `blow_outcomes.txt.gz` (each tier head gains a `ratios` list of its distinct
wear ratios and each atom a pair INDEX into it, so the sample stays under 30 MiB; the split tiers and the `merge_wear*`
rows inline the ratio as a 26th field), `simulate_fight.txt.gz` (durability traces gain `wearRatio`; 9 new hand-written
`script` wear cases - a plain 0.199/0.2 pair, a group-bonus 0.0/0.99 pair (bonus width asserted = 10), a landed-T=0
0.199/0.2 pair, a dual break+promotion, a carry+flow case and the 14512 twin - plus one `single` bow case proving the
ranged path is refused) and their `module`/`kind` rows (`KIND-BRANCH.lock` also re-locked) in
`tests/frozen/MANIFEST`. The total is 29.7 MiB, inside the owner-fixed 20-30 MiB band (`SIZE_MAX` 30). The
`blow_outcomes` bonus record's `fight_split` head carries 104 distinct ratios (the width every landed atom indexes).
CLI snapshots (JS stack-trace line numbers only, no values):
`cli_audit_edges::objective_range_error_exits_two`,
`game_build::a_gear_line_past_the_js_enumeration_limit_crashes_like_the_js`,
`objective::objective_engine_refusals_crash_like_the_js_cli`. Pins: `worldTick-BQ30mT63.js`
(`2c6e1abc9d3d4e8c9a935843162d474e1ef5deaeaa77555964448b6e308e89b6`, 6034796 bytes) and the wear laws added to both
`dist-pins` records. Both suites were green at `last-js`.


## GUARD-CAPS: a save's Willpower, a probe chart per fight, and the batch, JSON and echo caps (2026-11-30)

Audit follow-up (crash and hang findings), one writer. Every item is a guard or a linear-time rewrite; no number moves on
any input the JavaScript prices, and the existing vectors and snapshots prove it (unchanged). Spellings of the sources:
`src/target.js:143-169`, `src/model.js:1022-1041`, `src/probe.js:52-212`, `src/save.js:244-306`, `src/cli.js:574`, the
`src/model.js:1032` echo mask.

**GUARD-CAPS-1, a save's Willpower sizes an allocation.** `enemyTypeBonusValues` collects one value per enemy-type bonus
point (`target.js:164-169`), and the bonus is `max(10 + will - trunc(level/2), 0)` with `will = trunc((willpower - 50)/5)`
(`:143-152`); a save's live Willpower is `100 + statMax` (`save.js:167-181`), which a hand-made record can put at 1e12.
`check_enumeration` never counted that multiplier, so `model_blow::damage_model` priced a terabyte-scale spread. Now
`target::MAX_ENEMY_TYPE_BONUS` (10,000, ~435x the legal width) refuses first with the JS `Array.from` `RangeError`, and
`damage_model` also refuses `rolls x bonuses` past `MAX_ENUMERATED_BLOWS`. Red first: Willpower 1e5 priced 20,000 blows
(`tests/gui_faults.rs::a_willpower_past_the_cap_is_a_range_error_not_a_terabyte_allocation`); green: `CoreFault::Range`,
and Willpower 100 still prices its 20.

**GUARD-CAPS-2, a probe capture copies its chart into every fight.** `summarizeProbe` (`probe.js:194-212`) sets the
capture's own `chart` and `chartTop` on EVERY fight, so the answer is fights x chart: 10,000 fights plus a 1 MB chart is
~10 GB. `probe::summarize_probe` now bounds fights x (chart + chartTop) at `MAX_PROBE_COPY_BYTES` (64 MiB; a real capture
is a few KiB per fight) before the first clone, with the JS `RangeError`. Red first: the same fixture was SIGKILLed by the
OOM killer; green: a refusal, and the same 1,000 fights with a one-row chart still price.

**GUARD-CAPS-3, a save import was quadratic.** `save::spread` built an object with one `Value::set` per element, and
`set` rescans the entry list (and allocates in `index_key` per comparison); a 50,000-unit item took 65 s where the JS
spread is linear. The entries are now built in one pass (index keys are already unique and ascending, the order `set`
gives). Red first: 65 s for a 50,000-character item; green: 0.35 s
(`tests/save.rs::a_long_spread_item_imports_within_a_generous_time_limit`).

**GUARD-CAPS-4, sampled batches kept every row.** A batch keeps each full row (target, schedule, segments) and clones the
kills, so the JS's 1,000,000-trial ceiling (`cli.js:574`) is many GB, and the per-fight caps never multiplied by the trial
count. **A DELIBERATE difference, owner-decided:** the effective batch ceiling is now **100,000** trials
(`simulate_fight::MAX_FIGHT_SEEDS`; 100x the default), and a batch refuses past `simulate_fight::MAX_BATCH_BLOWS`
(100,000,000 blows summed over its rows) with a `RangeError` naming the budget. The CLI keeps its flag check at the JS's
1,000,000 so the usage wording stays byte-identical; the core refuses a count past 100,000 with its own "at most ...
trials are priced" `RangeError`, which the `objective` branch treats as a usage failure (exit 2). The JS runs a
100,001-trial batch; the port refuses it by name. Local invariants:
`tests/gui_faults.rs::a_batch_past_the_work_budget_is_a_range_error_not_a_gigabyte` (the guard's edge),
`dfo-forge/tests/objective.rs::a_trial_count_above_the_port_ceiling_is_refused_where_the_js_still_runs` and
`dfo-forge/tests/cli_loadout.rs::a_trial_count_above_the_port_ceiling_is_refused_before_the_shortlist_runs` (exit 2, the cap
named, no page). The `--trials 1000001` differential cases stay (the CLI's flag wording is unchanged and still matches).

**GUARD-CAPS-5, JSON conversion was quadratic and unbounded in memory.** `js_json::json_to_value` used one `Value::set`
per key (200,000 integer-like keys stalled for minutes) and had no node cap, so a 64 MiB `[0,0,0,...]` grew several GB
across two trees. It now partitions index keys (sorted, then the rest in document order, the same order `set` gives) and
counts nodes; past `js_json::MAX_JSON_NODES` (8 million values plus string bytes; a real save or capture is well under
1M) `parse_bytes` returns a read error naming the limit. `forge_gear::refold` used a `Vec::contains` per channel, also
quadratic; it now uses a set. Red first: 50,000 integer keys took 31 s, and the node-cap test failed; green: both under a
second.

**GUARD-CAPS-6, the echo cap.** `model_blow::MAX_ECHO_POWERS` drops from 20 to 8: `after_share` enumerates `2^n` masks,
and a real card carries one or two. 8 is 256 masks, ~4,000x below the old worst case.

## GUARD-CAPS review: the per-fight budget, the batch budget and the tests that pin them (2026-11-30)

An independent review of the above, all in the Rust crates. Red first throughout; no number moves on a legal input.

**GUARD-CAPS-R1, the probe budget counted only the chart.** `summarizeProbe` also copies `levels`, the gate,
`playerEnd`/`playerStart`, the content and name/sub strings, and its own curve and dpsCurve per fight, all of which the
chart-only guard ignored. `probe::value_bytes` now counts a `Value` tree's real heap (32-byte slots, string capacity,
vector capacity) and `summarize_probe` charges every per-fight field plus the sample rows before the first clone, against
`MAX_PROBE_COPY_BYTES` (64 MiB). Red first: 1,000 fights x a 5,000-long `levels` and a long `playerEnd` priced; green:
refused, and a few fights still price.

**GUARD-CAPS-R2, legitimate batches refused.** `MAX_BATCH_BLOWS` rises from 100,000,000 to **600,000,000**, which covers
100,000 trials x the 6,000-blow default, so a maximum legitimate batch is not refused. It budgets the blows that LAND (the
running `check_batch_blows`), not the requested `max-blows`: a `--max-blows` of 1e15 on a fight that kills in a dozen blows
is a legal request the JS prices, so an early `trials x max-blows` check would wrongly refuse it. The trial COUNT is still
bounded early by `simulate_fight::check_batch_budget`/`MAX_FIGHT_SEEDS`. Red first: the constant was 1e8.

**GUARD-CAPS-R3, batch memory.** An explicit `seeds` list longer than the 100,000 ceiling is now refused on BOTH batch
paths (`simulate_fight::batch_seeds_checked`), where only a generated count was bounded; `check_batch_budget` applies the
same ceiling early. A `trace: true` batch is bounded across fights by `MAX_BATCH_TRACE_ROWS` (1,000,000 rows): the rows
each fight actually RETAINS in `trace`/`cwsTrace` (or the relay's `traceAll`/`claimLog`) are summed after every fight
(`check_batch_trace_rows`), so the check is live at the production constant, not dead behind a test-only override. The
trace comment no longer claims the caps bound the rows.

**GUARD-CAPS-R4, the `--out` refusal.** `inside_game_data` now compares every form of both sides (lexical, canonical, and
the canonical nearest ancestor) and canonicalises the DATA folder too, so `--out <real>/config.json` behind a symlinked
`DAGGER_USER_DATA` is refused; the component comparison folds case on Windows and macOS. Red first: the real config
behind a symlinked data folder was written.

**GUARD-CAPS-R5, control stripping.** `for_terminal` now strips `\r` as well (it rewrites the line) and never touches a
`--json` document (`main`'s `printed` gate: a GUI parses the exact bytes). The one-line panic-hook messages run through it
too. Red first: `printed(true, ..)` did not exist to be pinned.

**GUARD-CAPS-R6, the JSON node cap.** The cap is enforced WHILE deserialising, through a `serde` `DeserializeSeed`
visitor (`js_json::parse_bytes`), so a 64 MiB `[0,0,0,...]` is refused before a full `serde_json::Value` tree exists; the
converter returns `Result`, not a `panic_any` with a `String`. Red first: the huge array was built then refused.

**GUARD-CAPS-R7, tests that could not fail.** The trace cap, the batch trace cap and the running batch blow count are now
driven through the REAL fight and batch paths with small test-visible limits (`simulate_fight::limit_override`), so
removing a call site fails the test (each was proven red by deleting the site). The first-install guard-in-Drop case moved
to its own binary, `tests/guard_in_drop.rs`, which re-executes itself in a child so the hook is genuinely uninstalled
there (proven red: removing the skip aborts the child). The false comment is replaced.

**GUARD-CAPS-R8, `refold` was still quadratic.** `forge_gear::refold` indexed the three records once (a `HashMap`) and
built the result in one pass instead of `get`/`has`/`set` per key. Red first: 50,000 keys took 12 s; green: under a second.

**GUARD-CAPS-R9, stale text.** The comments in `tests/gui_faults.rs` and `loadout_shortlist.rs` about the `--trials`
ceiling now say the CLI flag keeps the JS's 1,000,000 and the core's batch cap is 100,000. The unreachable
`--trials: at most` arm in `objective_error` is gone (that message is a `JsRangeError` panic the hook answers, not a
returned `String`).

## GUARD-CAPS second review: duplicate keys, a dead trace cap, and one more quadratic (2026-12-01)

A second review of the above, all in the Rust crates. Red first; no number moves on a legal input.

**BLOCKER 1, duplicate keys answered the FIRST value.** The streaming `js_json::parse_bytes` visitor appended every
duplicate key, and `Value::get` returns the first, so `{"a":1,"a":2}` read 1 where `JSON.parse` (and the old
`serde_json::Value` path) reads 2 at the first key's position. The visitor now keeps first-seen position and last-seen
value for both index and string keys (a `HashMap` of key -> slot). Red first: the fixture read 1 with two entries; green:
2 with one. A new DIFFERENTIAL test runs the old `serde_json::Value` converter and the new visitor over tricky documents
(large integers, `-0`, `1e400`, duplicates, nesting at the limit, trailing garbage, invalid UTF-8, surrogates) and requires
the same `Value`.

**BLOCKER 2, the batch trace cap was dead in release.** `MAX_BATCH_TRACE_ROWS` was never read: the test overrides
defaulted to `usize::MAX` and the check only compared against the override. The batch now counts the rows each fight
RETAINS in `trace`/`cwsTrace` (the relay's `traceAll`/`claimLog`) and refuses past `MAX_BATCH_TRACE_ROWS` after each fight
(`check_batch_trace_rows`), so the production constant is live. `tests/trace_limits.rs` (its own binary) proves a small
traced batch prices at production limits and that removing the call site fails the past-cap test.

**BLOCKER 3, `limit_override` reachable by release callers.** `limit_override` is `#[doc(hidden)]`, and every read clamps
to its production constant (`fight_trace_limit`, `batch_trace_limit`, `batch_blows_limit`), so a release caller can only
LOWER a cap, never raise it.

**BLOCKER 4, process-wide overrides made other tests flaky.** The override tests moved out of `tests/gui_faults.rs` into
`tests/trace_limits.rs`, their own binary, and take a lock so they do not race each other.

**BLOCKER 5, `refold` was still quadratic on integer-like keys.** It inserted each index key with a linear `position`
scan; it now collects and sorts the index keys once and appends the string keys. Red first: 50,000 integer-like keys took
53 s; green: under a second.

**BLOCKER 6, a wrong memory comment and a mixed text/JSON output.** The `MAX_FIGHT_SEEDS` comment no longer claims `~3 MB
a row`; a row is a few to a few hundred KiB. `spell --all-spells --json` prints a TEXT table then the JSON document as one
string, and the `--json` boundary does not strip it, so the table's control bytes reached the terminal: the branch strips
the table (`all_spells_output`) and leaves the appended JSON byte-identical. Red first: the table's escape survived.

## Rust parity: the reference-foe JSON document, the string `_mods` refusal and the loop guards (2026-11-29)

**Source.** `src/cli.js:1943-2061` (`if (!values.json)` wraps the crashing TEXT card; the `--json` object at `:2063` has
no HP line), `src/save.js:152-181` (`?? 0` then an ECMAScript `+`, which CONCATENATES a string), `src/model.js:581-590`
(`expectedCapped`'s `for (d = lo; d <= hi; d++)`) and `:1022-1041` (`weaponRolls`' `for (let r = w.min; r <= w.max; r++)`),
`src/probe.js:65` (`Array(Math.max(0, count - known.length))`).

**T1, `theory --target tough|soft|human --json`.** This port refused every reference-foe target; the JS only crashes in
TEXT mode (a non-boss card has no `health` line), so its `--json` document builds. The refusal is now
`!input.json &&`-gated, and `tests/cli_theory.rs::a_reference_foe_json_document_matches_the_js` compares the document
byte for byte (recorded from the real JS). Red first: the port exited 2 where the JS exits 0. Text mode still refuses.

**T2, a non-number `_mods`/`_enchantMods` entry.** `_mods.skills["29"] = "15"` makes the JS skill line `"77015"` (a `+`
concatenation), `_mods.stats["agility"] = "5"` makes `liveStat` `110`, and a BOOLEAN is added as 1/0; this port's numeric
read answers NaN there. It now refuses the save by field name (`save::string_typed_mod`, called from `saves::load_save` so
`doctor` and every card command share it), exit 2. It covers a string, an object, an array-shaped channel and
`_enchantMods.skillMods`, gives a boolean its own message, and does NOT refuse a save whose `_mods` a live `equipSlots`
table re-folds (the model never reads it). A DELIBERATE difference, pinned by
`tests/save_text_edges.rs::a_non_number_mod_channel_is_refused_by_name` (it asserts the JS exits 0, and that `doctor`
names the field). Red first: the port built the card with exit 0; the array-shaped channel was not caught until the
`walk` fix.

**T3, a weapon bound at or past 2^53.** A `minDamage`/`maxDamage` (or a gear add) that reaches 2^53 makes an `x += 1`
loop stand still, and an INFINITE upper bound never leaves it at all: the JS `for` hangs and grows without end (an OOM),
where the port now raises its `Array.from` message first (`model_blow::check_stepped_range`, called from
`check_enumeration` and `expected_capped`). A port guard: the JS never reaches a stable answer, so the check is a local
invariant (`model_blow::enumeration_guards`), never run through the pricing path or the JS CLI; the wiring itself is
pinned by a `check_enumeration` case per range so removing either call fails. Red first: the guard absent, the range
check returned.

**P1/P2 beside them.** A probe capture whose player count is fractional OR NaN now raises the JS `RangeError`
(`fight_summary` follows the JS `Math.max(0, …)`, so a NaN count stays NaN instead of clamping to 0; red first: the NaN
case returned a card with `players` 0). Probe discovery sorts the capture names before ranking so two captures with the
same `capturedAt` resolve to the JS's first name on any filesystem (red first: an unsorted scan picked the wrong one).

**No number moves** on any input the JS prices: T1 adds a mode the port refused, T2 refuses a save that printed NaN, and
T3/P1/P2 refuse ranges or captures the JS itself throws on. The default theory card, the save-backed cards and every
sampled fight are unchanged.

## Rust parity: two fixes on the Firmament/price and spell-field commits (2026-11-27)

**Source.** `src/cws.js:72-78` `rollMagnitude` and `src/firmament.js` `planBuild`/`planFromTree`, both read against the
the reference tooling.

**R1, a field-type magnitude (`cws::roll_magnitude`).** The previous commit routed the bands and `per` through
`Value::num_or`, which is `v ?? d` and so answers NaN for a STRING or BOOLEAN field (not a number, not nullish). The JS
writes `?? 0` on the RAW value and then every `+` is an ECMAScript `+`, so a string field CONCATENATES and `-`/`*`/`/`
coerce back. At level 10, roll 0.5: `{10,20,per:"5"}` is **15** (was NaN), `{10,"20"}` is **105**, `{"10",20}` is the
string **"1050"**, `{10,20,per:true}` is **15**, `{true,20}` is **11**. The function now returns a `Value` following the
chain; `roll_magnitude_num` reads it where the landing's arithmetic would (`1050`, not NaN). Every numeric case is exact.

**R2, an empty or hand-built plan's totals (`firmament::plan_totals`).** The previous commit re-derived a plan's totals
from its tree whenever the tree had a start, so a `planBuild({start:"bogus"})` (which stores `totals:{}`) picked up the
start sign's stats and priced a blow `0 -> 21` where the JS adds nothing. The JS attaches the price table to
`plan.totals` as a hidden symbol, so the ENTRIES are always what `totals` holds and the prices exist only when that
object IS a `treeStats` result. A `planBuild`/`planFromTree` plan is that result (its blow stays 21); an EMPTY `totals`
adds nothing (`0` / `{}`); a hand-built plan whose `totals` disagree with its tree reads the totals and pays NO price
(`{weaponDmg:34}` caps at **30**, no -9, where the tree-first read printed 21).

**Tests.** `tools/rust-fight-vectors.mjs` crosses the ten field-type records through `rollMagnitude` and the CWS cast
(where the JS magnitude is a number); `tools/rust-firmament-vectors.mjs` appends the full-sky/empty/disagreeing/bogus-start
summaries and applies (the `apply` floor rises from 8 to 40); `tests/audit_regressions.rs` and
`tests/firmament_prices.rs` pin both without the vector files. Red before green: `{10,20,per:"5"}` printed `NaN`, the
bogus-start plan printed `21`/a channel where the JS prints `0`/none.

**P2/P3 beside them (no number moves on the default path).** `ShortlistOpts::from_value` now keeps `k`/`trials` as
`Number.isSafeInteger` sees them (a string `"3"` throws, as the JS does, instead of coercing); `max_character` reads only
the four keys the JS `maxCharacter` destructures (`shield`/`metric` are ignored, as in JS); `real_build_stages` returns an
`Err` for a dual stage over the fists (template 563, no weapon) instead of panicking on `Value::set` (the JS
`{ ...null }` TypeError). The `bow_left_hand` hand law was already pinned at both settings
(`gear::tests::the_hand_law_over_every_row`) - the vectors run the shipped boot only because the JS setting is a stubbed
store read here.

## Rust parity: a Firmament plan keeps its keystone prices (2026-11-27)

**Source.** `vendor/firmament/firmamentLaw.js:544` attaches the prices `treeStats` paid to the totals object under a
non-enumerable `PRICES` symbol, and `blowPct` (`:299-312`) caps the group's gains at 30 **then subtracts the price**
(`Math.max(BLOW_FLOOR, Math.min(BLOW_CAP, gain) + price)`), the same for `castCostPct` (`:322-333`). `src/realBuild.js:36-63`
`applyFirmament` and `src/firmament.js:361-414` `planSummary` both read that object.

**What was wrong.** `firmament::totals_value` writes only the enumerable entries (a `Value` cannot hold the symbol) and
`firmament_law::totals_from_value` rebuilt `Totals` with `prices: Vec::new()`, so every reader of a **plan** lost the
price table: `plan_summary`, `tree_blow`, `real_build::apply_firmament` and `forge::apply_tree_to_character` priced a
priced tree as if the keystone cost nothing. Full sky (`sp.start` plus every non-start star): the long-blade group read
was `30` where the JS reports `21` (`weaponDmg` gains past the 30 cap, then `sh.k`/`rt.k`'s -5/-4 price), and
`firmamentDamagePct` was `30` instead of `21` - a real wrong number a GUI build and the `real-build` chain both show.

**Fix.** `firmament::plan_totals(plan)` takes the ENTRIES from the plan's serialized `totals` (what the JS readers see)
and re-derives only the PRICES, from `treeStats(plan.tree)`, when those entries equal that `treeStats` result (a planner
plan). `totals_from_value` stays for a bare totals object (`total`/`effective` vector kinds). See the R2 entry above for
the empty and hand-built cases, which that first cut got wrong. One residual: a copied planner totals object that kept
the entries but lost the symbol would pay prices the JS copy does not (no `Value` can carry a symbol).

**Outputs moved (JS oracle, `node`):** full-sky `planSummary` blow `30` -> `21` and `castCost` `25` -> `25` (still
capped), `applyFirmament(...).firmamentDamagePct` `30` -> `21`; the small `sh.k`/`rt.k` trees likewise. A price-FREE tree
is unchanged.

**Tests.** `tools/rust-firmament-vectors.mjs` appends (so every earlier byte is unchanged) `summary` for each build's
full-sky and priced small trees, `apply` (the whole `applyFirmament` character) for each build's full-sky plan, and
`planSummary(planBuild(b, { stars: n }))` for `n` 0..98 (792 cases); `tests/firmament.rs` replays them and asserts an
`apply` floor. Red before green: the serialized-totals reader gives `30` (`tests` probe, then the vector); the JS gives
`21`.


## The default build flips to the live game (0.1.14631); `14512` is now the explicit cut (2026-11-26)

**Source.** (That entry, Stage JS-1, is at the git tag `last-js`.) It recorded the 0.1.14631 gear law and `brand` as
 a drift finding behind `--game-build 14631`,
with `14512` the vendored cut as the default. That is now the wrong way round for a tool that answers "what does my
character do in the game I have installed": the installed game IS 0.1.14631. `src/model.js:66` and
`dfo-core/src/model_blow.rs` change `DEFAULT_GAME_BUILD` to `"14631"`, and nothing else about either law moves.

**Normalisation is the half that had to be inverted, not just the constant.** `buildOf`/`game_build` used to ask
"is this `14631`?" and fall back to the cut; they now ask "is this exactly `14512`?" and fall back to the live build,
so the cut stays reachable and an unknown string prices the live build. `game_build_name`/`game_build_one`, the JS
`theoryCaps` fallback and the report page's default were each checked for a hardcoded `14512`; the only real hit was
`dfo-forge/src/report.rs:969`, which priced the report page at the cut regardless of the flag. The theory captions
("320%", "formula cap at 728") are keyed on the raw flag, so they were inverted with it and now say `14631` by default.

**Outputs moved: the default is the live law, and the cut is byte-identical to the pre-flip default.** Nineteen
command lines (build/objective/rank/report/compare/scale/tradeoff/theory/graph/enchant plus the seven planners, some
as JSON and some as pages) were captured on both CLIs BEFORE the flip, then re-run after it at default and at explicit
`14512`: the explicit `14512` run matches the old default on **38 of 38 files, 0 differ** (only the echoed `--out` path
is normalised), while the new default differs from the cut on all 38. Both CLIs agree with each other at both builds.
Measured drift, gear-heavy Dai-katana card at `250/370/25` on the level-45 theory character: capped DPS `784.3` ->
`813.9`, per swing `608.9` -> `679.1`, damage `75..142` -> `81..161`, `terms.mastery` `150` -> `40`, and
`terms.gearAdd {lo 25, hi 50, mean 37.5}` appears only under the live build. The theory sheet's legal-gear stage picks
`250/370/25` at the cut and `320/282/38` at the live build (capped `813.5` -> `821.0`), and its best split by capped
DPS moves `250/370/25` (`815.4`) -> `200/402/38` (`821.2`) - the frontier re-pick Stage JS-2 warned about, now on the
other side. The `imprints` family baselines move with it: LongBlade `855.5` -> `891.7`, ShortBlade `949.2` -> `1194.0`,
Axe `652.3` -> `782.4`, Blunt `481.2` -> `643.6`.

**Tests.** The historical suites that compare against `vendor/upstream/a3eb1605` or against recorded figures are
pinned to `14512` explicitly (their assertions are unchanged): `bossTraits`, `imprints`, `gearProfile`,
`equippedBuild`, `enchantPlan`, `integration`, `manyEndings`, `objectives`, `stochasticObjectives`, `swingDirection`,
`theory`, `loadoutShortlist`, `pricing` (the Stage 2.9 audit figures), `objectiveCli` (a recorded stdout digest), and
the Rust `gear_14631`/`planners`/`theory` cases. New:
`test/defaultBuild.test.js` pins the contract itself - no flag equals an explicit `14631` for every reader, an
explicit `14512` reproduces the recorded pre-flip digests (`test/fixtures/defaultFlip14512.json`, written by
`tools/capture-default-build.mjs`), and the two builds really differ - so a future flip has something to fail against.
The Rust vector generators replay the deliberate cut landmarks (`apply_plan_dps`, `best_weapon_for_family`), so
`tools/rust-planner-vectors.mjs` passes `14512` to its copy of those functions rather than the module default; the
vectors are unchanged and prove the cut path still matches.

**Public Rust API: three changes are NOT additive.** `real_build::real_weapon_loadouts(_with)` gained a required
`game_build: &str`; `StageOpts` gained `game_build: String` and its `Default`/`..Default::default()` is now the LIVE
build (it was the cut); and `enchant_plan::apply_plan_dps`/`best_weapon_for_family(_with)` keep their old arities but
stay pinned to `CUT_GAME_BUILD`, so a caller wanting current numbers must use `_at`/`_with_build`. `CUT_GAME_BUILD` is
new and names `"14512"`. Everything else is additive (`opts.gameBuild`, `ShortlistOpts::game_build`). GUI and
integration notes in `docs/FORGE-API.md` section 8.

## Stage JS-2: the planners take the shipped build, in both languages (2026-11-25)

`--game-build` reached only the per-card commands (`src/cli.js:546` `scenarioOf`); the planners forge their own
scenario (`maxprofile.js`, `imprints.js`, `enchantPlan.js`, `realBuild.js`), so a 0.1.14631 picker could price a card
but not a loadout, an imprint rating or an enchant plan. Every one now takes the same key, and the commands that read
it grew from ten to seventeen: `imprints`, `weapons`, `skills`, `enchant-plan`, `gear-plan`, `loadout`, `real-dps`
join the original list. The four commands that price neither a card nor a plan (`firmament`, `probe`, `spells`,
`spell`, plus `saves`/`doctor`) still refuse it by name.

**The planner assumption this change warned about is real and had to be fixed.** `legalGear` picks the frontier point
with the most DPS, and the 14631 law changes what a point is WORTH: a flat add per weapon-skill point against no
mastery percent means weapon skill beats Critical Strike, so the winner moves. Measured on the level-45 Dai-katana
(118): `250 / 370 / 25%` at `14512` becomes `350 / 252 / 38%` at `14631`, and the uncapped DPS of the legal point
958.1 -> 1381.0. Nothing was hard-coded (the search re-prices every point), but the frontier cache keyed on
`(template, shield)` alone, so a 14631 plan could have reused a 14512 frontier; it now keys on the build
(`maxprofile.js evaluatedFrontier`, Rust `Profiles::evaluated`). The same class of bug sat in the Rust CLI: `weapons`,
`theory` and the shared `character()` loader each read `legal_gear` without the build, which the weapons-page
differential caught (a dual row's `maxDps` 2197.6 vs 2287.9).

**One more missing thread the differentials found:** the what-if tables `printBuild` prints (marginals, affix ratings,
top weapons) rebuilt their own scenario without `gameBuild`, so a 14631 card's *headline* moved but its tables stayed
on the cut. Fixed in both languages (`src/cli.js:810,819,828`, Rust `whatif_scenario`).

**Outputs moved: none by default.** Every default-run output is byte-identical: `imprints --json`,
`enchant-plan --json`, `weapons --json/-page`, `loadout --json/-page`, `report --page` and `theory --json` were
compared byte for byte at `14512` before and after (`test/planners14631.test.js`, `dfo-forge/tests/planners.rs`).
At `14631` the planners move as one would expect from the law (a level-45 Dai-katana max-profile `maxRun`'s carried
per-hit-capped DPS 963.8 -> 1311.6, and the whole loadout table with it).

**Public Rust API (additive).** `StageOpts` gained `game_build: String` (`..Default::default()` keeps the cut);
`real_weapon_loadouts(_with)` take `game_build: &str`; `ShortlistOpts` gained `game_build` (read from `gameBuild`);
`enchant_plan::apply_plan_dps`/`best_weapon_for_family(_with)` keep their old arities as cut wrappers, with
`*_at`/`*_with_build` taking the build; `model_blow::game_build_name`/`game_build_one` normalise a bare string.
`Profiles::legal_gear`/`legal_frontier`/`max_character` read `opts.gameBuild`.

**Tests.** `test/planners14631.test.js` (JS) and `dfo-core/tests/planners.rs` (Rust API) pin the frontier
re-pick, the module wiring and the default-identity; `dfo-forge/tests/planners.rs` is the byte-for-byte CLI
differential for all seven newly accepting commands at both builds, each case asserting the 14631 result differs.

## Rust parity: a string `element` or `rangeType` on a spell record (2026-11-25)

**Source.** `src/spells.js` reads `TARGET_COST_MULT[spell.rangeType]` (`spellCost`) and
`ELEMENT_FLAG_BY_INDEX[element]` (`savingChanceOutcome`) as property keys, so `"2"` names the same row as `2`; its
strict compares (`elementTraitOf`, `spellHasFlags`) do not match a string. **Changed:** the Rust port only
(`dfo-core/src/spells.rs`), which read both strings as no row. No JS number moves. **Test:** the `card` vectors of
`tools/rust-spell-vectors.mjs` replayed by `cargo test -p dfo-core --test spells` against the live JS. Red: a card
with `element: "0"`, magnitude 400, expected damage 201 (saving 0.5025), got 67 (saving 0.1675). Green after.
