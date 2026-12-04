# Architecture

DFO Forge is three Rust crates and a tooling crate:

| Crate | Role |
|---|---|
| `dfo-core` | The rules: pure functions and small state machines, plain data in and numbers out. No file I/O, no clock, no ambient randomness. |
| `dfo-buildfile` | The build file: a versioned JSON document (`serde`/`serde_json`) the GUI opens and saves. Kept out of `dfo-core` so the rules stay std-only. |
| `dfo-forge` | The `dfo-forge` binary: argument parsing, save and spellbook reading, formatting, HTML pages and exit codes. Every number comes from `dfo-core`. |
| `xtask` | `cargo xtask`: the gate, the docs tier, the snapshot recorder, the generated-table lock, the frozen-manifest tools, the dist pin check and the mutation tool. |

`Cargo.toml` at the root is the workspace; `Cargo.lock` is committed, so
`cargo install --locked --path dfo-forge` is reproducible. `dfo-core` has no
dependencies beyond std; `dfo-forge` uses `serde_json` and `serde` (the node
cap in `js_json` is a `serde` visitor), and `dfo-buildfile` uses `serde` with
`derive` and `serde_json`. `flate2` is a dev-dependency of both
crates, whose tests read the gzipped sample and snapshots, and `xtask` uses
`flate2`, `serde_json` and `libc`. Neither `flate2` nor `libc` is linked into
the binary; [`THIRD-PARTY-NOTICES`](../THIRD-PARTY-NOTICES) lists what is.

## `dfo-core` modules

| Group | Modules |
|---|---|
| Numbers and randomness | `round` (JS numeric semantics the model leans on), `rng` (named independent streams), `rolls`, `value` (the dynamic record type and its text codec), `vectors_canon` (the codec's token form for the golden vectors) |
| Hit model | `model_blow`, `blow_outcomes`, `damage`, `swing`, `dual_wield`, `gear_lines`, `sockets`, `loot` |
| Targets and foes | `target`, `mint`, `gear`, `boot`, `vendored`, `boss_traits`, `encounters` |
| Fights | `analyze`, `fight`, `simulate_fight`, `relay_fight`, `relay_claim`, `purse`, `objectives`, `flow_state`, `durability`, `cws`, `enchants`, `spells` |
| Planning | `theory`, `maxprofile`, `gear_profile`, `imprints`, `enchant_plan`, `firmament`, `firmament_law`, `real_build`, `loadout_shortlist` |
| Save, probe, GUI | `save`, `sidebar`, `forge`, `forge_gear`, `probe`, `fault`, `allowance` |
| Data | `generated` (the tables and their manifest) |

`lib.rs` declares them alphabetically. A module header names the rule it
implements and the reference lines it follows; the `path:line` citations resolve
as [`SOURCES.md`](SOURCES.md) describes.

## `dfo-forge` modules

| Module | Role |
|---|---|
| `main` | The parser, flag validation, command branches, the theory/save character, targets and exit codes |
| `saves` | Read-only save discovery and loading; the launcher config and `SPELLS.STD` lookup |
| `js_json` | Lossy UTF-8 decode and repaired surrogate escapes before `serde_json`, matching `JSON.parse` |
| `graph`, `report`, `probe`, `firmament`, `imprints`, `enchant`, `enchant_plan`, `tradeoff`, `spell`, `spells_report`, `theory`, `weapons`, `loadout` | One module per page or card: pure data in, strings or HTML out |

The page writers go through one create-only writer (`O_CREAT|O_EXCL`): an
existing output path is refused with exit 2 and left untouched.

## Generated tables and their lock

`dfo-core/src/generated/*.rs` are committed. Each file's header records the
reference source it came from; the headers are provenance and are not edited.
`cargo xtask data --check` (and `cargo test -p dfo-core --test generated_lock`)
verifies every file against `dfo-core/src/generated/MANIFEST`, a sha256 per
file plus the provenance line. A hand edit is recorded with
`cargo xtask data --lock --hand-edited --reason <why>`; the lock then says so
rather than borrowing the checked-out revision.

The generator ran against the reference tree at the `last-js` tag; the
committed files are the source of record.

## The value codec

`dfo_core::value` holds the dynamic record type the model reads (a character,
an item, a scenario) and a canonical text codec the golden vectors use: one
token per value with no spaces, `u`/`n` for undefined/null, `b1`/`b0` for
booleans, `d` and 16 hex digits of the IEEE bits for a number, `s`, UTF-16 units
in hex and `;` for a string, and bracketed arrays and objects. The grammar is
on the module header (`dfo-core/src/value.rs`). A vector file holds one case per
line (`kind token token ...`); the families that record a call put `=>` between
its inputs and its outputs.

## Test tiers

| Tier | Where | What it proves |
|---|---|---|
| Unit and local-invariant tests | `dfo-core/tests`, `dfo-forge/tests` | Local rules, boundaries, guards and refusals |
| Frozen golden sample | `tests/frozen/*.txt.gz` + `MANIFEST` | The Rust answer equals the recorded reference answer, bit for bit, on a committed deterministic sample |
| Frozen oracle answers | `tests/frozen/oracle/` | The stdout of the three dfo-core differential scripts, replayed by `dfo-core/tests/planner_mutants.rs`, `probe.rs` and `sidebar.rs` |
| CLI snapshots | `dfo-forge/tests/snapshots/*.snap` + `MANIFEST` | One recorded answer per differential target: stdout, stderr and exit code replay byte for byte |
| Tooling tests | `xtask/tests`, `xtask/src` | The gate's own command line, the docs-tier path list, the link check, the recorder's decisions |

A missing, corrupt or short answer is a hard failure, never a skip. Under
`cargo xtask gate` and `cargo xtask test`, every `dfo-core` and `dfo-forge` test
runs with a PATH that holds only `sh` and `head`, so a stray external spawn
fails instead of passing. The `xtask` tests spawn `cargo`, so the gate runs them
afterwards as a separate `cargo test -p xtask` step.

`cargo xtask gate` checks the generated lock, the frozen manifests and the
snapshots' own seals, then formatting and clippy, then runs the whole suite, the
snapshot coverage check (every stored call was asked for) and the `xtask`
tests. The first failure stops the run unless `--keep-going` is passed.
`--quick` skips ten heavy suites by name (the run prints them); `--full` adds
the opt-in `PLANNERS_SLOW` tier; `--tests a,b` runs only the named suites.

A documentation-only change runs `cargo xtask docs` instead of the gate: the
same `dist:` citation check, the two tests that read documentation
(`ported_waivers`, `third_party_notices`) and a check that every relative link
target in the Markdown exists. It takes seconds on a warm build. "Documentation
only" means every changed path matches `xtask/docs-only.paths`; the pre-push
hook and the CI tier job both read that one file, and anything unclear (a new
branch, a force push, an empty diff) runs the full gate.

### The full-vector tier

The frozen sample is a deterministic subset. The full generated set is not
committed; it is reproducible from the `last-js` tag, where the generator lives:

```sh
git checkout last-js
DFO_VECTORS_DIR=/absolute/path/to/vectors node tools/rust-vectors.mjs
```

The generator writes one `.txt` per module into `DFO_VECTORS_DIR`; it prices
spells against a synthetic spell book, so it needs no game files. Check out this
revision again and run the suite against the same directory:

```sh
DFO_VECTORS_DIR=/absolute/path/to/vectors cargo test -p dfo-core
```

The full tier is the only tier that is not committed; the sample is what a
fresh checkout runs.

### Snapshots and their identity

A snapshot call is identified by test name and call number (`common/snapshot.rs`);
its argv, cwd, extra environment, stdin and fixture contents must match. The
Rust binary is the only recorder (`cargo xtask bless`, or
`DFO_ORACLE=record-rust` in the harness). Re-recording an intended change
requires `--moved <target>::<test> --reason <id>`, and the reason is kept in the
`MANIFEST`. An undeclared move keeps its committed bytes, so a run over an
unchanged tree touches no file. Two recordings of the same tree produce the same
payload but not the same gzip container, so the recorder compares decoded
per-test bytes.

### Environment variables

| Variable | Effect |
|---|---|
| `DFO_VECTORS_DIR` | Read the full generated vector set instead of the frozen sample |
| `DFO_FROZEN_DIR` | Read another copy of the frozen sample |
| `DFO_ORACLE` | The CLI harness mode: `snapshot` (the default) replays, `record-rust` records from the Rust binary, `record` records from a test's own live closure |
| `DFO_SNAPSHOT_DIR`, `DFO_SNAPSHOT_STAGE` | Where a recording writes and stages its parts |
| `DFO_ORACLE_STATS` | A file each snapshot call appends one line to; the gate's coverage step reads it |
| `PLANNERS_SLOW` | `1` runs the opt-in `planners_slow` suite (`cargo xtask gate --full` sets it) |
| `DFO_REAL_SPELLS` | Reserved: no test reads it now; the gate only reports it and a recording run clears it |
| `DFO_GUARD_DROP_CHILD` | Internal: the child side of the guard-in-`Drop` test |

The gate clears `DFO_VECTORS_DIR`, `DFO_FROZEN_DIR`, `DFO_SNAPSHOT_DIR`,
`DFO_SNAPSHOT_STAGE` and `PLANNERS_SLOW` before it runs, so an inherited value
cannot change what it proves.

## Commands

```sh
cargo xtask gate                # locks, manifests, snapshots, fmt, clippy, the whole suite (hermetic PATH)
cargo xtask gate --quick        # the fast tier: ten heavy suites skipped by name
cargo xtask gate --full         # plus the opt-in PLANNERS_SLOW tier
cargo xtask gate --tests a,b    # only the named tests/<suite>.rs targets
cargo xtask docs                # the docs tier: dist citations, the two documentation tests, the Markdown links
cargo xtask test <suite> [filter]   # build and run one tests/<suite>.rs, no gate steps
cargo xtask bless [--only a,b] [--moved a,b::test --reason ID]   # re-record the CLI snapshots
cargo xtask snapshots check     # the same record pass, writing nothing; fails if an answer would move
cargo xtask snapshots verify    # the committed .snap files against their MANIFEST (digests, call counts)
cargo xtask frozen              # verify the golden sample against its MANIFEST
cargo xtask frozen --oracle     # the same for the frozen oracle answers
cargo xtask data --check        # the generated tables match their lock
cargo xtask dist                # the dist pin records and the citations that use them
cargo xtask mutate <file> --tests <suite>   # the mutation run, memory-capped; <file> is dfo-core/src/<name> or dfo-forge/src/<name>
cargo xtask clean [--dry-run]   # remove target/ and tests/vectors/ after printing their sizes (manual, never a gate step)
```

`cargo xtask clean` is disk hygiene only: it prints each tree's size, then removes
`target/` and `tests/vectors/` (a symlink is removed as a link, never followed), and
nothing else. It is never run by another command, because a cold rebuild costs minutes.
The gate prints one warning line when `target/` passes 20 GiB and never fails on it.

The dev profile keeps `incremental` on: the fast edit-compile-test loop relies on it.
Delete `target/` with `cargo xtask clean`, not by turning incremental builds off.

`gate-timings.json` is the gate's own input: it orders the test queue
longest-first, and `--record-timings` rewrites it. `cargo xtask gate --quick` is
an iteration pass only; the full gate runs before a commit.

## Known gaps in the test evidence

The reference is committed rather than run, so these proofs do not exist in a
Rust-reachable form:

- comparing a **new** input with the upstream game, for every oracle suite;
- the vendored hash/tamper/parity checks and the differential harness's own
  negative controls (the comparator that detects drift is not part of this
  tree);
- the two source scans that proved no `Math.random`/`Date.now`/`crypto.` call in
  the reference source.

Everything else the suite asserts is a local invariant or a committed answer.
A snapshot or frozen answer proves what the reference printed when it was
recorded, not what the game does.
