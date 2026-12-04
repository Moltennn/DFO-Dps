# DFO Forge

[![CI](https://github.com/Moltennn/DFO-Forge/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Moltennn/DFO-Forge/actions/workflows/ci.yml)
[![License: MIT](docs/badge-license-mit.svg)](LICENSE)

DFO Forge: DFO Online combat DPS and build lab, the read-only CLI over dfo-core

**DFO Forge** is a standalone, read-only combat DPS and build lab for **Daggerfall
Online** (DFO). It reads a normal save or a live character snapshot, models the
game's combat core against a pinned upstream client, and answers what a build
does against a monster, a human, a boss or the Breach; which stats, skills,
weapons and materials still matter; what an enchant, imprint or Firmament plan is
worth; and how a whole fight and the relay's allowance change the answer. It is
**not a mod**: it never writes to the game, the save or the store. It prints
tables and writes standalone HTML/JSON files.

The repository is **DFO-Forge**; the installed binary and the Cargo package are
both **dfo-forge**. The `dfo-core` package holds the library the CLI wraps.

## Table of Contents

- [Background](#background)
- [Install](#install)
  - [Dependencies](#dependencies)
- [Usage](#usage)
  - [CLI](#cli)
- [Documentation](#documentation)
- [Development](#development)
- [Evidence and accuracy limits](#evidence-and-accuracy-limits)
- [API](#api)
- [Thanks](#thanks)
- [License](#license)

## Background

The game's combat rules live in the open-source JavaScript client of DFO Online,
which is itself derived from Daggerfall Unity. DFO Forge reproduces the part
needed for offline analysis: the combat card, swing and crit model, the relay's
claim law, the enchant and Firmament planners, and the spell records.

The model follows a pinned snapshot of the upstream client
(`Lattymoy/daggerfall-js-source` at `a3eb1605`, 2026-11-02) rather than a
reimplementation from memory. Lattymoy published that open-source client
snapshot and is no longer part of the DFO project. Provenance, citation
resolution and what each source path means are in
[`docs/SOURCES.md`](docs/SOURCES.md) and [`NOTICE`](NOTICE).

See also:

- [Daggerfall Online](https://daggerfall.online/): the browser multiplayer
  project.
- [Daggerfall Unity](https://github.com/Interkarma/daggerfall-unity): the
  open-source reimplementation whose combat formulas the client ports.
- [`Lattymoy/daggerfall-js-source`](https://github.com/Lattymoy/daggerfall-js-source):
  the client snapshot this model is pinned to, published by Lattymoy, who is
  no longer part of the DFO project.

## Install

```bash
git clone https://github.com/Moltennn/DFO-Forge.git
cd DFO-Forge
cargo install --locked --path dfo-forge
dfo-forge --help
```

`cargo install --locked` reads the committed `Cargo.lock`, so the build is
reproducible; it puts `dfo-forge` in `~/.cargo/bin`. The binary has no runtime
dependencies and reads no data files from the checkout: the tables are compiled
in.

From a checkout, `./dfo-forge.sh` runs `cargo build --release` (a no-op when the
binary is current), then executes `target/release/dfo-forge` in the current
directory, so a relative `--out` stays where you ran it. Without `cargo` on the
`PATH` it runs an existing release binary, or exits asking you to install Rust.

```bash
./dfo-forge.sh doctor
```

Pushing a `v*` tag runs the release workflow, which reruns the gate and
publishes `x86_64-linux` (`.tar.gz`) and `x86_64-windows` (`.zip`) archives.
Each holds the binary, `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`, the Rust
standard library's notice from the building toolchain (`COPYRIGHT-library.html`,
or `COPYRIGHT` where the toolchain ships that instead), this README and a `SHA256SUMS` of those files; the release also
carries a `SHA256SUMS` of the two archives. The archives do not include the
guides, so this README's `docs/` links resolve only in the repository: read them
under `docs/` in the
[repository tree](https://github.com/Moltennn/DFO-Forge/tree/main/docs) at the
release's tag (pick the tag in GitHub's branch/tag selector).

### Dependencies

- **Rust 1.88 or newer** (`rustup.rs`) to build the CLI; nothing else is needed
  to build or run it.
- A DFO save is optional: without `--save`, the newest save under the client's
  user-data folder is used. Set `DAGGER_USER_DATA` to point at another location.
- The spell commands and Cast When Strikes pricing read the client's
  `ARENA2/SPELLS.STD` through the launcher's `arena2Path`. `spell` and `spells`
  also accept `--data <dir>`, which is used only when the launcher has no usable
  config. Without a book the spellbook is empty and Cast When Strikes procs add
  nothing.
- `probe` reads captures from the separate Combat Probe mod, which is not part of
  this repository.

## Usage

```bash
dfo-forge saves
dfo-forge doctor --save SAVE4
dfo-forge build --save SAVE4
dfo-forge build --save SAVE4 --target breach
dfo-forge rank weapons --save SAVE4 --target breach --top 10
dfo-forge report --save SAVE4 --target breach --out build.html
```

- `saves` lists the saves the client can see.
- `doctor` prints the pinned model, the save it selected, the character and the
  active rules.
- `build` is the one-build, one-target card; its default target is `armoured`.
- `rank weapons` compares weapon templates and materials for this character.
- `report` writes a single-file HTML report.

`--save` accepts a slot (`SAVE4` or `4`), a save folder, or a path to
`SaveData.txt`. `--target` takes the reference foes `soft`, `tough`, `armoured`
and `human`, the synthetic `boss`, or the relay bodies `breach` (also spelled
`gate` or `ruhn`), `skyketch` and `abyss`. `--offline` switches to the offline
rules and `--core classic` to the classic combat core. Pages are create-only: an
existing output path, default or `--out`, is refused with exit 2 and left
untouched. No command modifies a game file.

### CLI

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
| `enchant` | The equipped weapon's enchantments and Cast When Strikes price. |
| `enchant-plan`, `gear-plan` | Per-piece enchant budget and priority plan. |
| `loadout`, `real-dps` | Tree + enchants + best imprint per weapon/hold. |
| `firmament` | Star-tree plans for the supported builds. |
| `spell`, `spells` | One spell, or an HTML page of damaging spells. |
| `graph` | Standalone SVG chart of stats, skills or stars. |
| `probe` | Read a Combat Probe capture. |
| `saves`, `doctor` | List saves; show save, build, ruleset and model information. |

```bash
dfo-forge theory
dfo-forge weapons
dfo-forge compare --save SAVE4 --stat strength=110
dfo-forge scale --save SAVE4 --stat strength
dfo-forge loadout --uncapped
dfo-forge objective --theory --target soft
```

Use `dfo-forge --help` for every flag, or
[`docs/USAGE.md`](docs/USAGE.md) for complete workflows, targets, JSON shapes and
output defaults. Pages default to `dfo-dps-report.html`, `weapons.html`,
`skills.html`, `imprints.html`, `enchant-plan.html` (`enchant-plans.html` with
`--all`), `loadouts.html`, `firmament.html`, `spells.html`, `graph.html` and
`probe.html`, in the current directory.

## Documentation

- [`docs/USAGE.md`](docs/USAGE.md): full command workflows and examples.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): the crate/module map, the
  generated tables and their lock, and the test tiers.
- [`docs/BEHAVIOUR.md`](docs/BEHAVIOUR.md): deliberate refusals, known
  differences and model limits.
- [`docs/METHOD.md`](docs/METHOD.md): combat formulas, cadence, planners and
  theory.
- [`docs/SOURCES.md`](docs/SOURCES.md): the upstream pin, provenance and how
  citations resolve.
- [`docs/FORGE-API.md`](docs/FORGE-API.md): the GUI-facing `dfo-core` API.
- [`docs/GUI-API.md`](docs/GUI-API.md): the build model, evaluation, edits, catalogues, share code,
  build file and save import the iced GUI uses, and the new `dfo-buildfile` crate.
- [`docs/WAIVERS.md`](docs/WAIVERS.md) and [`docs/BUILD-14631.md`](docs/BUILD-14631.md):
  recorded waivers and the 0.1.14631 build drift.
- [`CHANGELOG-MECHANICS.md`](CHANGELOG-MECHANICS.md): every change to a
  calculation.

## Development

The Rust workspace is the product, and the tooling is a workspace member, so
development needs Rust and nothing else.

```bash
cargo xtask gate             # generated lock, manifests, snapshot seals, fmt, clippy, the suite, the xtask tests
cargo xtask docs             # the docs tier: dist citations, the tests that read docs, the Markdown links
cargo xtask test <suite>     # the dev loop: build and run one tests/<suite>.rs
cargo xtask snapshots verify # the stored CLI answers match their MANIFEST
cargo xtask frozen           # verify the committed golden sample against its MANIFEST
cargo xtask data --check     # the generated tables match their lock
```

Tests replay committed answers, so a changed number fails the gate and only an
explicit recorder run with a reason writes. A change that only touches paths in
[`xtask/docs-only.paths`](xtask/docs-only.paths) (`*.md`, `docs/**`, `LICENSE`,
`NOTICE`, `THIRD-PARTY-NOTICES`) runs `cargo xtask docs` instead: the `dist:`
citation check, the two tests that read documentation, and a relative-link
check over the Markdown. The pre-push hook and CI both decide the tier from that
one list; the hook is not installed for you, and
[`xtask/pre-push.sample`](xtask/pre-push.sample) gives the install steps in its
header. CI runs the gate on Linux and, on Windows, a release build and the
`dfo-core` suite. The gate, its tiers and the suite map are described in
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Evidence and accuracy limits

The per-hit model mirrors the game's Combat Stats card, and verification uses
answers recorded from the pinned source while it was the reference. That proves
parity with that revision, not what the live game does; the live card is a
useful comparison, not the oracle. The project names its metrics (snapshot,
fight, relay, relay-ceiling, carried, and the sampled objectives) instead of
treating every "DPS" as one number, and it records its gaps as waivers rather
than hiding them. Deliberate refusals and model limits are in
[`docs/BEHAVIOUR.md`](docs/BEHAVIOUR.md); the pin, provenance and what is
unverified are in [`docs/SOURCES.md`](docs/SOURCES.md) and
[`docs/WAIVERS.md`](docs/WAIVERS.md). Treat a number as a game measurement only
where the differential and golden suites cover it.

## API

`dfo-core` is the pure library: the combat model, the planners, the spell readers
and the analysis, with no filesystem or terminal access.
[`docs/FORGE-API.md`](docs/FORGE-API.md) documents the GUI-facing entry points,
the types and the parity checks, so a GUI can drive manual Firmament and gear
editing without the CLI.

## Thanks

DFO Forge thanks the whole Daggerfall Online (DFO) team; **JaeTheBae** is the
current lead developer. The combat model follows the open-source DFO Online
client snapshot by **Lattymoy** (MIT), who is no longer part of the DFO
project, and that client in turn ports combat formulas from **Daggerfall
Unity** (MIT, Daggerfall Workshop). Both upstream notices are reproduced in
[`NOTICE`](NOTICE).

## License

MIT. Copyright (c) 2026 DFO Forge contributors; see [`LICENSE`](LICENSE).
Third-party notices are in [`NOTICE`](NOTICE) and
[`THIRD-PARTY-NOTICES`](THIRD-PARTY-NOTICES), which must travel with any
redistributed binary.
