# dfo-core frozen reference oracle answers

The JSON-free differential tests `tests/planner_mutants.rs`, `tests/probe.rs` and `tests/sidebar.rs` replay the answers of
`dfo-core/tests/{planner,probe,sidebar}_oracle.mjs` as they stood at the `last-js` tag. Those scripts drove the real
project (`src/` and `vendor/`); their stdout is stored here so the Rust suite needs nothing beyond Rust.

```
oracle <name> <script> <gzip-sha256> <raw-sha256> <raw-bytes> <lines>
```

One `<name>.txt.gz` per oracle: gzip -9 of the script's stdout (nothing added), and `MANIFEST` pins the gzip bytes, the
decoded bytes, the decoded size and the non-empty line count. `tests/common/oracle.rs` reads one through
`oracle_lines(name)`, which verifies all four before returning a line; a missing file, a corrupt gzip, a digest or count
mismatch and a short answer are hard failures, never skips.

## Verify and re-record

```sh
cargo xtask frozen --oracle              # verify this directory against MANIFEST
cargo xtask frozen --oracle --update --reason ID   # recompute the rows from the committed answers
```

The committed `.txt.gz` files are the record. `cargo xtask frozen --oracle --update --reason ID` re-derives each row's
digests and counts from those files (a shorter answer needs `--allow-fewer`); recording a new answer is a `last-js`
checkout job.

## Evidence class

A frozen answer proves what the reference printed when it was recorded (parity with that revision), not what the game
does. The committed digests are what keeps it honest: the values were printed by the reference at `last-js`.
