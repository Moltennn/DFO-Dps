# dfo-core frozen golden vectors

A **deterministic sample** of the golden vectors the reference generator wrote
into `tests/vectors/` at the `last-js` tag. The full set is about 3.9 GB of text
and is not committed; the sample is the default tier and runs on a fresh
checkout.

`dfo-core/tests/common/mod.rs` reads this directory. Set `DFO_VECTORS_DIR` to
read the full generated set instead (the opt-in comparison tier), or
`DFO_FROZEN_DIR` to read another copy of a sample.

`oracle/` beside this file is a different kind of answer: the frozen stdout of
the three dfo-core reference scripts (`planner_oracle.mjs`, `probe_oracle.mjs`,
`sidebar_oracle.mjs`), with its own `MANIFEST` and README. `tests/common/oracle.rs`
replays it; it is not a golden vector module and the manifest below does not name
it.

## What is here

One `<module>.txt.gz` per module (gzip -9, the same text format the generators
write), plus `MANIFEST`:

```
module <name> <gzip-sha256> <raw-sha256> <raw-bytes> <cases>
kind   <name> <kind> kept/total <hand-picked|sampled>
branch <name> <kind> <field> <values, comma-joined>
```

`module` pins the exact bytes and the case count. `kind` records how many cases
of each family the sample keeps. `branch` records, per kind and named option
field, the values the sample keeps of the fields the tests branch on (the game
build, `core`, `dual`, `durability`, `rri`, `pair`, `relay`, `warded`, `carry`,
and the combinations set together).

`kind ... total` and every `branch` line describe the full generated set as it
stood when the sample was frozen: they are a historical record, not a live claim
(`cargo xtask frozen --update` never rewrites them).

## How the sample was chosen

1. **Every hand-written case is kept.** The generator marked the lines it wrote
   outside a seeded sweep and recorded their indices in `<module>.hand`. Those
   are the boundary probes: an exact edge, an error or refusal row, the
   definitions a case refers to, the small families written one case at a time.
   A module without a `.hand` file is a hard failure, never "no hand cases".
2. **A seeded sweep is sampled by a stable hash, not a stride.** A case was kept
   when `sha256(kind \0 index-within-kind) < threshold`; the threshold was a
   per-kind share from the freeze tool's `PLAN` table. A stride (`index % N`)
   would keep exactly the indices whose option bits repeat with the period
   (`i & 1`, `i % 4`, ...), so whole branches would always fall on dropped
   indices; the hash has no such period. A case carrying a witnessed branch
   value the kept set was missing was added back, so no branch falls out.
3. `blow_outcomes` is special: one record per build (`build full fight
   sample_fight [carry sample_carry trace]`) is kept or dropped **as a unit**, so
   `sample_fight`/`trace` cannot outlive the tier they index. A witness keeps
   the whole record, and a hand-written record is kept whole. `merge_raw` names
   the last build, so the last `build` row is kept.
4. `real_build` addresses its `shortlist` cases by index, so that file is kept
   whole.

Sample totals: 31 modules, gzipped to about 30 MiB.

## What the sample does not claim

- It is a sample, not the full set: a sampled case is the reference's own
  answer, but the sample does not contain every answer.
- The branch record covers the option fields named above, read out of the
  encoded option records. It does not enumerate every value of every token
  (damages, seeds and ids are data, not branches).

## Verification and regenerate

```sh
cargo xtask frozen                 # check the committed sample against its own MANIFEST
cargo xtask frozen --update --reason ID   # recompute the `module` rows; --allow-fewer if cases drop
cargo xtask frozen --oracle        # the same pair for oracle/ (verify); --update rewrites
cargo test -p dfo-core --test frozen_sample    # the loader's own floors and digests
```

The full set is reproducible from the `last-js` tag: check it out and run
`node tools/rust-vectors.mjs` (a synthetic spell book, no game files); then point
`DFO_VECTORS_DIR` at the output. See
[`docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md), "The full-vector tier".

`kind ... total` and every `branch` line are **history**: they describe the full
generated set as it stood when the sample was frozen, and nothing in this tree
recomputes them. A sample change replaces a `<module>.txt.gz`, runs
`cargo xtask frozen --update --reason ID` (which rewrites `module` rows only,
refuses a case count drop without `--allow-fewer`, and records the reason),
reviews the diff, and runs the frozen tests.

Expected outputs are copied from the generator's output byte for byte; nothing
is recomputed, so a sampled case is still the reference's own answer.
