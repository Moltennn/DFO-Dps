//! `dfo-forge`: the command line over `dfo-core` (the `saves`, `build`, `objective`, `rank`, `compare`, `scale`,
//! `doctor`, `probe`, `graph`, `report`, `firmament`, `imprints`, `enchant`, `enchant-plan`/`gear-plan`, `tradeoff`,
//! `spell`, `spells`, `theory`, `weapons`/`skills` and `loadout`/`real-dps` commands).
//!
//! This is the JS `src/cli.js` `build` card, `objective` command, `rank` card, `compare` card, `scale` curve, `saves`
//! listing, `doctor`, `probe`, `graph`, `report`, `firmament`, `imprints`, `enchant`, `enchant-plan`/`gear-plan`,
//! `tradeoff`, `spell`, `spells` and `theory`,
//! and only that: [`main`] parses the flags those read, replays the JS validation (`numFlag`, the enum checks,
//! `sampledOptions`) with the same messages, builds either the level-45 theory character or the one an imported save
//! describes, the target and
//! the scenario, then prints `printBuild`,
//! `printObjective`, `printRank`, the `compare` table, `printScale` or `{ character, weapons, current }` as `--json`
//! does. `build --json` prints `summary()` and `objective --json` prints the evaluated row; `build`'s text card is
//! `printBuild` with the what-ifs the JS runs after it. `compare` is the table `compare` prints after applying `--stat`
//! and `--weapon`; `scale` is one channel's curve, or `--all`'s current-to-cap summary. `doctor` prints
//! the save/build/ruleset summary over the same imported character. `probe` reads a Combat Probe capture read-only: its
//! discovery, terminal card, JSON document and HTML report page live in [`probe`], its rules are `dfo_core::probe`, and
//! the page's markup comes from [`graph`] (the `src/graph.js` port). The page is written in both modes, as the JS does
//! (`probe.html`, or `--out <file>`), and only the text mode prints the JS `probe page written:` line. `graph` prices one
//! `--series` channel over `--from`..`--to` (`src/cli.js:2057-2127`), writes `graph.html` (or `--out`) through the same
//! create-only writer, and prints the JS `graph written:` line (text) or the series document (`--json`). `report` renders
//! `src/report.js` `buildReport` (the page lives in [`report`], pure data in and HTML out) at the shared scenario, writes
//! `dfo-dps-report.html` (or `--out`) through the same writer, and prints the JS `report written:` line. `firmament`
//! plans each `--build` at `--stars` (`dfo_core::firmament::plan_build`), prints the JS card or its `--json` document,
//! and writes `firmament.html` (or `--out`) from [`firmament::firmament_section`] through the same [`graph`] page. All
//! four page writes are create-only (`O_CREAT|O_EXCL`): an existing file - the capture, the graph's own input save, an
//! unrelated save or report, or any hard/symlink alias - is refused with exit 2 and left untouched, where the JS would
//! truncate it. Reports must target a new path.
//!
//! `imprints` renders `dfo_core::imprints::rank_all` through [`imprints`] (the `src/cli.js:1219-1263` card and page):
//! `--family` picks one family after the ranking (an unknown one is the JS's stderr line and exit 2), `--sort` takes
//! `boss`/`uncapped`/`conditional`, and the resolved order is `--uncapped` first, then `--cap-aware` (boss), then
//! `--sort`. It writes `imprints.html` (or `--out`, create-only, renaming the default report name as `probe`/`graph`
//! do) and prints the JS `imprints page written:` line in text mode, or the JS `--json` document instead. No save is
//! read: the rows are the theory max profiles, as the JS branch's `rankAll` call is.
//!
//! `enchant` renders the equipped weapon's enchantment rows and Cast When Strikes price (`src/cli.js:1449-1477`) through
//! [`enchant`] (pure data in, strings out): the card is [`enchant::text`], the `--json` object [`enchant::document`], and
//! the procs are priced by `dfo_core::enchants` from the launcher's `SPELLS.STD` (`saves::load_spellbook`). The target is
//! the branch's own: a raw `--target armoured` is the Breach gate here too (not the reference foe `target_of` prices), and
//! `analyze` reruns at that target with the branch's `potency`/`pierce`. A character with no weapon prints the JS
//! `No weapon equipped.` line and exits 0.
//!
//! `spell` is the whole singular branch (`src/cli.js:1516-1599`): the one-spell rotation card, the `--list` spellbook
//! table and the `--all-spells` price table, text or `--json`, from [`spell`] (pure data in, strings out).
//! `--standard` shows every standard record, and the theory caster tweak is applied inside the branch. The book is the JS
//! `standardSpells()` one, including its module cache: a resolvable launcher `config.json` -> `arena2Path` wins over
//! `--data`, which is read only when the launcher has no usable config (see [`saves::standard_spells`]). `--json` with
//! `--list` is refused as the JS `checkOutputFlags` refuses it ("spell --list"); `--all-spells` keeps the JS double
//! output (table, then the `--json` document), because that branch prints through `console.log`. A `--standard` run whose
//! pool prices nothing reproduces the JS destructuring crash (exit 1) rather than inventing a card.
//!
//! `spells` is the plural branch (`src/cli.js:1480-1514`): every standard damage spell priced by `spellRotation` over the
//! requested window, ranked by window DPS, rendered by [`spells_report`] as the `DFO spell ceiling` page (two bar charts
//! and the top-20 table) or its `--json` list. Its pool is the JS merge `[...standard.values(), ...known.filter(!standard
//! .has(index))]` - every standard record in the book's own order, then the save's custom records - not the singular
//! `pool`; an empty list is the JS `No standard damage spells found. Check --data / ARENA2.` line, exit 0, no page.
//!
//! `weapons` and its alias `skills` render the level-45 weapon ceiling page through [`weapons`] (`src/cli.js:1601-1804`):
//! the melee and dual-pair rows, the relay/uncapped sections, and - unless `--categories` - one skill curve per weapon
//! family plus the Critical Strike curve. `--categories` condenses the rows to one winner per type per slot. Every row is
//! the shared `analyze`; the branch's `makeMax` never passes `--level`, so the characters stay level 45 and `--level` only
//! moves the reference foe and the Breach. The page is create-only, as `report`'s is, and the JS prints
//! `weapons page written:` only in text mode; `--json` prints `{ level, firmCharts, rows, cs }` in both modes.
//!
//! `loadout` and its alias `real-dps` are the whole `src/cli.js:961-1082` branch: with `--shortlist <K>` the sampled
//! ranking card (or its `--json` document), otherwise the every-template report ([`loadout::report_text`], the
//! `loadouts.html` page from [`loadout::report_page`] through the same create-only writer, or the row list with
//! `--json`). `--uncapped`/`--cap-aware` pick the modes, `--encounter`/`--all-encounters` the cap-aware bodies. The rows
//! are `dfo_core::real_build::real_weapon_loadouts`, the rankings `dfo_core::loadout_shortlist::shortlist_loadouts`, the
//! imprint ratings `dfo_core::imprints::rank_all`, and the plan table `dfo_core::firmament::plan_build`/`plan_summary`;
//! the module owns only the JS presentation. A shortlist validation failure (`RangeError`-shape) is exit 2, as
//! `isUsageFailure` decides it for the JS.
//!
//! The JS `firmament` command also keeps a disk cache (`.cache/firmament-plans.json`, keyed by a source fingerprint) and
//! its card starts `Firmament plans (N cached, M computed)`. This CLI writes no cache at all: a plan is a pure function of
//! its build and purse, every run replans, and the card says `Firmament plans` with no counts, because reporting a cache
//! hit it never had would be an invented fact. `--refresh` is accepted and changes nothing (there is no cache to
//! invalidate); a plan's numbers are identical either way.
//!
//! The save is imported READ-ONLY by [`saves`]: discovery and parsing live there, the character normalisation is
//! `dfo_core::save::character_from_save`, and nothing is retained or written (the core does no file I/O). A flag a command does
//! not price is refused by name instead of being accepted and ignored - except the flags the JS itself accepts and
//! ignores on that path (`--objective` outside `objective`/`loadout --shortlist`, and the placeholders a branch never
//! reads), which this CLI also accepts and ignores so the shared command lines behave the same.
//!
//! Every rule lives in `dfo-core`; this binary owns argument text, the two output formats and exit codes (a usage
//! error is 2, as the JavaScript CLI did at `last-js`).
//!
//! Layout: `main.rs` holds the flag parser, `checkOutputFlags`, the dispatch in [`run`], the panic hook and the shared
//! output helpers (the JSON encoder, the ASCII table, `fmt`/`fmt2`/`pc`/`cell`/`grouped`). Each command's handler and
//! its private helpers live in [`commands`], one module per command; the character/target/scenario construction lives in
//! [`scenario`]; and the pure renderers keep their own top-level modules (`graph`, `report`, `theory`, `weapons`, ...),
//! which the `dfo-forge/tests` differentials compile on their own.

// The shared renderer is a whole port of `src/graph.js`: `probe` uses `lineChart`/`multiGraphPage`, `graph` uses
// `lineChart`/`graphPage`, `firmament` and `imprints` use `multiGraphPage`, and `barChart` serves `imprints`.
mod enchant;
mod enchant_plan;
mod firmament;
#[allow(dead_code)]
mod graph;
mod imprints;
mod js_json;
mod loadout;
mod probe;
mod report;
mod saves;
mod scenario;
mod spell;
mod spells_report;
mod theory;
mod tradeoff;
mod weapons;

mod commands;

use std::collections::HashMap;
use std::process::ExitCode;

use dfo_core::encounters::ENCOUNTER_IDS;
use dfo_core::generated::data::{BOSS_TRAITS, WEAPONS};
use dfo_core::generated::level_cap::LEVEL_CAP;
use dfo_core::generated::theory::{DEFAULT_BLADE, THEORY_LEVEL, THEORY_RACES};
use dfo_core::model_blow::{DEFAULT_GAME_BUILD, GAME_BUILDS};
use dfo_core::objectives::MIN_STOCHASTIC_TRIALS;
use dfo_core::round::math_round;
use dfo_core::value::{number_to_string, string_to_number, Value, Value::*};

const HELP: &str = "\
dfo-forge - DFO Forge: DFO Online combat DPS and build lab

Usage:
  dfo-forge saves
  dfo-forge doctor [--save <slot|folder|path>] [--offline]
  dfo-forge build [--save <slot|folder|path>] [options]
  dfo-forge build --theory [options]
  dfo-forge objective [--save <slot|folder|path>] [options]
  dfo-forge objective --theory [options]
  dfo-forge rank [weapons] [--save <slot|folder|path>] [options]
  dfo-forge rank [weapons] --theory [options]
  dfo-forge compare [--save <slot|folder|path>] --stat <name=value> [--weapon <template:material>]
  dfo-forge compare --theory --stat <name=value> [--weapon <template:material>]
  dfo-forge scale [--save <slot|folder|path>] (--stat <name> | --skill <id> | --gear-skill <id> | --all) [--from <n>] [--to <n>] [--step <n>] [--json]
  dfo-forge scale --theory (--stat <name> | --skill <id> | --gear-skill <id> | --all) [--from <n>] [--to <n>] [--step <n>] [--json]
  dfo-forge probe <capture.json> [--level <n>] [--players <n>] [--json] [--out <file>]
  dfo-forge graph [--theory] [--series <spec,...>] [--from <n>] [--to <n>] [--step <n>] [--uncapped] [--json] [--out <file>]
  dfo-forge report [--theory] [--save <slot|folder|path>] [options] [--out <file>]
  dfo-forge firmament [--build <id,...>] [--stars <n>] [--refresh] [--json] [--out <file>]
  dfo-forge imprints [--family <key>] [--sort <boss|uncapped|conditional>] [--uncapped] [--cap-aware] [--vampire] [--firmament] [--json] [--out <file>]
  dfo-forge enchant-plan [--theory] [--weapon <template[:material]>] [--shield <template|none|auto>] [--soul-gem] [--group <undead|daedra|humanoid|animal>] [--repairs <n>] [--regen <n>] [--uncapped | --cap-aware | --all] [--json] [--out <file>]
  dfo-forge gear-plan [same flags as enchant-plan]
  dfo-forge enchant [--theory] [--save <slot|folder|path>] [options] [--json]
  dfo-forge spell [--list | --all-spells | --spell <index|name>] [--theory] [--save <slot|folder|path>] [--data <dir>] [--standard] [options] [--json]
  dfo-forge spells [--theory] [--save <slot|folder|path>] [--data <dir>] [options] [--json] [--out <file>]
  dfo-forge tradeoff [--theory] [--save <slot|folder|path>] [options] [--json]
  dfo-forge theory [--theory] [options] [--json]
  dfo-forge weapons [--categories] [--firmament] [--vampire] [--race <name>] [--level <n>] [--json] [--out <file>]
  dfo-forge skills  [same flags as weapons]
  dfo-forge loadout [--uncapped | --cap-aware] [--encounter <id>] [--all-encounters] [--shortlist <K>] [--json] [--out <file>]
  dfo-forge real-dps [same flags as loadout]

`saves` lists the save folders under the DFO user-data folder (newest first). `doctor` prints the model pin, the
save folders and the imported character's build/ruleset summary. `build` prices one build against one target: with
--theory for the level-45 theory character, otherwise for the imported save (read-only). `objective` scores one build
on one named objective (deterministic or sampled), text or `--json`, and `rank` prices every melee template/material
the same way. `compare` prices the same build twice, before and after the `--stat`/`--weapon` changes. `scale` prices
one channel's DPS curve to its cap (`--stat`, `--skill`, `--gear-skill`), text `printScale` or the `--json` rows, or
`--all`'s current-to-cap summary (text only). `build` prints the one-build card; with `--json` it prints the summary
document instead. `rank` text is the ranking card, `--json` is
`{ character, weapons, current }`. `probe` reads one named Combat Probe capture file (an explicit path; there is no
automatic discovery), text or `--json`, and writes the report page (`probe.html`, or `--out <file>`): text mode also
prints the `probe page written:` line. The page is
create-only: an existing file (the capture, a save, a report, any alias) is refused and left untouched, so choose a
new path. `graph` prices one channel per `--series` spec (`stat:<name>`, `skill:<id>`, `gear:<id>` or `star:<name>`)
across `--from`..`--to` by `--step`, writes `graph.html` (or `--out`, also create-only) and prints the
`graph written:` line, or the series document with `--json`. `report` writes the single-file HTML report
(`dfo-dps-report.html`, or `--out`, also create-only) and prints the `report written:` line.
`firmament` plans the star tree for each `--build` (all eight by default) at `--stars`, writes `firmament.html` (or
`--out`, also create-only) and prints the `firmament page written:` line, or the plan document with `--json`; the
plans are recomputed every run, so the card carries no cache counts. `imprints` ranks every Weapon Legendary's power on each family's best max-profile
weapon (or the one `--family` names), writes `imprints.html` (or `--out`, also create-only) and prints the
`imprints page written:` line, or the `--json` rows instead; the order is `--uncapped`, then `--cap-aware` (boss), then
`--sort`. `enchant` prints the equipped weapon's enchantment rows and its Cast When Strikes price, text or `--json`; a
character with no weapon prints the `No weapon equipped.` line and exits 0. `spell` prints the
one-spell rotation card, the resolved spellbook table (`--list`) or the priced table (`--all-spells`), text or `--json`:
`--standard` shows every standard record instead of the character's spellbook, `--spell <index|name>` picks the record
(index, then case-insensitive name, then a name substring), `--data <dir>` names an ARENA2 directory, and the theory
character gets the command's caster tweak. A resolvable launcher config wins over `--data` (the book is loaded before
the branch reads it), `--list` returns before `--all-spells`/`--spell`, and `--all-spells` prints
its table even under `--json`. `spells` ranks every standard damage spell plus the save's custom records by 30-second
window DPS, writes the `DFO spell ceiling` page (`spells.html`, or `--out`, also create-only) and prints the
`spells page written:` line, or the ranked `--json` list; an empty pool prints the
`No standard damage spells found. Check --data / ARENA2.` line and exits 0. `enchant-plan` (and its alias `gear-plan`)
plans the per-piece enchantment priority fill against the level-45 Breach (or, with `--uncapped`, the no-cap tough
reference foe): `--weapon` picks the template, `--shield`/`--soul-gem`/`--group`/`--repairs`/`--regen` are the branch's
options, and `--all` prints both matrices. It writes `enchant-plan.html` (or `enchant-plans.html` for `--all`, or
`--out`, also create-only) and prints the `enchant plan written:` / `enchant plans page written:` line, or the plan
document with `--json`; a group outside the four named ones is refused and exits 2. `tradeoff` prices
+5% attack speed against +5% weapon damage over the Breach gate and five Curbing pools, then the top weapons and the
speed/damage crossover by boss health (`--target`/`--health`/`--armor` do not reach those fixed pools).
`theory` prints the level-45 long-blade ceiling card: the header, the push stages, the cap sheet, both scaling curves,
the Firmament and legal-frontier tables, the long-blade table and the result card, text or `--json`; it always reads
the theory character and needs a boss/gate target in text mode (a reference foe is refused there, because that card
has no HP line; `--json` prints the document).
`weapons` (and its alias `skills`) prints the level-45 weapon ceiling page: every melee template and the dual pairs at
their real Firmament trees, the per-hit-capped table, the relay/uncapped sections and, unless `--categories`, one
skill-scaling curve per weapon family plus the Critical Strike curve. `--categories` keeps one winner per weapon type
per hand slot. It writes `weapons.html` (`skills.html` for the alias, or `--out`, also create-only) and prints the
`weapons page written:` line, or the `{ level, firmCharts, rows, cs }` document with `--json`. The characters are always
level 45 (only the reference foe and the Breach read `--level`).

Flags:
  --save <SAVE4|folder|SaveData.txt>  the save to import (default: the newest under the user-data folder)
  --offline                           offline rules (past-100 skills read as 100)
  --passive <path|none>               martial path override
  --bare                              strip gear affixes/enchants/legendaries
  --target <soft|tough|armoured|human|boss|gate|breach|ruhn|skyketch|abyss>  (default armoured; with --theory
                                      armoured is analysed as the Breach gate, as src/cli.js does)
  --level <n> --armor <n> --health <n> --traits <a,b> --players <n> --blow-x <n>
  --core <overhaul|classic> --swing <random|StrikeLeft|...> --stacks <0-5> --rhythm --unaware --first-blow
  --behind --backstab <0..1> --health-share <0..1> --self-health-share <0..1>
  --weapon <template[:material]>      theory blade/material override
  --game-build <14512|14631>          shipped build a card or plan is priced under (default: 14631, the audited build)
  --race <breton|redguard|nord|darkelf|highelf|woodelf|khajiit|argonian>
  --blade <template>                  theory long blade (default 123, Dai-katana)
  --gear-lb <n> --gear-cs <n>         gear points on weapon skill / Critical Strike (default: legal max)
  --gear-lines <n> --line-points <n>  OBSOLETE: accepted for theory, which prints an obsolescence note; a line is not
                                      a budget, use --gear-lb/--gear-cs in points
  --damage-pct <n> --vampire
  --firmament --star-stat <name=n,...> --star-skill <id=n,...> --star-damage <pct>
  --no-rri --no-crit-damage --no-passive --pair --dual --spam --potency <pct> --pierce <n>
  --cast-speed <pct> --magicka <n>     spell: cast rate / magicka-pool override
  --mana-limit                         spell: price the magicka pool (default: mana is solved)
  --seconds <n>                        spell/spells: fight length for sustain (default 30)
  --no-effects                        drop active effects
  --base-stats <n>                    set all eight base attributes to n
  --objective <id>                    snapshot, fight, relay, relay-ceiling, stochastic-ttk, kill-probability,
                                      stochastic-relay (objective command default: snapshot)
  --trials <n> --seed <int> --max-seconds <n> --max-blows <n> --no-carry --samples
                                      sampled objective options (defaults 1000, 0, 900, 6000)
  --top <n>                           rows in the ranking (default 20)
  --stat <name=value>                 compare: one attribute or skill id change (repeatable)
  --stat <name>                       scale: one attribute to curve to 100
  --skill <id>                        scale: one raw skill id to curve to 200
  --gear-skill <id>                   scale: one gear skill affix to curve to current+100
  --from <n> --to <n> --step <n>      scale/graph: the channel range (scale default: current to cap; step 10)
  --all                               scale: every relevant channel at once (text only);
                                      enchant-plan: both the uncapped and the cap-aware matrices
  --data <dir>                        spell/spells: an ARENA2 directory holding SPELLS.STD (read only when the launcher
                                      has no usable config: the book is loaded before the branch; see docs/USAGE.md)
  --data <capture.json>               probe: a capture file
  --list                              spell: the resolved spellbook table
  --all-spells                        spell: price every damaging spell (table, and the --json document)
  --spell <index|name>                spell: the record to price (index, name, then name substring)
  --standard                          spell: use every standard record, not just the character's spellbook
  --old                               accepted for compatibility; `probe` reads only the file you name
  --out <file>                        probe/graph/report/firmament/imprints/enchant-plan/spells/weapons/loadout: the page
                                      (default probe.html / graph.html / dfo-dps-report.html / firmament.html /
                                      imprints.html / enchant-plan.html, enchant-plans.html with --all / spells.html /
                                      weapons.html, skills.html for the alias / loadouts.html; must not exist yet)
  --series <spec,...>                 graph: stat:name, skill:id, gear:id or star:name (default stat:strength,stat:agility)
  --from <n> --to <n> --step <n>      graph: the channel range (default per series kind; step 10)
  --uncapped                          graph: plot uncapped DPS instead of the per-hit-capped line;
                                      imprints: rank by uncapped DPS (wins over --sort)
  --build <id,...>                    firmament: longblade, shortblade, axe, blunt, bow, fists, destruction, tank
                                      (default: all eight)
  --stars <n>                         firmament: stars to spend, 0..98 (default 98)
  --refresh                           firmament: accepted for parity; this CLI keeps no disk cache, so it recomputes
                                      every run either way
  --family <key>                      imprints: LongBlade, ShortBlade, Axe, BluntWeapon, Archery or HandToHand
  --sort <boss|uncapped|conditional>  imprints order (default boss; --uncapped wins, then --cap-aware)
  --cap-aware                         imprints: rank by boss DPS (the default order, named explicitly);
                                      enchant-plan: the cap-aware mode, named explicitly;
                                      loadout: price only the cap-aware modes
  --encounter <id>                    loadout: the content whose cap-aware rows are priced (default breach)
  --all-encounters                    loadout: one cap-aware section per content, in breach/skyketch/abyss order
  --shortlist <K>                     loadout: sample the top K eligible loadouts per target instead of the report
                                      (must be a positive integer; 0 keeps the report)
  --categories                        weapons/skills: one winner per weapon type per hand slot, sorted by DPS
  --shield <template|none|auto>       enchant-plan: the shield template (default auto)
  --soul-gem                          enchant-plan: add 5,000 enchantment points to every piece
  --group <undead|daedra|humanoid|animal>  enchant-plan target for Potent Vs (default daedra)
  --repairs <n>                       enchant-plan: Repairs Objects copies on the set (default 1; 0 = none)
  --regen <n>                         enchant-plan: Regens Health copies (default 0; heal spells are stronger)
  --json
  --version                           print the program name and its version
  -h, --help

Every command named above is handled. Every flag a command does not read is refused by name instead of being accepted
and ignored; the shared flags a branch does not price (`--objective` outside `objective`/`loadout --shortlist`, and the
placeholders) are accepted and ignored.";

/// The one process-wide panic hook: a JS crash class prints one line and exits, like the JS CLI; every other panic is a
/// port bug and keeps its full Rust panic report.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        if let Some(e) = payload.downcast_ref::<dfo_core::model_blow::JsRangeError>() {
            // The JS `objective` branch's own `catch` prints `e.message` (no `RangeError: ` prefix) and exits 2.
            let (line, code) = if RANGE_IS_USAGE.load(std::sync::atomic::Ordering::Relaxed) {
                (
                    e.0.strip_prefix("RangeError: ").unwrap_or(&e.0).to_owned(),
                    2,
                )
            } else {
                (e.0.clone(), 1)
            };
            eprintln!("{}", for_terminal(&line));
            std::process::exit(code);
        }
        // A save whose `_mods.statMax` (or another channel) is a primitive makes the JS `TypeError` on the write. That
        // is not a port bug: the JS crashes, so this prints the line and exits 1 like every other JS crash. Any other
        // panic keeps its report, because that IS a port bug.
        let line = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .filter(|t| t.starts_with("Value::set on a non-object"))
            .map(str::to_owned);
        match line {
            Some(line) => {
                eprintln!("{}", for_terminal(&line));
                std::process::exit(1)
            }
            None => default_hook(info),
        }
    }));
}

fn main() -> ExitCode {
    // A JS crash is a message line and exit 1 (the JavaScript CLI, at `last-js`, printed `e.stack`; this CLI prints
    // the line only). One path reaches here as a panic: the `JsRangeError` a JS `RangeError` raises, and the core's
    // write-onto-a-primitive refusal, which the JS itself crashes on with a `TypeError` (a save whose `_mods.statMax`
    // is a number). Both print one line and exit 1 instead of a panic report.
    // The `objective` branch is the one exception: it catches an `isUsageFailure` error (a `RangeError` included) and
    // exits 2 with the bare message, so the flag below tells the hook to do that.
    install_panic_hook();
    // TEST HOOK, debug builds only (never in a release/installed binary): the process-level test for "a port bug keeps
    // its full panic report" needs a real unexpected panic, and the hook itself is what is under test.
    #[cfg(debug_assertions)]
    if std::env::var_os("DFO_FORGE_PANIC_PROBE").is_some() {
        panic!("port bug probe: an unexpected panic keeps its full report");
    }
    // `process.argv`: Node decodes an argument as UTF-8 and replaces an invalid byte with U+FFFD, where
    // `std::env::args` panics. The lossy read keeps the JS refusal (an unknown option, exit 2) instead of a panic.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // Whether `--json` is on decides the strip: a JSON document must stay byte-identical (a control byte becomes its
    // `\u` escape in the encoder, never U+FFFD), while a terminal card must not carry escape bytes.
    let json = args.iter().any(|a| a == "--json");
    match run(args) {
        Ok(out) => {
            // Node's `console.log` swallows a stdout write error (`| head -c1`, a full disk) and keeps the command's
            // own exit status; `print!` would panic on the broken pipe instead.
            let text = printed(json, &out);
            let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", for_terminal(&e.message));
            ExitCode::from(e.code)
        }
    }
}

/// The text `main` writes to stdout: a `--json` document is passed through byte-identical (its control bytes are the
/// encoder's own `\u` escapes, and a GUI parses it), a terminal card is control-stripped.
fn printed(json: bool, out: &str) -> String {
    if json {
        out.to_owned()
    } else {
        for_terminal(out)
    }
}

/// Strip control characters a save or capture can smuggle into terminal output: an escape byte (`\x1b`) in a boss or
/// player name would drive a terminal's cursor, color or clipboard, and `\r`/`\x08` would rewrite the line already
/// printed, so every control character but a newline and a tab is shown as U+FFFD (U+FFFD is the same replacement
/// `readFileSync` uses, so the line still prints). The HTML pages already escape their text, and a `--json` document
/// never passes through here; this is the text half (`main.rs`'s stdout and one-line errors).
fn for_terminal(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\t' | '\n' => c,
            c if c.is_control() => '\u{fffd}',
            c => c,
        })
        .collect()
}

struct CliError {
    message: String,
    code: u8,
}

/// Whether the panic hook should print a `RangeError` the way the JS `objective` branch does (message without the
/// `RangeError: ` prefix, exit 2, `isUsageFailure` treating any `RangeError` as bad input).
static RANGE_IS_USAGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn usage(message: impl Into<String>) -> CliError {
    CliError {
        message: message.into(),
        code: 2,
    }
}

fn run(args: Vec<String>) -> Result<String, CliError> {
    let parsed = parse(&args)?;
    if parsed.flag("help") {
        return Ok(format!("{HELP}\n"));
    }
    // Before values and the command: `--version` answers about the binary, not about a save.
    if parsed.flag("version") {
        return Ok(format!("dfo-forge {}\n", env!("CARGO_PKG_VERSION")));
    }
    // The JS validates the flags before it looks at the command, so a bad number wins over an unknown command.
    let mut values = Values::new(&parsed)?;
    let command = parsed
        .positionals
        .first()
        .cloned()
        .unwrap_or_else(|| "build".into());
    // `src/cli.js:921`: `if (cmd === 'theory' || cmd === 'weapons' || cmd === 'skills') values.theory = true`. The
    // three commands read the level-45 theory character, so none of them imports a save.
    if command == "theory" || command == "weapons" || command == "skills" {
        values.theory = true;
    }
    if command == "saves" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::saves::saves_command();
    }
    if command == "doctor" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::doctor::doctor_command(&values);
    }
    if command == "build" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::build::build(&values);
    }
    if command == "objective" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        // `src/cli.js:948-957`: the objective branch catches every `isUsageFailure` (a `RangeError` included), prints
        // its message and exits 2; a stack overflow during pricing is a `RangeError` there too.
        RANGE_IS_USAGE.store(true, std::sync::atomic::Ordering::Relaxed);
        let result = commands::objective::objective(&values);
        RANGE_IS_USAGE.store(false, std::sync::atomic::Ordering::Relaxed);
        return result;
    }
    if command == "compare" {
        // Extra positionals are ignored by the JS and refused here on purpose, as `build` and `rank` do: a strict
        // refusal, not a silent drop.
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        // `src/cli.js:918-920`: checked after `checkOutputFlags`, before the branch.
        if parsed.flag("all") {
            return Err(usage(
                "compare does not take --all; use scale --all for every channel",
            ));
        }
        return commands::compare::compare(&values);
    }
    if command == "probe" {
        // One positional (`capture.json`) at most; this CLI refuses extras, as the other commands do. A capture file is
        // REQUIRED (there is no automatic discovery); `--data <file>` is the other spelling. `--out` is read
        // (`probe.html`, or the given path) through the create-only writer.
        if let Some(extra) = parsed.positionals.get(2) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return probe::command(
            parsed.positionals.get(1).map(String::as_str),
            values.data.as_deref(),
            values.nums.get("level").copied(),
            values.nums.get("players").copied(),
            values.json,
            parsed.raw("out"),
        );
    }
    if command == "graph" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::graph::graph_command(&values, parsed.raw("out"));
    }
    if command == "report" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::report::report_command(&values, parsed.raw("out"));
    }
    if command == "firmament" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::firmament::firmament_command(&values, parsed.raw("out"));
    }
    if command == "imprints" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::imprints::imprints_command(&values, parsed.raw("out"));
    }
    if command == "enchant" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::enchant::enchant_command(&values);
    }
    if command == "enchant-plan" || command == "gear-plan" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::enchant_plan::enchant_plan_command(&values, parsed.raw("out"));
    }
    if command == "spell" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::spell::spell_command(&values);
    }
    if command == "spells" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::spells::spells_command(&values, parsed.raw("out"));
    }
    if command == "tradeoff" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::tradeoff::tradeoff_command(&values);
    }
    if command == "theory" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::theory::theory_command(&values);
    }
    if command == "weapons" || command == "skills" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::weapons::weapons_command(&command, &values, parsed.raw("out"));
    }
    if command == "scale" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::scale::scale_command(&values);
    }
    if command == "loadout" || command == "real-dps" {
        if let Some(extra) = parsed.positionals.get(1) {
            return Err(usage(format!("unexpected positional argument \"{extra}\"")));
        }
        check_output_flags(&command, &parsed)?;
        return commands::loadout::loadout_command(&values, parsed.raw("out"));
    }
    if command != "rank" {
        // Every name in the JS `COMMANDS` list is now handled above (`loadout`/`real-dps` last), so anything left is a
        // name the JS does not know either: `unknown command "<cmd>"` and the help text, exit 2.
        return Err(usage(format!("unknown command \"{command}\"\n\n{HELP}")));
    }
    if let Some(extra) = parsed.positionals.get(1) {
        if extra != "weapons" {
            return Err(usage(format!(
                "unknown rank target \"{extra}\" (only `rank` and `rank weapons` are supported)"
            )));
        }
    }
    if let Some(extra) = parsed.positionals.get(2) {
        return Err(usage(format!("unexpected positional argument \"{extra}\"")));
    }
    check_output_flags(&command, &parsed)?;
    commands::rank::rank(&values)
}

/// `checkOutputFlags` (`src/cli.js:885-898`): reject a flag the command would ignore instead of accepting it silently.
/// `probe`, `graph`, `report`, `firmament`, `imprints`, `enchant-plan`/`gear-plan`, `spells`, `weapons`/`skills` and
/// `loadout`/`real-dps` write a page; every command with a JSON form is in `JSON_COMMANDS` below.
fn check_output_flags(command: &str, parsed: &Parsed) -> Result<(), CliError> {
    const FILE_COMMANDS: &str = concat!(
        "report, spells, weapons, skills, firmament, imprints, probe, enchant-plan, gear-plan, loadout, ",
        "real-dps, graph",
    );
    const JSON_COMMANDS: &str = concat!(
        "build, objective, rank, scale, tradeoff, theory, spell, spells, enchant, weapons, skills, firmament, ",
        "imprints, probe, enchant-plan, gear-plan, loadout, real-dps, graph",
    );
    let listed = |list: &str| list.split(", ").any(|f| f.trim() == command);
    // `checkOutputFlags` runs the `--out` refusal (`src/cli.js:897-898`) before the per-command `--game-build` one
    // (`:901-903`), so a command with both bad names `--out`.
    if parsed.raw("out").is_some() && !listed(FILE_COMMANDS) {
        return Err(usage(format!(
            "--out is only for commands that write a file ({FILE_COMMANDS}), not \"{command}\""
        )));
    }
    // `src/cli.js:899-904`: `--game-build` prices a weapon card, so only the commands that build a scenario read it.
    // The planners (`imprints`, `weapons`/`skills`, `enchant-plan`/`gear-plan`, `loadout`/`real-dps`) forge their own
    // scenario and take it too: the 14631 gear law moves every price they print, though not the allocation or the fit.
    const GAME_BUILD_COMMANDS: &str = concat!(
        "build, objective, rank, report, compare, scale, tradeoff, theory, graph, enchant, ",
        "imprints, weapons, skills, enchant-plan, gear-plan, loadout, real-dps",
    );
    if parsed.raw("game-build").is_some() && !listed(GAME_BUILD_COMMANDS) {
        return Err(usage(format!(
            "--game-build is not read by {command} (it prices a weapon card: {GAME_BUILD_COMMANDS})"
        )));
    }
    // `--stat` is priced by `compare` and `scale`; `--all` by `compare`, `scale` and `enchant-plan`; JS accepts and
    // ignores them elsewhere, and this CLI refuses them by name, as it does `--out`, never silently.
    if command != "compare" && command != "scale" {
        let name = "stat";
        if parsed.raw(name).is_some() || parsed.flag(name) {
            return Err(usage(format!(
                "--{name} is not read by {command}; compare and scale read it"
            )));
        }
    }
    if command != "compare"
        && command != "scale"
        && command != "enchant-plan"
        && command != "gear-plan"
        && (parsed.raw("all").is_some() || parsed.flag("all"))
    {
        return Err(usage(format!(
            "--all is not read by {command}; compare, scale, enchant-plan and gear-plan read it"
        )));
    }
    // `--skill`/`--gear-skill` are priced by `scale` alone.
    if command != "scale" {
        for name in ["skill", "gear-skill"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; only scale reads it"
                )));
            }
        }
    }
    // `--data` is the probe's capture file and the spell commands' ARENA2 directory; `--old` is the probe's alone.
    if command != "probe"
        && command != "spell"
        && command != "spells"
        && parsed.raw("data").is_some()
    {
        return Err(usage(format!(
            "--data is not read by {command}; probe, spell and spells read it"
        )));
    }
    if command != "probe" && parsed.flag("old") {
        return Err(usage(format!("--old is not read by {command}")));
    }
    // The spell flags are read by `spell` and `spells` (which the JS ignores `--list`/`--all-spells`/`--standard`/
    // `--spell` for); the JS accepts and ignores them elsewhere, this CLI names them.
    if command != "spell" && command != "spells" {
        for name in [
            "list",
            "all-spells",
            "standard",
            "spell",
            "mana-limit",
            "seconds",
            "cast-speed",
            "magicka",
        ] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; spell and spells read it (spells ignores --list, --all-spells, --standard and --spell)"
                )));
            }
        }
    }
    // `--series` is priced by `graph` alone, and `--uncapped` by `graph` and `imprints`; JS accepts and ignores them
    // elsewhere, and this CLI refuses them by name.
    if command != "graph" && (parsed.raw("series").is_some() || parsed.flag("series")) {
        return Err(usage(format!(
            "--series is not read by {command}; only graph reads it"
        )));
    }
    if command != "graph"
        && command != "imprints"
        && command != "enchant-plan"
        && command != "gear-plan"
        && command != "loadout"
        && command != "real-dps"
        && (parsed.raw("uncapped").is_some() || parsed.flag("uncapped"))
    {
        return Err(usage(format!(
            "--uncapped is not read by {command}; graph, imprints, enchant-plan, gear-plan, loadout and real-dps read it"
        )));
    }
    // `--from`/`--to`/`--step` are shared by `graph` and `scale`.
    if command != "graph" && command != "scale" {
        for name in ["from", "to", "step"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; graph and scale read it"
                )));
            }
        }
    }
    // `--build`/`--stars`/`--refresh` are priced by `firmament` alone; the JS accepts and ignores them elsewhere.
    if command != "firmament" {
        for name in ["build", "stars", "refresh"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; only firmament reads it"
                )));
            }
        }
    }
    // `--categories` is the weapons/skills page's condensed table; refused by name elsewhere, as the JS accepts and
    // ignores it.
    if command != "weapons" && command != "skills" && parsed.flag("categories") {
        return Err(usage(format!(
            "--categories is not read by {command}; weapons and skills read it"
        )));
    }
    // `--encounter`/`--all-encounters`/`--shortlist` are the loadout report's content and sample selectors; the JS
    // accepts and ignores them elsewhere, this CLI names them.
    if command != "loadout" && command != "real-dps" {
        for name in ["encounter", "all-encounters", "shortlist"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; loadout and real-dps read it"
                )));
            }
        }
    }
    // `--family`/`--sort`/`--cap-aware` are read by `imprints` and `--cap-aware` by `enchant-plan` and `loadout` too
    // (the JS validates `--sort` globally, which [`Values::new`] still does before this runs).
    if command != "imprints" {
        for name in ["family", "sort"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; imprints reads it"
                )));
            }
        }
        if command != "enchant-plan"
            && command != "gear-plan"
            && command != "loadout"
            && command != "real-dps"
            && (parsed.raw("cap-aware").is_some() || parsed.flag("cap-aware"))
        {
            return Err(usage(format!(
                "--cap-aware is not read by {command}; imprints, enchant-plan, gear-plan, loadout and real-dps read it"
            )));
        }
    }
    // `--shield`/`--soul-gem`/`--group`/`--repairs`/`--regen` are read by `enchant-plan` alone.
    if command != "enchant-plan" && command != "gear-plan" {
        for name in ["shield", "soul-gem", "group", "repairs", "regen"] {
            if parsed.raw(name).is_some() || parsed.flag(name) {
                return Err(usage(format!(
                    "--{name} is not read by {command}; enchant-plan and gear-plan read it"
                )));
            }
        }
    }
    // `--gear-lines`/`--line-points` are obsolete: `src/cli.js:1814-1816` prints a note on stderr and carries on, and
    // only the `theory` branch reads them at all (for that note alone). Accepted for `theory`; refused by name
    // everywhere else, as the JS accepts and ignores them there.
    if command != "theory" {
        for name in ["gear-lines", "line-points"] {
            if parsed.raw(name).is_some() {
                return Err(usage(format!(
                    "--{name} is not read by {command}; only theory prints the obsolete note"
                )));
            }
        }
    }
    // `checkOutputFlags` (`src/cli.js:892-897`): the command name in the message is `spell --list` / `scale --all`
    // when that branch has no JSON form. Only `spell --list` lacks one; every other `spell` mode has its document.
    let unsupported = if command == "scale" && parsed.flag("all") {
        Some("scale --all".to_owned())
    } else if command == "spell" && parsed.flag("list") {
        Some("spell --list".to_owned())
    } else if listed(JSON_COMMANDS) {
        None
    } else {
        Some(command.to_owned())
    };
    if parsed.flag("json") {
        if let Some(name) = unsupported {
            return Err(usage(format!(
                "--json is not supported by \"{name}\"; commands with JSON output: {JSON_COMMANDS}"
            )));
        }
    }
    Ok(())
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut out = Obj(vec![]);
    for (key, value) in pairs {
        out.set(key, value);
    }
    out
}

struct Parsed {
    positionals: Vec<String>,
    /// Flag name (without `--`) to its textual value; a boolean is present with no value.
    flags: Vec<(String, Option<String>)>,
}

impl Parsed {
    fn raw(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.as_deref())
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|(k, v)| k == name && v.is_none())
    }

    fn multi(&self, name: &str) -> Vec<String> {
        self.flags
            .iter()
            .filter(|(k, _)| k == name)
            .filter_map(|(_, v)| v.clone())
            .collect()
    }
}

/// Every `optsSpec` name of `src/cli.js`; anything outside this is an unknown option. Each is priced by at least one
/// command; [`check_output_flags`] refuses it by name everywhere it would be ignored, never silently.
const ALL_FLAGS: &str = concat!(
    "save target level armor health traits core offline weapon swing passive stacks rhythm unaware first-blow ",
    "health-share self-health-share bare base-stats no-effects behind backstab players blow-x categories build stars ",
    "refresh family sort shield soul-gem group repairs regen cap-aware encounter all-encounters shortlist objective ",
    "trials seed max-seconds max-blows no-carry samples old pair dual spam series uncapped theory race blade ",
    "gear-lines line-points gear-lb gear-cs vampire firmament star-stat star-skill star-damage spell list all-spells ",
    "standard potency pierce cast-speed magicka seconds mana-limit data no-rri all from to step skill gear-skill ",
    "damage-pct no-crit-damage no-passive json top out stat help game-build version",
);

fn in_flags(list: &str, name: &str) -> bool {
    list.split_whitespace().any(|f| f == name)
}

const BOOLEAN_FLAGS: &str = concat!(
    "theory json vampire firmament rhythm unaware first-blow behind pair dual spam no-crit-damage no-passive ",
    "no-rri help offline bare no-effects no-carry samples all old uncapped refresh cap-aware list all-spells standard ",
    "mana-limit soul-gem categories all-encounters version",
);

const MULTI: [&str; 3] = ["star-stat", "star-skill", "stat"];

/// `Object.keys(MARTIAL_PATHS)` (`src/data.js:223-239`): the `--passive` ids, in the table's own order.
const MARTIAL_PATH_NAMES: &str = concat!(
    "blademaster warblade vanguard ranger bladedancer bloodletter cutthroat assassin shadowdancer ",
    "juggernaut woodsman berserker crusader brawler windrunner",
);

fn parse(args: &[String]) -> Result<Parsed, CliError> {
    let mut positionals = Vec::new();
    let mut flags: Vec<(String, Option<String>)> = Vec::new();
    let mut i = 0;
    let mut rest_positional = false;
    while i < args.len() {
        let arg = &args[i];
        if rest_positional || !arg.starts_with('-') || arg == "-" {
            positionals.push(arg.clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            rest_positional = true;
            i += 1;
            continue;
        }
        let Some(body) = arg.strip_prefix("--") else {
            if arg == "-h" {
                flags.push(("help".into(), None));
                i += 1;
                continue;
            }
            return Err(usage(format!("Unknown option '{arg}'")));
        };
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v.to_owned())),
            None => (body, None),
        };
        if !in_flags(ALL_FLAGS, name) {
            return Err(usage(format!("Unknown option '--{name}'")));
        }
        if in_flags(BOOLEAN_FLAGS, name) {
            if inline.is_some() {
                return Err(usage(format!(
                    "Option '--{name}' does not take an argument"
                )));
            }
            flags.push((name.to_owned(), None));
            i += 1;
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => match args.get(i + 1) {
                Some(next) if !next.starts_with('-') => {
                    i += 1;
                    next.clone()
                }
                _ => {
                    return Err(usage(format!("Option '--{name} <value>' argument missing")));
                }
            },
        };
        if !MULTI.contains(&name) {
            // A repeated single-value option keeps its last value, as node's parseArgs does.
            flags.retain(|(k, _)| k != name);
        }
        flags.push((name.to_owned(), Some(value)));
        i += 1;
    }
    Ok(Parsed { positionals, flags })
}

#[derive(Clone, Copy)]
struct Range {
    min: f64,
    max: f64,
    int: bool,
    exclusive_min: bool,
}

const fn range(min: f64, max: f64, int: bool, exclusive_min: bool) -> Range {
    Range {
        min,
        max,
        int,
        exclusive_min,
    }
}

const ANY: Range = range(f64::NEG_INFINITY, f64::INFINITY, false, false);

/// Every numeric option `validateFlags` bounds, with its JS default.
const NUMERIC_FLAGS: [(&str, f64, Range); 30] = [
    ("level", THEORY_LEVEL, range(1.0, LEVEL_CAP, true, false)),
    ("stacks", 5.0, range(0.0, 5.0, true, false)),
    ("players", 1.0, range(1.0, f64::INFINITY, true, false)),
    ("health", 5000.0, range(0.0, f64::INFINITY, false, true)),
    ("armor", 0.0, range(0.0, f64::INFINITY, false, false)),
    ("backstab", 0.0, range(0.0, 1.0, false, false)),
    ("blow-x", 1.0, range(0.0, f64::INFINITY, false, true)),
    (
        "trials",
        MIN_STOCHASTIC_TRIALS as f64,
        range(1.0, f64::INFINITY, true, false),
    ),
    ("top", 20.0, range(1.0, f64::INFINITY, true, false)),
    ("potency", 0.0, ANY),
    ("pierce", 0.0, ANY),
    ("repairs", 1.0, range(0.0, f64::INFINITY, true, false)),
    ("regen", 0.0, range(0.0, f64::INFINITY, true, false)),
    ("seconds", 30.0, range(0.0, f64::INFINITY, false, true)),
    ("health-share", 1.0, range(0.0, 1.0, false, false)),
    ("self-health-share", 1.0, range(0.0, 1.0, false, false)),
    ("base-stats", 50.0, ANY),
    ("star-damage", 0.0, ANY),
    ("from", 0.0, ANY),
    ("to", 0.0, ANY),
    ("step", 10.0, range(0.0, f64::INFINITY, false, true)),
    ("gear-lb", 0.0, range(0.0, f64::INFINITY, false, false)),
    ("gear-cs", 0.0, range(0.0, f64::INFINITY, false, false)),
    ("damage-pct", 0.0, ANY),
    ("cast-speed", 0.0, ANY),
    ("magicka", 0.0, ANY),
    ("stars", 98.0, range(0.0, 98.0, true, false)),
    (
        "blade",
        DEFAULT_BLADE,
        range(1.0, f64::INFINITY, true, false),
    ),
    ("skill", -1.0, range(0.0, 34.0, true, false)),
    ("gear-skill", -1.0, range(0.0, 34.0, true, false)),
];

struct Values {
    theory: bool,
    json: bool,
    /// `--game-build`: the shipped build a card is priced under (`model.js:63-70`); default the audited build, and
    /// only an explicit `14512` selects the vendored cut.
    game_build: String,
    vampire: bool,
    firmament: bool,
    rhythm: bool,
    unaware: bool,
    first_blow: bool,
    behind: bool,
    pair: bool,
    dual: bool,
    spam: bool,
    crit_damage: bool,
    passive_on: bool,
    rri: bool,
    /// Every supported numeric flag that was given; absent stays out.
    nums: HashMap<&'static str, f64>,
    target: String,
    core: String,
    swing: String,
    traits: Vec<String>,
    weapon: Option<(f64, f64)>,
    /// `--shield`: `none`, `auto` or an item template id, lower-cased (the `enchant-plan` option).
    shield: String,
    /// `--soul-gem`: 5,000 extra enchantment points on every piece.
    soul_gem: bool,
    /// `--group`: the Potent Vs group, lower-cased (`undead`/`daedra`/`humanoid`/`animal`).
    group: String,
    race: Option<String>,
    blade: f64,
    star_damage: Option<f64>,
    base_stats: Option<f64>,
    no_effects: bool,
    star_stats: Vec<(String, f64)>,
    star_skills: Vec<(String, f64)>,
    /// `--save`: the slot, folder or `SaveData.txt` path; `None` takes the newest save.
    save: Option<String>,
    offline: bool,
    bare: bool,
    /// `--passive`: lower-cased path id, or `none` for no path.
    passive: Option<String>,
    /// `--objective`: the id exactly as typed (`printObjective` validates it against the list).
    objective: Option<String>,
    /// `--encounter`: the loadout content id, lower-cased (`validateFlags` bounds it).
    encounter: String,
    /// `--all-encounters`: one cap-aware section per content, in `ENCOUNTER_IDS` order.
    all_encounters: bool,
    /// `--shortlist`: raw text, so `Number()` and `.trim()` keep the JS's `0`/empty/`junk` distinction.
    shortlist: String,
    /// `--seed`, `--max-seconds`, `--max-blows`: raw strings, validated by [`sampled_options`] only when an
    /// objective is priced (the JS validates them inside `printObjective`, not in `validateFlags`).
    seed: Option<String>,
    max_seconds: Option<String>,
    max_blows: Option<String>,
    no_carry: bool,
    samples: bool,
    /// `--stat` as typed, in order: `compare` parses each one (the JS validates them inside the branch).
    stat: Vec<String>,
    /// `--data`: the probe capture file (on the other commands it is the ARENA2 directory).
    data: Option<String>,
    /// `--series`: raw comma list, split and validated by the graph command (the JS splits in the branch).
    series: Option<String>,
    /// `--uncapped`: the graph plots uncapped DPS; `imprints` ranks by uncapped DPS.
    uncapped: bool,
    /// `--family`: the imprints family key, exactly as typed (the JS looks it up case-insensitively).
    family: Option<String>,
    /// `--sort`: the imprints order, exactly as typed; `validateFlags` bounds it before the branch.
    sort: Option<String>,
    /// `--cap-aware`: imprints' boss order (the same as the default), named explicitly.
    cap_aware: bool,
    /// `--base-stats` exactly as typed (the graph subtitle prints the JS raw flag text).
    base_stats_raw: Option<String>,
    /// `--all`: `scale` prices every channel at once.
    all: bool,
    /// `--build`: raw comma list of firmament build ids (the command splits and trims it, as the JS does).
    build: Option<String>,
    /// `--list`: `spell --list`, the resolved spellbook table.
    list: bool,
    /// `--all-spells`: price every damaging spell, then its `--json` document.
    all_spells: bool,
    /// `--standard`: `spell` uses every standard record, not just the character's spellbook.
    standard: bool,
    /// `--spell`: the record to price by index or name.
    spell_query: Option<String>,
    /// `--mana-limit`: price the magicka pool instead of solving mana.
    mana_limit: bool,
    /// `--categories`: the weapons/skills page shows one winner per type per slot.
    categories: bool,
    /// `--gear-lines`/`--line-points`: obsolete, `theory` prints the JS note on stderr (presence only).
    obsolete_gear_note: bool,
}

fn range_text(what: &str, min: f64, max: f64, exclusive_min: bool) -> String {
    let one = if what == "integer" { "an" } else { "a" };
    if min == f64::NEG_INFINITY && max == f64::INFINITY {
        return format!("{one} finite {what}");
    }
    if max == f64::INFINITY {
        if exclusive_min {
            return if min == 0.0 {
                format!("{one} positive {what}")
            } else {
                format!("{one} {what} greater than {min}")
            };
        }
        return if min == 0.0 {
            format!("{one} non-negative {what}")
        } else {
            format!("{one} {what} at least {min}")
        };
    }
    if min == f64::NEG_INFINITY {
        return format!("{one} {what} at most {max}");
    }
    if exclusive_min {
        format!("{one} {what} greater than {min} and at most {max}")
    } else {
        format!("{one} {what} from {min} to {max}")
    }
}

fn num_flag(parsed: &Parsed, name: &str, def: f64, range: Range) -> Result<f64, CliError> {
    let Some(raw) = parsed.raw(name) else {
        return Ok(def);
    };
    let text = raw.trim();
    let value = if text.is_empty() {
        f64::NAN
    } else {
        string_to_number(text)
    };
    let what = if range.int { "integer" } else { "number" };
    let in_range = value.is_finite()
        && !(range.int && value.trunc() != value)
        && if range.exclusive_min {
            value > range.min
        } else {
            value >= range.min
        }
        && value <= range.max;
    if !in_range {
        return Err(usage(format!(
            "--{name} must be {}, got \"{raw}\"",
            range_text(what, range.min, range.max, range.exclusive_min)
        )));
    }
    Ok(value)
}

fn weapon_keys() -> String {
    WEAPONS
        .iter()
        .map(|(id, _)| id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn swing_mod_keys() -> Vec<&'static str> {
    vec![
        "StrikeLeft",
        "StrikeRight",
        "StrikeUp",
        "StrikeDownRight",
        "StrikeDownLeft",
        "StrikeDown",
    ]
}

fn race_id(race: &str) -> Option<f64> {
    match race.to_lowercase().as_str() {
        "breton" => Some(THEORY_RACES.breton),
        "redguard" => Some(THEORY_RACES.redguard),
        "nord" => Some(THEORY_RACES.nord),
        "darkelf" => Some(THEORY_RACES.darkelf),
        "highelf" => Some(THEORY_RACES.highelf),
        "woodelf" => Some(THEORY_RACES.woodelf),
        "khajiit" => Some(THEORY_RACES.khajiit),
        "argonian" => Some(THEORY_RACES.argonian),
        _ => None,
    }
}

fn race_keys() -> String {
    [
        "breton", "redguard", "nord", "darkelf", "highelf", "woodelf", "khajiit", "argonian",
    ]
    .join(", ")
}

/// `src/cli.js` `WEAPON_MATERIAL_MAX`: `MATERIALS.length - 1`.
const WEAPON_MATERIAL_MAX: f64 = 9.0;

fn weapon_flag(raw: &str) -> Result<(f64, f64), CliError> {
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.len() > 2 {
        return Err(usage(format!(
            "--weapon expects template or template:material (e.g. 121:9), got \"{raw}\""
        )));
    }
    let tpl = string_to_number(parts[0]);
    let Some((_, template)) = WEAPONS
        .iter()
        .find(|(id, _)| *id as f64 == tpl && tpl.trunc() == tpl)
    else {
        return Err(usage(format!(
            "--weapon: unknown weapon template {}. Melee templates: {}",
            parts[0],
            weapon_keys()
        )));
    };
    if template.ammo == Some(true) {
        return Err(usage(format!(
            "--weapon template {tpl} is ammunition, not a weapon"
        )));
    }
    let mut material = 9.0;
    if parts.len() == 2 {
        let raw_material = parts[1].trim();
        material = string_to_number(raw_material);
        if raw_material.is_empty()
            || material.trunc() != material
            || material < 0.0
            || material > WEAPON_MATERIAL_MAX
        {
            return Err(usage(format!(
                "--weapon material must be an integer from 0 to {WEAPON_MATERIAL_MAX}, got \"{}\"",
                parts[1]
            )));
        }
    }
    Ok((tpl, material))
}

fn valid_targets() -> Vec<String> {
    let mut out: Vec<String> = [
        "soft", "tough", "armoured", "human", "boss", "gate", "breach", "ruhn",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    for id in ENCOUNTER_IDS {
        if !out.iter().any(|t| t == id) {
            out.push(id.to_owned());
        }
    }
    out
}

impl Values {
    fn new(parsed: &Parsed) -> Result<Self, CliError> {
        let mut nums = HashMap::new();
        for &(name, def, bounds) in &NUMERIC_FLAGS {
            if parsed.raw(name).is_some() {
                nums.insert(name, num_flag(parsed, name, def, bounds)?);
            }
        }
        if let Some(raw) = parsed.raw("blade") {
            let template = string_to_number(raw);
            if template.trunc() != template || !WEAPONS.iter().any(|(id, _)| *id as f64 == template)
            {
                return Err(usage(format!(
                    "--blade: unknown weapon template {raw}. Melee templates: {}",
                    weapon_keys()
                )));
            }
        }
        let swing = parsed.raw("swing").unwrap_or("random").to_owned();
        if swing != "random" && !swing_mod_keys().contains(&swing.as_str()) {
            return Err(usage(format!(
                "--swing must be random or one of {}, got \"{swing}\"",
                swing_mod_keys().join(", ")
            )));
        }
        let traits: Vec<String> = parsed
            .raw("traits")
            .unwrap_or("")
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        for trait_name in &traits {
            if !BOSS_TRAITS.contains(&trait_name.as_str()) {
                return Err(usage(format!(
                    "--traits has no \"{trait_name}\"; choose {}",
                    BOSS_TRAITS.join(", ")
                )));
            }
        }
        // `validateFlags` (`src/cli.js:360-364`): `--traits`, then `--passive` (365-370), then `--race` (371-373).
        let passive = match parsed.raw("passive") {
            Some(raw) => {
                let passive = raw.to_lowercase();
                if passive != "none" && !in_flags(MARTIAL_PATH_NAMES, &passive) {
                    return Err(usage(format!(
                        "--passive must be none or one of {}, got \"{raw}\"",
                        MARTIAL_PATH_NAMES
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
                Some(passive)
            }
            None => None,
        };
        if let Some(race) = parsed.raw("race") {
            if race_id(race).is_none() {
                return Err(usage(format!(
                    "--race must be one of {}, got \"{race}\"",
                    race_keys()
                )));
            }
        }
        // `validateFlags` (`src/cli.js:374-376`): the imprints order, checked here for every command as the JS does.
        if let Some(sort) = parsed.raw("sort") {
            if !["boss", "uncapped", "conditional"].contains(&sort) {
                return Err(usage(format!(
                    "--sort must be boss, uncapped or conditional, got \"{sort}\""
                )));
            }
        }
        // `validateFlags` (`src/cli.js:377-382`): `--shield` must be a template number, `none` or `auto`. It is
        // checked BEFORE `--game-build` (`:383-385`), so two bad flags name the shield.
        let shield = match parsed.raw("shield") {
            Some(raw) => {
                let shield = raw.to_lowercase();
                if shield != "none"
                    && shield != "auto"
                    && (shield.is_empty()
                        || dfo_core::enchants::item_enchantment_name(&Str(shield.clone()))
                            .is_none())
                {
                    return Err(usage(format!(
                        "--shield must be a template number, none or auto, got \"{raw}\""
                    )));
                }
                shield
            }
            None => "auto".to_owned(),
        };
        // `validateFlags` (`src/cli.js:383-385`): the shipped build, checked after `--shield` and before `--weapon`.
        if let Some(game_build) = parsed.raw("game-build") {
            if !GAME_BUILDS.contains(&game_build) {
                return Err(usage(format!(
                    "--game-build must be one of {}, got \"{game_build}\"",
                    GAME_BUILDS.join(", ")
                )));
            }
        }
        // `validateFlags` (`src/cli.js:386`): `--weapon` is checked before `--encounter` (387-389).
        let weapon = match parsed.raw("weapon") {
            Some(raw) => Some(weapon_flag(raw)?),
            None => None,
        };
        // `validateFlags` (`src/cli.js:387-389`): every command's `--encounter`, checked before the branch runs.
        if let Some(encounter) = parsed.raw("encounter") {
            if !ENCOUNTER_IDS.contains(&encounter.to_lowercase().as_str()) {
                return Err(usage(format!(
                    "--encounter must be one of {}, got \"{encounter}\"",
                    ENCOUNTER_IDS.join(", ")
                )));
            }
        }
        let core = parsed.raw("core").unwrap_or("overhaul").to_owned();
        if !matches!(core.to_lowercase().as_str(), "overhaul" | "classic") {
            return Err(usage(format!(
                "unknown core \"{core}\" (choose overhaul, classic)"
            )));
        }
        let target = parsed.raw("target").unwrap_or("armoured").to_owned();
        if !valid_targets().iter().any(|t| *t == target.to_lowercase()) {
            return Err(usage(format!(
                "unknown target \"{target}\" (choose {})",
                valid_targets().join(", ")
            )));
        }
        let blade = nums.get("blade").copied().unwrap_or(DEFAULT_BLADE);
        let star_damage = nums.get("star-damage").copied();
        let base_stats = nums.get("base-stats").copied();
        let (star_stats, star_skills) = star_options(parsed)?;
        Ok(Values {
            theory: parsed.flag("theory"),
            json: parsed.flag("json"),
            game_build: parsed
                .raw("game-build")
                .unwrap_or(DEFAULT_GAME_BUILD)
                .to_owned(),
            vampire: parsed.flag("vampire"),
            firmament: parsed.flag("firmament"),
            rhythm: parsed.flag("rhythm"),
            unaware: parsed.flag("unaware"),
            first_blow: parsed.flag("first-blow"),
            behind: parsed.flag("behind"),
            pair: parsed.flag("pair"),
            dual: parsed.flag("dual"),
            spam: parsed.flag("spam"),
            crit_damage: !parsed.flag("no-crit-damage"),
            passive_on: !parsed.flag("no-passive"),
            rri: !parsed.flag("no-rri"),
            nums,
            target,
            core,
            swing,
            traits,
            weapon,
            shield,
            soul_gem: parsed.flag("soul-gem"),
            group: parsed
                .raw("group")
                .map(|g| g.to_lowercase())
                .unwrap_or_else(|| "daedra".to_owned()),
            race: parsed.raw("race").map(str::to_owned),
            blade,
            star_damage,
            base_stats,
            no_effects: parsed.flag("no-effects"),
            star_stats,
            star_skills,
            save: parsed.raw("save").map(str::to_owned),
            offline: parsed.flag("offline"),
            bare: parsed.flag("bare"),
            passive,
            objective: parsed.raw("objective").map(str::to_owned),
            encounter: parsed.raw("encounter").unwrap_or("breach").to_lowercase(),
            all_encounters: parsed.flag("all-encounters"),
            shortlist: parsed.raw("shortlist").unwrap_or("0").to_owned(),
            seed: parsed.raw("seed").map(str::to_owned),
            max_seconds: parsed.raw("max-seconds").map(str::to_owned),
            max_blows: parsed.raw("max-blows").map(str::to_owned),
            no_carry: parsed.flag("no-carry"),
            samples: parsed.flag("samples"),
            stat: parsed.multi("stat"),
            data: parsed.raw("data").map(str::to_owned),
            series: parsed.raw("series").map(str::to_owned),
            uncapped: parsed.flag("uncapped"),
            family: parsed.raw("family").map(str::to_owned),
            sort: parsed.raw("sort").map(str::to_owned),
            cap_aware: parsed.flag("cap-aware"),
            base_stats_raw: parsed.raw("base-stats").map(str::to_owned),
            all: parsed.flag("all"),
            build: parsed.raw("build").map(str::to_owned),
            list: parsed.flag("list"),
            all_spells: parsed.flag("all-spells"),
            standard: parsed.flag("standard"),
            spell_query: parsed.raw("spell").map(str::to_owned),
            mana_limit: parsed.flag("mana-limit"),
            categories: parsed.flag("categories"),
            obsolete_gear_note: parsed.raw("gear-lines").is_some()
                || parsed.raw("line-points").is_some(),
        })
    }

    fn num(&self, name: &str, def: f64) -> f64 {
        self.nums.get(name).copied().unwrap_or(def)
    }
}

/// The `starOptions` pairs: (attribute or skill id, points).
type StarPairs = (Vec<(String, f64)>, Vec<(String, f64)>);

/// `src/cli.js` `starOptions`: the `--firmament` presets, then the `name=value` pairs (each capped at +-15).
fn star_options(parsed: &Parsed) -> Result<StarPairs, CliError> {
    const FIRM_CHANNEL_MAX: f64 = 15.0;
    let preset = parsed.flag("firmament");
    let mut stats: Vec<(String, f64)> = if preset {
        ["strength", "agility", "speed", "luck"]
            .iter()
            .map(|k| ((*k).to_owned(), 15.0))
            .collect()
    } else {
        vec![]
    };
    let mut skills: Vec<(String, f64)> = if preset {
        ["29", "34", "19"]
            .iter()
            .map(|k| ((*k).to_owned(), 15.0))
            .collect()
    } else {
        vec![]
    };
    let pairs = |name: &str| -> Vec<String> {
        parsed
            .multi(name)
            .iter()
            .flat_map(|x| x.split(','))
            .map(|x| x.trim().to_owned())
            .filter(|x| !x.is_empty())
            .collect()
    };
    for part in pairs("star-stat") {
        let Some((key, value)) = split_pair(&part, true) else {
            return Err(usage(format!("--star-stat expects name=value, got {part}")));
        };
        let key = key.to_lowercase();
        if ![
            "strength",
            "intelligence",
            "willpower",
            "agility",
            "endurance",
            "personality",
            "speed",
            "luck",
        ]
        .contains(&key.as_str())
        {
            return Err(usage(format!("unknown attribute {key}")));
        }
        let value = string_to_number(&value);
        if !(-FIRM_CHANNEL_MAX..=FIRM_CHANNEL_MAX).contains(&value) {
            return Err(usage(format!(
                "Firmament attribute channel is capped at +-{FIRM_CHANNEL_MAX}"
            )));
        }
        match stats.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => stats.push((key, value)),
        }
    }
    for part in pairs("star-skill") {
        let Some((id, value)) = split_pair(&part, false) else {
            return Err(usage(format!("--star-skill expects id=value, got {part}")));
        };
        let id = string_to_number(&id);
        if !(0.0..35.0).contains(&id) {
            return Err(usage(format!("bad skill id {}", number_to_string(id))));
        }
        let value = string_to_number(&value);
        if !(-FIRM_CHANNEL_MAX..=FIRM_CHANNEL_MAX).contains(&value) {
            return Err(usage(format!(
                "Firmament skill channel is capped at +-{FIRM_CHANNEL_MAX}"
            )));
        }
        let key = if id == id.trunc() {
            (id as i64).to_string()
        } else {
            number_to_string(id)
        };
        match skills.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => skills.push((key, value)),
        }
    }
    Ok((stats, skills))
}

/// `^([a-z]+)=(-?\d+)$` or `^(\d+)=(-?\d+)$`, the two patterns `starOptions` tests.
fn split_pair(part: &str, letters: bool) -> Option<(String, String)> {
    let (key, value) = part.split_once('=')?;
    let digits_ok = |s: &str| {
        let body = s.strip_prefix('-').unwrap_or(s);
        !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
    };
    if !digits_ok(value) {
        return None;
    }
    let key_ok = !key.is_empty()
        && key.chars().all(|c| {
            if letters {
                c.is_ascii_alphabetic()
            } else {
                c.is_ascii_digit()
            }
        });
    key_ok.then(|| (key.to_owned(), value.to_owned()))
}

// ---------------------------------------------------------------------------------------------------------------
// shared output helpers: the JS number formats and the ASCII table every command card uses (src/cli.js:386-400)
// ---------------------------------------------------------------------------------------------------------------

/// JS `(Math.round(v * 10) / 10).toFixed(1)`. A result of `-0` prints unsigned (`(-0).toFixed(1)` is `"0.0"`), and
/// `toFixed` itself switches to `String(x)` at 1e21 and above (`(1e21).toFixed(1)` is `"1e+21"`).
fn fmt(v: &Value) -> String {
    let n = v.to_number();
    if n.is_finite() {
        let r = math_round(n * 10.0) / 10.0;
        if r.abs() >= 1e21 {
            number_to_string(r)
        } else if r == 0.0 {
            "0.0".to_owned()
        } else {
            format!("{r:.1}")
        }
    } else {
        "-".to_owned()
    }
}

/// JS `(Math.round(v * 100) / 100).toFixed(2)`, with the same `-0` and 1e21 rules as [`fmt`].
fn fmt2(v: &Value) -> String {
    let n = v.to_number();
    if n.is_finite() {
        let r = math_round(n * 100.0) / 100.0;
        if r.abs() >= 1e21 {
            number_to_string(r)
        } else if r == 0.0 {
            "0.00".to_owned()
        } else {
            format!("{r:.2}")
        }
    } else {
        "-".to_owned()
    }
}

/// JS `` `${Math.round(v * 100)}%` ``: `String(-0)` is `"0"`, so a rounded `-0` prints `"0%"`. `number_to_string` is
/// JS `String`, so a huge rounded value keeps JS's exponent form (`1e+21`, not a long digit run).
fn pc(v: &Value) -> String {
    let n = v.to_number();
    if n.is_finite() {
        format!("{}%", number_to_string(math_round(n * 100.0)))
    } else {
        "-".to_owned()
    }
}

fn cell(v: &Value) -> String {
    match v {
        Undefined | Null => String::new(),
        _ => v.to_js_string(),
    }
}

/// JS `String.prototype.length`: UTF-16 code units, not bytes or chars.
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `s.padStart(width)` / `s.padEnd(width)`: pad to `width` UTF-16 code units, as the JS `table` does.
fn pad(s: &str, width: usize, right: bool) -> String {
    let fill = width.saturating_sub(utf16_len(s));
    if right {
        format!("{}{s}", " ".repeat(fill))
    } else {
        format!("{s}{}", " ".repeat(fill))
    }
}

fn table(rows: &[Vec<String>], headers: &[&str], aligns: &[bool]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|h| utf16_len(h)).collect();
    for row in rows {
        for (i, c) in row.iter().enumerate() {
            if let Some(w) = widths.get_mut(i) {
                *w = (*w).max(utf16_len(c));
            }
        }
    }
    let line = |cells: &[String]| {
        // The JS `widths[i]` is undefined past the last header, and `padEnd(undefined)` is a no-op: the cell is
        // joined unpadded, never an index panic (`src/cli.js:396-400`).
        let joined: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| match widths.get(i) {
                Some(w) => pad(c, *w, aligns.get(i).copied().unwrap_or(false)),
                None => c.clone(),
            })
            .collect();
        joined.join("  ").trim_end().to_owned()
    };
    let header: Vec<String> = headers.iter().map(|h| (*h).to_owned()).collect();
    let mut out = vec![
        line(&header),
        line(
            &headers
                .iter()
                .map(|h| "-".repeat(utf16_len(h)))
                .collect::<Vec<_>>(),
        ),
    ];
    out.extend(rows.iter().map(|r| line(r)));
    out.join("\n")
}

/// `r.ttk ? `${fmt(r.ttk)} s` : '-'` (`src/cli.js:726,2166`): a null/undefined/zero/NaN ttk prints `-`.
fn ttk_cell(ttk: Option<f64>) -> String {
    match ttk {
        Some(t) if Num(t).truthy() => format!("{} s", fmt(&Num(t))),
        _ => "-".to_owned(),
    }
}

/// `r.health.toLocaleString()` (en-US grouping; the same formatter the enchant plan pins). Every caller guards the
/// value with its JS truthiness first, and `health` is finite by construction (`finite_or`), so the formatter only sees
/// a finite number.
fn grouped(v: &Value) -> String {
    dfo_core::enchant_plan::grouped_number_of(v.to_number())
}

// ---------------------------------------------------------------------------------------------------------------
// JSON.stringify(v, null, 2): the only encoder `--json` needs (undefined omitted in objects, null in arrays)
// ---------------------------------------------------------------------------------------------------------------

fn json(v: &Value) -> String {
    let mut out = String::new();
    write_json(v, 0, &mut out);
    out
}

/// `JSON.stringify(v)`: the compact form the text card embeds with a template literal (`${JSON.stringify(...)}`).
fn json_compact(v: &Value) -> String {
    let mut out = String::new();
    write_json_compact(v, &mut out);
    out
}

fn write_json_compact(v: &Value, out: &mut String) {
    match v {
        Undefined | Null => out.push_str("null"),
        Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Num(n) => {
            if n.is_finite() {
                out.push_str(&number_to_string(*n));
            } else {
                out.push_str("null");
            }
        }
        Str(s) => write_json_string(s, out),
        Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_compact(item, out);
            }
            out.push(']');
        }
        Obj(entries) => {
            out.push('{');
            let mut first = true;
            for (k, val) in entries.iter().filter(|(_, v)| !matches!(v, Undefined)) {
                if !first {
                    out.push(',');
                }
                first = false;
                write_json_string(k, out);
                out.push(':');
                write_json_compact(val, out);
            }
            out.push('}');
        }
    }
}

fn write_json(v: &Value, level: usize, out: &mut String) {
    match v {
        Undefined | Null => out.push_str("null"),
        Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Num(n) => {
            if n.is_finite() {
                out.push_str(&number_to_string(*n));
            } else {
                out.push_str("null");
            }
        }
        Str(s) => write_json_string(s, out),
        Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                push_indent(level + 1, out);
                write_json(item, level + 1, out);
            }
            out.push('\n');
            push_indent(level, out);
            out.push(']');
        }
        Obj(entries) => {
            let entries: Vec<_> = entries
                .iter()
                .filter(|(_, v)| !matches!(v, Undefined))
                .collect();
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (k, val)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                push_indent(level + 1, out);
                write_json_string(k, out);
                out.push_str(": ");
                write_json(val, level + 1, out);
            }
            out.push('\n');
            push_indent(level, out);
            out.push('}');
        }
    }
}

fn push_indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    // Local invariants (not oracle checks): these pin the JS facts the formatters must reproduce, each read from the
    // real engine while writing this port (`(-0).toFixed(1)` is `"0.0"`, `String(-0)` is `"0"`).
    #[test]
    fn terminal_output_keeps_layout_whitespace_and_shows_other_control_bytes() {
        // A save or capture string can carry an escape byte, which would drive a terminal. It is shown as U+FFFD; the
        // card's own `\n`/`\t` stay (the layout) and `\r` is stripped (it would rewrite the line). A local invariant: the
        // JS writes the bytes raw. A `--json` document never passes through this (see `main`'s `json` gate).
        assert_eq!(for_terminal("a\nb\tc"), "a\nb\tc");
        assert_eq!(for_terminal("a\rb"), "a\u{fffd}b");
        assert_eq!(for_terminal("x\u{1b}[31my"), "x\u{fffd}[31my");
        assert_eq!(for_terminal("bell\u{7}"), "bell\u{fffd}");
        assert_eq!(for_terminal("plain"), "plain");
    }

    #[test]
    fn json_output_is_never_control_stripped() {
        // The gate `main` uses: a `--json` document keeps a raw control byte (the encoder writes `\u` escapes, and a
        // reader parses the exact bytes); the terminal card replaces it. A local invariant.
        assert_eq!(
            printed(true, "{\"n\":\"a\u{1b}b\"}"),
            "{\"n\":\"a\u{1b}b\"}"
        );
        assert_eq!(printed(false, "a\u{1b}b"), "a\u{fffd}b");
        assert_eq!(printed(true, "a\rb"), "a\rb");
        assert_eq!(printed(false, "a\rb"), "a\u{fffd}b");
    }

    #[test]
    fn a_text_table_before_a_json_document_is_still_stripped() {
        // `spell --all-spells --json` prints a TEXT table, then the JSON document, as ONE string (`all_spells_output`).
        // The table can carry an escape byte from a spell NAME, so it must be stripped; the appended JSON document must
        // stay byte-identical. `printed(true, ..)` at the boundary would let the table's byte through untouched.
        let priced = vec![spell::Priced {
            sp: obj([
                ("name", Str("Bad\u{1b}[31mSpell".into())),
                ("index", Num(1.0)),
            ]),
            r: obj([
                ("school", Num(0.0)),
                ("cost", Num(1.0)),
                ("damage", Num(1.0)),
                ("dps", Num(1.0)),
                ("castSeconds", Num(1.0)),
                ("castsPerPool", Num(1.0)),
                ("poolDamage", Num(1.0)),
            ]),
        }];
        let out = crate::commands::spell::all_spells_output(&priced, true);
        assert!(
            !out.contains('\u{1b}'),
            "the table's escape byte is stripped: {out:?}"
        );
        assert!(out.contains('\u{fffd}'), "shown as U+FFFD, not dropped");
        // The JSON document appended after the table keeps the encoder's `\u001b` escape.
        assert!(out.contains("\\u001b"), "the JSON escape stays: {out}");
    }

    #[test]
    fn padded_zero_is_unsigned_like_to_fixed() {
        assert_eq!(fmt(&Num(-0.0)), "0.0");
        assert_eq!(fmt(&Num(-0.04)), "0.0");
        assert_eq!(fmt(&Num(-0.06)), "-0.1");
        assert_eq!(fmt2(&Num(-0.0)), "0.00");
        assert_eq!(fmt2(&Num(-0.004)), "0.00");
        // `Math.round(-0.001 * 100)` is `-0`, and `(-0).toFixed(2)` is `"0.00"`.
        assert_eq!(fmt2(&Num(-0.001)), "0.00");
        assert_eq!(fmt2(&Num(-0.04)), "-0.04");
        assert_eq!(fmt2(&Num(-0.006)), "-0.01");
        assert_eq!(pc(&Num(-0.0)), "0%");
        assert_eq!(pc(&Num(-0.004)), "0%");
        assert_eq!(pc(&Num(-0.006)), "-1%");
        assert_eq!(pc(&Num(-0.04)), "-4%");
        // `String` keeps the exponent form a huge number rounds to (`1e+21`), not a long digit run.
        assert_eq!(pc(&Num(1e19)), "1e+21%");
        // `toFixed` switches to `String(x)` at 1e21 and above, after the rounding step.
        assert_eq!(fmt(&Num(1e20)), "100000000000000000000.0");
        assert_eq!(fmt(&Num(1e21)), "1e+21");
        assert_eq!(fmt(&Num(1.5e21)), "1.5e+21");
        assert_eq!(fmt2(&Num(1e21)), "999999999999999868928.00");
        assert_eq!(fmt2(&Num(1.5e21)), "1.5e+21");
    }

    #[test]
    fn allowance_dry_at_zero_is_spent_not_never() {
        let report = obj([
            (
                "law",
                obj([
                    ("rate", Num(150.0)),
                    ("depth", Num(750.0)),
                    ("share", Num(12000.0)),
                ]),
            ),
            ("sustainedDps", Num(150.0)),
            ("saturated", Bool(true)),
            ("burst5Dps", Num(259.6)),
            // JS `dryAt != null` is true for 0; only null/undefined mean "never spent".
            ("dryAt", Num(0.0)),
            ("averageDps", Num(157.9)),
            ("share", Num(12000.0)),
            ("landedShare", Num(0.22)),
        ]);
        let rows = crate::commands::build::allowance_rows(&report);
        assert_eq!(
            rows[1][2],
            "first 5 s: the 750.0 bucket plus refill; spent after 0.0 s"
        );
        let mut never = report.clone();
        never.set("dryAt", Null);
        assert_eq!(
            crate::commands::build::allowance_rows(&never)[1][2],
            "first 5 s: the 750.0 bucket plus refill; never spent"
        );
    }

    #[test]
    fn table_widths_count_utf16_units() {
        // `'あ'.length === 1`; Rust `'あ'.len_utf8()` is 3. A two-character name must pad to the header's width, not
        // past it, so a table of CJK text keeps JS's column alignment.
        assert_eq!(utf16_len("あ"), 1);
        assert_eq!(utf16_len("😀"), 2);
        assert_eq!(pad("あい", 5, false), "あい   ");
        assert_eq!(pad("あい", 5, true), "   あい");
        assert_eq!(pad("😀", 3, false), "😀 ");
        let out = table(
            &[vec!["あ".to_owned(), "1".to_owned()]],
            &["名前", "n"],
            &[false, true],
        );
        // The JS oracle for these exact inputs: `header.length` counts UTF-16 units (NOT bytes), so the column is two
        // wide and `あ` pads with one space, never with three.
        assert_eq!(out, "名前  n\n--  -\nあ   1");
    }
}
