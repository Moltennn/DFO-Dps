# dfo-core frozen JS oracle answers

The JSON-free differential tests `tests/planner_mutants.rs`, `tests/probe.rs` and `tests/sidebar.rs` replay the answers of
`rust/dfo-core/tests/{planner,probe,sidebar}_oracle.mjs` as they stood at the `last-js` tag. Those scripts drove the real
project (`src/`, `vendor/` and the tools) while it existed; they were deleted with the JavaScript, and their stdout is
stored here so the Rust suite needs no Node.

```
oracle <name> <script> <gzip-sha256> <raw-sha256> <raw-bytes> <lines>
```

One `<name>.txt.gz` per oracle: gzip -9 of the script's stdout (nothing added), and `MANIFEST` pins the gzip bytes, the
decoded bytes, the decoded size and the non-empty line count. `tests/common/oracle.rs` reads one through
`oracle_lines(name, script)`, which verifies all four before returning a line; a missing file, a corrupt gzip, a digest
or count mismatch and a short answer are hard failures, never skips.

## Re-record and compare at the `last-js` tag

```sh
node tools/gate.mjs oracle               # compare with the live scripts (tools/oracle-freeze.mjs --check)
node tools/gate.mjs oracle --write       # re-record from the live scripts
node tools/gate.mjs rust --live           # run the tests against the live JS instead of the frozen answers
cargo xtask frozen --oracle              # verify this directory against MANIFEST (no Node)
cargo xtask frozen --oracle --update --reason ID   # recompute the rows from the committed answers
```

Recording from the live scripts needed the JavaScript, which was deleted at the `last-js` tag. In this tree the answers
are the committed record, and `cargo xtask frozen --oracle --update --reason ID` only re-derives each row's digests and
counts from the `.txt.gz` already here (a shorter answer needs `--allow-fewer`). A new recording is a `last-js` checkout
job.

## Run the tests against the live JS instead (dead tier)

`DFO_CORE_ORACLE=live cargo test -p dfo-core` would spawn each script again and compare against the port in the ordinary
way. That tier is DEAD: the scripts and `node` are gone, so `live_oracle` asserts the script exists and fails with the
`last-js` reason rather than a spawn error. `DFO_CORE_ORACLE=frozen` (or unset) is the default replay; any other value
fails loudly rather than silently choosing a tier.

## Evidence class

A frozen answer proves what the JS printed when it was recorded (parity with that revision), not what the game does. It
cannot be re-derived in this tree, because the scripts, `src/` and `vendor/` went with the JavaScript at `last-js`; the
committed digests are what keeps it honest now.
