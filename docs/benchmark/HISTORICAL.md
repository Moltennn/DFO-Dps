# These results are historical

The loadout benchmark was **dropped by decision**: it is not ported to the Rust
CLI, and its harness (`tools/benchmark-loadouts.mjs`) went with the JavaScript.
Nothing in `docs/benchmark/` is regenerated or checked any more, and this note is
the only file left in the directory.

The deleted files (`RESULTS.md`, `results.json`, the four CSVs) and every SVG in
`docs/charts/` were the record of one run of the JavaScript engine
(`docs/LOADOUT-BENCHMARK.md`, snapshot `a3eb1605`). They were removed with the
JavaScript at the `last-js` tag, harness and all; check out that tag to read
them. Read them as history:

- their numbers are the JavaScript engine's, at the pin the benchmark records;
- they were produced with the game's `SPELLS.STD` present, so they cannot be
  reproduced on a machine without it;
- no Rust command reads them, and `cargo xtask gate` does not touch them.

`docs/LOADOUT-BENCHMARK.md` keeps the method and the interpretation, marked the
same way. Do not cite a figure from here as the Rust CLI's current answer: ask
`dfo-forge loadout` instead.
