# Apply at deletion (APPLIED)

**This stage has been applied.** The deletions listed in [`DELETE.md`](DELETE.md) are staged in the working tree and the
documents in this directory were copied over their originals; the tree below is the post-deletion one. Everything here is
now the *record* of how the removal was carried out — it is kept so the change can be reviewed and, if ever needed,
repeated from the `last-js` tag. Nothing in this directory is live documentation any more.

The one live artifact kept here is [`pre-push.sample`](pre-push.sample): the hook the user installs by hand (it is not
installed by this stage).

Read [`DELETE.md`](DELETE.md) first. The order recorded below is the one that was followed, and it ended with
`cd rust && cargo xtask gate`.

## Edited in place (true both before and after the deletion)

These were changed in the repository directly, because the statement is correct
with the JavaScript present and with it gone:

- `docs/LOADOUT-BENCHMARK.md` — marked historical; the benchmark is dropped and
  not ported. Its charts and result files were deleted with the JavaScript.
- `docs/benchmark/HISTORICAL.md` — the note saying the directory is history, not
  a live claim. **Kept**; it is the only file left in `docs/benchmark/`.
- `README.md` — the development section already used `cargo xtask` (stage D).
- `NOTICE` — its two stale clauses (`tools/rust-data.mjs`, and this project's own
  `src/*.js`) were rewritten by item 5 in "Moves that are source edits"; both
  files existed at stage E, so the edit landed with the deletion.
- `THIRD-PARTY-NOTICES` (new), with
  `rust/dfo-cli/tests/third_party_notices.rs`.
- `docs/after-removal/pre-push.sample` — the new hook, **not installed**.

## Copy over an existing file

| From here | Over | Why the original cannot stay |
|---|---|---|
| `README.md` | `README.md` | Drops the "JavaScript CLI is the test reference", the `package.json` `bin` paragraph, the `npm`/`node tools/` development commands and the `test/*.js` citations; keeps every mechanism, citation and ASSUMPTION label, with `@a3eb1605` paths said to be the `last-js` tag. |
| `docs/USAGE.md` | `docs/USAGE.md` | Removes the JS test-reference intro; rewrites sections 11-12 (which were `import … from './src/…'` library examples) as what the CLI does; drops the Node line from troubleshooting. |
| `METHOD.md` | `METHOD.md` | Adds the note that `src/`/`vendor/` paths are `@a3eb1605` citations; replaces `simulateFight`/`simulateRelayFight` names; drops the benchmark's `cardDps`. |
| `rust/README.md` | `rust/README.md` | The intro says the JS reference has been removed; the verification-status note; the `Run`, `Vectors` and per-stage `Run (R3a/R3b/R4a)` blocks use `cargo xtask` instead of `node tools/*.mjs`; the frozen-oracle and CLI-snapshot sections describe `--from rust` as the only recorder. |
| `rust/FORGE-API.md` | `rust/FORGE-API.md` | The vendor paths become `@a3eb1605`/`last-js` citations; the parity sections say "wrote … replays the committed sample". |
| `docs/SOURCES.md` | `docs/SOURCES.md` | The pin table, the vendored-subset table and the source-mapping table now name the Rust module on the left and the `@a3eb1605` path on the right; "Where that source lives now" says the tree is gone and names the `last-js` tag. The two upstream-license rows point at `NOTICE`. |

## Add a file

| From here | To | Note |
|---|---|---|
| `pre-push.sample` | *(offered for review; the user installs it)* | `.git/hooks/pre-push`, `chmod +x`. It gates the worktree being pushed (`git rev-parse --show-toplevel`), refuses a dirty tree or a pushed commit that is not HEAD, and runs `cargo xtask gate` with no tier knob but one loud `DFO_SKIP_PREPUSH=1` bypass. It is **not** installed by this stage. |

The installed hook was in the **primary checkout**, not this worktree
(`.git` here is a file pointing at the primary checkout's `.git/worktrees/<name>`;
`git rev-parse --git-common-dir` prints the hooks' home).
It ran `npm test` and `npm run -s vendor:verify`; both went with the JavaScript,
so every push would fail until it is replaced. **Still the user's to do**:
install `pre-push.sample` (or delete the old hook). `git rev-parse --git-path
hooks/pre-push` prints the path to change.

## Moves that are source edits, not document copies

These cannot be done by copying a file; they belong to the deletion commit:

1. **`tools/gate-timings.json` → `rust/gate-timings.json`. DONE in stage E.** The
   copy is at `rust/gate-timings.json` (byte-identical) and
   `rust/xtask/src/gate.rs`'s `recorded_timings` and `write_timings` both read
   `crate::rust_dir().join("gate-timings.json")`. The deletion commit staged it
   and deleted `tools/gate-timings.json`; no other source reads `tools/`'s copy.
2. **`rust/dfo-cli/tests/oracle_key.rs` is deleted**, not moved (DELETE.md §6).
   It was the only test that copied `bin/`, `src/`, `vendor/` and
   `package.json`.
3. **`rust/dfo-cli/tests/common/oracle.rs`'s live tier.** Under the default
   replay it spawns nothing, but `code_fingerprint()` still hashes the deleted
   JavaScript tree and `js_batch()` still builds `Command::new("node")` (`:219`,
   `:1483`). Deleting `oracle_key.rs` removed that file's users. **Decision,
   taken:** kept as the documented live tier (smallest diff), with
   `require_javascript()` refusing `DFO_ORACLE=live|off|use|fresh` up front with
   the reason, so a selected live run fails loudly rather than on a missing file.
   `rust/dfo-core/tests/common/oracle.rs` is the same shape for the three core
   scripts, and its live runner now asserts the script exists first.
   `DELETE.md` §7 item 2 records both.
4. **`rust/dfo-core/tests/*_oracle.mjs`** are deleted while the Rust tests still
   pass their paths as strings to `oracle_lines(name, script)`. The string is
   only used to name the answer and to run the live script (which now fails on the
   missing script), so keeping the call is correct; dropping the parameter is
   optional and larger.
5. **`NOTICE`'s two stale clauses.** Neither may be dropped; both were rewritten in the deletion commit:
   a. the generator clause "derived from it by `tools/rust-data.mjs`" became "derived from it by the generator that
      was removed with the JavaScript (`tools/rust-data.mjs` at the `last-js` tag); the committed files under
      `rust/dfo-core/src/generated` are the record";
   b. the derivation clause naming **this project's own `src/*.js` modules** ("the values read from this project's own
      src/*.js modules, some of which restate Daggerfall Unity's formulas (attributed above)") kept the
      Daggerfall Unity attribution and now says the values were read from those modules **while they existed**
      (`last-js`). That sentence is the only place recording that part of the generated tables restates DFU formulas,
      so deleting `src/` never justified deleting it.
   The generated-file headers themselves still say `tools/rust-data.mjs`; they are pinned by the data lock, so they
   were left alone and the README explains (`rust/dfo-core/src/generated/MANIFEST` records the provenance line).
6. **`TEXT-14631`'s output changes are already in the tree and its snapshots are
   already re-recorded.** The JavaScript was the recorder while it still
   existed: `cargo xtask bless --moved build,cli_audit_edges,cli_firmament,
   cli_flag_matrix,cli_graph,cli_imprints,cli_report,cli_scale,cli_theory,doctor,
   game_build,report,save_text_edges,weapons --reason TEXT-14631` is the final
   state: 14 targets, 55 changed test cases, 396 changed calls. (The earlier run
   also declared `cli_hardening`, `cli_spell`, `objective` and `probe`; their
   printed answers were identical — only the gzip container differed — so those
   four files were restored to their HEAD bytes and do not appear here.)
   `MANIFEST` keeps one `# moved TEXT-14631:` line stating the exact scope. The
   14512 digest in `rust/dfo-cli/tests/ported_cli_usage.rs` moved for the label
   alone (`271f99f4…489c` -> `a95ba758…a9b7`) and its value is the JS's own bytes.
   After the deletion these same labels are the Rust's own and no JavaScript
   compares them.
7. **The root launcher `dfo-forge` is edited, not copied.** Stage E reworded its
   header comment and its "cargo not found" message so neither names
   `bin/dfo-dps.js`; the script itself is kept (it is the documented `./dfo-forge`
   entry point, and it runs `rust/target/release/dfo-forge`). No other tracked
   file names the JavaScript path on its behalf, so nothing else changes for it.
8. **14512 output moved too, and that is the owner's decision: cosmetic or
   additive only.** Three keys/labels a **14512** card or page now carries where
   HEAD did not: `build --json`'s `ruleset.build` (ADDED), the report ruleset's
   ` / build N` suffix (ADDED), and the breakdown row label `mastery / gear` ->
   `Mastery` (RENAMED for both builds). `doctor`'s ` | build 14631` suffix and
   the `--game-build` help line are build-independent and only reworded. No
   number, and no 14512 field that existed before, changed. DELETE.md §9 item 9
   names every recorded target that holds a 14512 call (four moved, four
   byte-identical) and gives the decoded proof; the `MANIFEST`'s
   `# moved TEXT-14631:` line carries the same scope.

## Checks after applying (results, as run)

```bash
# the documents no longer promise a Node command
grep -rn 'node tools/\|npm run\|node bin/dfo-dps.js\|DFO_ORACLE=live' README.md METHOD.md docs/*.md rust/README.md rust/FORGE-API.md
# RESULT: 11 hits, all deliberate history, each read and confirmed:
#   rust/README.md:442           "compares the answers recorded from `node bin/dfo-dps.js build ...`" (a citation)
#   docs/SOURCES.md:101,128,130  the re-pin procedure, under "no longer possible from this tree"
#   docs/LOADOUT-BENCHMARK.md:5,47-49,247-249  the historical benchmark's commands, labelled deleted/historical
# No live doc tells a user to run Node.

# every moved doc's citations keep their pinned form
grep -rn '@a3eb1605' README.md METHOD.md docs/*.md rust/README.md rust/FORGE-API.md
# RESULT: 10 hits, every one a provenance citation; no bare line number invented.

# NOTICE carries no un-openable path without a past-tense sentence around it
grep -n 'rust-data.mjs\|src/\*\.js' NOTICE
# RESULT: two hits, both inside the rewritten past-tense clauses:
#   "...by the generator that was removed with the JavaScript (tools/rust-data.mjs at the `last-js` tag)"
#   "...read from this project's own src/*.js modules while those modules existed (`last-js`)"

cd rust && cargo xtask gate
# RESULT: GATE PASSED, 1043 tests, the replay PATH holding only `sh` and `head` (no node)
cargo test -p dfo-cli --test third_party_notices
# RESULT: 7 passed
```

The last two pass with the JavaScript gone (`node` absent from the replay PATH). If `cargo xtask gate` ever fails
because a test still reads `bin/`, `src/`, `vendor/` or `package.json`, the
failure names the file; that is the gate doing its job, and the fix is the
deletion list's, not a skipped test.
