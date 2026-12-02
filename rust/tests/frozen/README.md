# dfo-core frozen golden vectors

A **deterministic sample** of the golden vectors `node tools/rust-vectors.mjs` generated into `rust/tests/vectors/` at
the `last-js` tag, where the JavaScript generators still existed. Those full files are 3.78 GB of text (3.58 GiB raw in
the 2026-12-02 archive, 144 MB gzipped) and are not committed; they are archived outside the repository, under
`~/.local/share/dfo-tools/vectors-archive/` (`DFO_ARCHIVE_DIR` moves it). The archive made from the generators these
vectors match, with the `.hand` files and the `.spellbook` stamp beside the `.txt` ones, is:

```
dfo-vectors-full-2026-12-02-01-19-53.tar.gz
sha256 95dd1c21bc29f7b4af6c22c42cc564d95cc16ecb2abb8c2a8c2abbadc9d8f47b
```

A byte-identical second copy sits beside it (`dfo-vectors-full-2026-12-02-01-19-53-copy.tar.gz`, same sha256). The
2026-11-28 archives are kept too, but they are **stale**: `blow_outcomes.txt` there predates the `wearSplit` tier and
`simulate_fight.txt`/`blow_outcomes.txt` predate WEAR-14631, so the opt-in full tier fails on them. A `--archive` run
never overwrites an earlier file, so a new one is a fresh name, not a rewrite. Extracting the current archive and
running `DFO_VECTORS_DIR=<extract>/vectors cargo test -p dfo-core` is how the full tier was last proven (all suites
green, 2026-12-02).

`rust/dfo-core/tests/common/mod.rs` reads this directory. Set `DFO_VECTORS_DIR` to read the full generated set instead
(the opt-in comparison tier), or `DFO_FROZEN_DIR` to read another copy of a sample.

`oracle/` beside this file is a different kind of answer: the frozen stdout of the three dfo-core JavaScript oracles
(`planner_oracle.mjs`, `probe_oracle.mjs`, `sidebar_oracle.mjs`), with its own `MANIFEST` and README. `tests/common/oracle.rs`
replays it; it is not a golden vector module and the manifest below does not name it.

## What is here

One `<module>.txt.gz` per module (gzip -9, the same text format the generators write), plus `MANIFEST`:

```
module <name> <gzip-sha256> <raw-sha256> <raw-bytes> <cases>
kind   <name> <kind> kept/total <hand-picked|sampled>
branch <name> <kind> <field> <values, comma-joined>
```

`module` pins the exact bytes and the case count. `kind` records how many cases of each family the sample keeps. `branch`
records, per kind and named option field, the values the sample keeps of the fields the tests branch on (the game build,
`core`, `dual`, `durability`, `rri`, `pair`, `relay`, `warded`, `carry`, and the combinations set together).

`kind ... total` and every `branch` line describe the full generated set as it stood when the sample was frozen: they are
a historical record, not a live claim (`cargo xtask frozen --update` never rewrites them).

## How the sample is chosen

1. **Every hand-written case is kept.** `tools/rust-vectors.mjs` marks the lines it writes outside a seeded sweep
   (`tools/rust-sweep.mjs`'s `sweep()`), and records their indices in `<module>.hand`. Those are the boundary probes:
   an exact edge, an error or refusal row, the definitions a case refers to, the small families written one case at a
   time. A module without a `.hand` file is a hard failure, never "no hand cases".
2. **A seeded sweep is sampled by a stable hash, not a stride.** A case is kept when
   `sha256(kind \0 index-within-kind) < threshold`; the threshold is a per-kind share from the `PLAN` table in
   `tools/vector-freeze.mjs`. A stride (`index % N`) would keep exactly the indices whose option bits repeat with the
   period (`i & 1`, `i % 4`, ...), so whole branches would always fall on dropped indices; the hash has no such period.
   A case that carries a witnessed branch value the kept set is missing is added back, so no branch falls out.
3. `blow_outcomes` is special: one record per build (`build full fight sample_fight [carry sample_carry trace]`) is kept
   or dropped **as a unit**, so `sample_fight`/`trace` cannot outlive the tier they index. A witness keeps the whole
   record, and a hand-written record is kept whole. `merge_raw` names the last build, so the last `build` row is kept.
4. `real_build` addresses its `shortlist` cases by index, so that file is kept whole.

Sample totals: 31 modules, gzipped to about 30 MiB (just under the 30 MiB cap the owner fixed). While the JavaScript
generators existed, the freeze tool failed outside the 20-30 MiB band and regenerating from unchanged inputs was
byte-identical (`node tools/gate.mjs freeze`); both checks went with the generators, so the band is history now.

## What the sample does not claim

- It is a sample, not the full set: a sampled case is the JS's own answer, but the sample does not contain every answer.
- The branch record covers the option fields named above, read out of the encoded option records. It does not enumerate
  every value of every token (damages, seeds and ids are data, not branches).

## Regenerate

The generators (`tools/rust-vectors.mjs`, `tools/vector-freeze.mjs`) read the JavaScript source and were deleted with it
at the `last-js` tag; they no longer exist in this tree. What survives is verification and the manifest recompute:

```sh
cargo xtask frozen                 # check the committed sample against its own MANIFEST
cargo xtask frozen --update --reason ID   # recompute the `module` rows; --allow-fewer if cases drop
cargo xtask frozen --oracle        # the same pair for oracle/ (verify); --update rewrites
cargo test -p dfo-core --test frozen_sample    # the loader's own floors and digests
```

To regenerate a sample case you need a `last-js` checkout, where `node tools/gate.mjs freeze` regenerates into a scratch
dir and proves the sample byte-identical and `node tools/vector-freeze.mjs --audit` checks hand cases, branch values and
the 20-30 MiB size band.

`kind ... total` and every `branch` line are **history**: they describe the full generated set as it stood when the
sample was frozen, and nothing can recompute them now that the generators are gone. A sample change replaces a
`<module>.txt.gz`, runs `cargo xtask frozen --update --reason ID` (which rewrites `module` rows only, refuses a case
count drop without `--allow-fewer`, and records the reason), reviews the diff, and runs the frozen tests.

The generators stamped the book they were made with (`.spellbook` beside the vectors); the sample ships the synthetic
book only. Expected outputs are copied from the generators' output byte for byte; nothing is recomputed, so a sampled
case is still the JS's own answer.
